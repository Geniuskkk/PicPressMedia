use super::*;
use serde_json::json;
use std::{path::Path, process::Stdio, time::{Duration, Instant}};
use tokio::io::{AsyncBufReadExt, BufReader};

fn ratio(value: &Value) -> f64 {
    if let Some(n) = value.as_f64() { return n; }
    let mut parts = value.as_str().unwrap_or("").split(['/', ':']);
    let num = parts.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.);
    let den = parts.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.);
    if (num / den).is_finite() { num / den } else { 0. }
}

fn metadata(data: &Value, size: u64, name: &str) -> Result<Value> {
    let streams = data["streams"].as_array().ok_or("invalidVideo")?;
    let mut audio = Vec::new();
    let mut videos = Vec::new();
    let mut subtitles = 0;
    for s in streams {
        match s["codec_type"].as_str() {
            Some("video") if s["disposition"]["attached_pic"] != 1 => videos.push(s),
            Some("subtitle") => subtitles += 1,
            Some("audio") => audio.push(json!({
                "index":s["index"], "codec":s["codec_name"], "channels":s["channels"],
                "language":s["tags"]["language"].as_str().unwrap_or(""),
                "title":s["tags"]["title"].as_str().unwrap_or(""),
                "bitrate":ratio(&s["bit_rate"]), "default":s["disposition"]["default"] == 1
            })),
            _ => {}
        }
    }
    let v = videos.iter().copied().find(|v| v["disposition"]["default"] == 1)
        .or_else(|| videos.first().copied()).ok_or("invalidVideo")?;
    let mut duration = ratio(&data["format"]["duration"]);
    if duration <= 0. { duration = ratio(&v["duration"]); }
    if duration <= 0. || duration > 1e9 { return Err("invalidDuration"); }
    let rate = if ratio(&v["avg_frame_rate"]) > 0. { &v["avg_frame_rate"] } else { &v["r_frame_rate"] };
    let mut rotation = ratio(&v["tags"]["rotate"]);
    let mut hdr = match v["color_transfer"].as_str() {
        Some("smpte2084") => "pq",
        Some("arib-std-b67") => "hlg",
        None | Some("unknown") if v["color_primaries"] == "bt2020" => "unknown",
        _ => "",
    };
    if v["codec_tag_string"].as_str().unwrap_or("").starts_with("dv") { hdr = "dolby-vision"; }
    for side in v["side_data_list"].as_array().into_iter().flatten() {
        let t = side["side_data_type"].as_str().unwrap_or("").to_lowercase();
        if t.contains("display matrix") { rotation = ratio(&side["rotation"]); }
        if t.contains("dolby") || t.contains("dovi") { hdr = "dolby-vision"; }
    }
    let rotation = (rotation.round() as i32).rem_euclid(360);
    let sar = ratio(&v["sample_aspect_ratio"]);
    let mut width = (ratio(&v["width"]) * if sar > 0. { sar } else { 1. }).round() as u32;
    let mut height = ratio(&v["height"]) as u32;
    if rotation == 90 || rotation == 270 { std::mem::swap(&mut width, &mut height); }
    if width < 2 || height < 2 { return Err("invalidVideo"); }
    Ok(json!({
        "name":name, "size":size, "duration":duration, "width":width, "height":height,
        "fps":ratio(rate), "frameRate":rate, "videoCodec":v["codec_name"].as_str().unwrap_or(""),
        "videoBitrate":ratio(&v["bit_rate"]), "videoIndex":v["index"], "audio":audio,
        "subtitleCount":subtitles, "extraVideoCount":videos.len()-1, "hdr":hdr, "rotation":rotation
    }))
}

async fn probe(state: &Session, path: &Path, name: &str) -> Result<Value> {
    let size = path.metadata().map_err(|_| "fileUnavailable")?.len();
    let mut cmd = state.tool("ffprobe");
    cmd.args(["-v","error","-protocol_whitelist","file,pipe","-show_streams","-show_format","-of","json"]).arg(path);
    let out = tokio::time::timeout(Duration::from_secs(45), cmd.output()).await
        .map_err(|_| "probeFailed")?.map_err(|_| "encoderUnavailable")?;
    if !out.status.success() { return Err("probeFailed"); }
    metadata(&serde_json::from_slice(&out.stdout).map_err(|_| "probeFailed")?, size, name)
}

#[tauri::command]
pub async fn register_video(app: AppHandle, id: Option<String>, name: Option<String>) -> Result<Option<Value>> {
    let state = session(&app);
    let (path, name) = if let Some(ref id) = id {
        let src = state.access(id, |e| e.dir.path().join("upload"))?;
        (src, name.unwrap_or_else(|| "video".into()))
    } else {
        let Some(file) = rfd::AsyncFileDialog::new()
            .add_filter("Video", &["mp4","webm","mov","avi","mkv","m4v","flv","wmv","mpeg","mpg","ts","3gp"])
            .pick_file().await else { return Ok(None) };
        (file.path().canonicalize().map_err(|_| "fileUnavailable")?, file.file_name())
    };
    if path.metadata().map_err(|_| "fileUnavailable")?.len() > storage::MAX_BYTES { return Err("fileTooLarge"); }
    let info = probe(&state, &path, &name).await?;
    let id = match id { Some(id) => id, None => state.create()? };
    app.asset_protocol_scope().allow_file(&path).map_err(|_| "forbidden")?;
    state.access(&id, |e| { e.input = Some(path.clone()); e.info = info.clone(); })?;
    Ok(Some(json!({"id":id,"info":info,"previewUrl":path})))
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct Params {
    mode: String,
    format: String,
    quality: i32,
    #[serde(rename="maxSizeMB")] max_size_mb: f64,
    bitrate_mbps: f64,
    width: u32,
    height: u32,
    fps: u32,
    speed: String,
    mute: bool,
    audio_bitrate_k: u32,
    audio_track: i32,
}

impl Params {
    fn validate(&self, info: &Value) -> Result<()> {
        if !matches!(self.mode.as_str(), "quality"|"bitrate"|"size") ||
            !matches!(self.format.as_str(), "mp4"|"webm") ||
            !matches!(self.speed.as_str(), "fast"|"standard"|"slow") ||
            !matches!(self.fps, 0|24|25|30|50|60) || !matches!(self.audio_bitrate_k, 0|64|96|128|192) ||
            !(1..=100).contains(&self.quality) || (self.width == 0) != (self.height == 0) ||
            (self.mode == "size" && !(0.001..=10000.).contains(&self.max_size_mb)) ||
            (self.mode == "bitrate" && !(0.1..=100.).contains(&self.bitrate_mbps)) {
            return Err("invalidSettings");
        }
        if self.fps as f64 > ratio(&info["fps"]) + 0.001 { return Err("frameRateIncrease"); }
        if !matches!(info["hdr"].as_str(), Some(""|"pq"|"hlg")) { return Err("unsupportedHDR"); }
        if !self.mute && info["audio"].as_array().is_some_and(|a| !a.is_empty() && !a.iter().any(|t| t["index"] == self.audio_track)) {
            return Err("invalidAudioTrack");
        }
        Ok(())
    }
    fn audio_rate(&self, info: &Value) -> u32 {
        if self.mute || info["audio"][0].is_null() { return 0; }
        if self.audio_bitrate_k > 0 { return self.audio_bitrate_k; }
        let budget = self.max_size_mb * 8000. / ratio(&info["duration"]);
        if self.mode != "size" || budget >= 512. { 128 } else if budget < 256. { 64 } else { 96 }
    }
    fn configure(&self, cmd: &mut tokio::process::Command, info: &Value, bitrate: u64) {
        let mp4 = self.format == "mp4";
        cmd.arg("-map").arg(format!("0:{}", info["videoIndex"])).args(["-map_metadata","-1","-sn","-dn"]);
        let audio = self.audio_rate(info);
        if audio == 0 { cmd.arg("-an"); } else {
            cmd.arg("-map").arg(format!("0:{}", self.audio_track))
                .args(["-c:a", if mp4 { "aac" } else { "libopus" }, "-b:a"]).arg(format!("{audio}k"));
        }
        let (preset, cpu) = match self.speed.as_str() {
            "fast" => ("veryfast","6"), "slow" => ("slow","0"), _ => ("medium","2")
        };
        if mp4 { cmd.args(["-c:v","libx264","-preset",preset,"-movflags","+faststart"]); }
        else { cmd.args(["-c:v","libvpx-vp9","-deadline","good","-cpu-used",cpu,"-row-mt","1"]); }
        if self.mode == "quality" {
            cmd.arg("-crf").arg((40 - (self.quality-1)*22/99).to_string());
            if !mp4 { cmd.args(["-b:v","0"]); }
        } else {
            cmd.arg("-b:v").arg(format!("{bitrate}k"));
            if mp4 { cmd.arg("-maxrate").arg(format!("{bitrate}k")).arg("-bufsize").arg(format!("{}k", bitrate*2)); }
        }
        let mut filters = String::new();
        if info["hdr"] != "" {
            filters.push_str("zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,");
            cmd.args(["-color_primaries","bt709","-color_trc","bt709","-colorspace","bt709","-color_range","tv"]);
        }
        let (w,h) = (ratio(&info["width"]), ratio(&info["height"]));
        let scale = if self.width == 0 { 1. } else { (self.width as f64/w).min(self.height as f64/h).min(1.) };
        let even = |n: f64| ((n*scale/2.) as u32).max(1)*2;
        filters.push_str(&format!("scale={}:{},setsar=1", even(w), even(h)));
        if self.fps > 0 { filters.push_str(&format!(",fps={}", self.fps)); }
        cmd.arg("-vf").arg(filters).args(["-fps_mode", if self.fps > 0 { "cfr" } else { "passthrough" },
            "-pix_fmt","yuv420p","-threads","4","-metadata:s:v:0","rotate=0","-progress","pipe:1","-nostats"]);
    }
}

#[tauri::command]
pub fn read_job(state: tauri::State<'_, Session>, id: String) -> Result<Value> {
    state.access(&id, |e| e.job.clone())
}

#[tauri::command]
pub async fn start_video(app: AppHandle, input_id: String, params: Params) -> Result<Value> {
    let state = session(&app);
    let (path, info) = state.access(&input_id, |e| (e.input.clone(), e.info.clone()))?;
    let path = path.ok_or("notFound")?;
    params.validate(&info)?;
    let id = state.create()?;
    let job = json!({"id":id,"inputId":input_id,"state":"running","stage":"preparing","attempt":1,
        "elapsed":0,"progress":0,"params":params});
    let token = state.access(&id, |e| { e.job = job.clone(); e.cancel.clone() })?;
    tauri::async_runtime::spawn(async move {
        let outcome = tokio::select! {
            biased;
            _ = token.cancelled() => Err("cancelled"),
            result = encode(&app, &state, &id, path, info, params) => result,
        };
        let _ = state.access(&id, |e| {
            let status = match outcome {
                Ok(result) => { e.job["result"] = result; e.job["progress"] = json!(100); "done" }
                Err("cancelled") => "cancelled",
                Err(code) => { e.job["error"] = json!(code); "error" }
            };
            e.job["stage"] = json!(status);
            e.job["state"] = json!(status);
        });
    });
    Ok(job)
}

async fn encode(app: &AppHandle, state: &Session, id: &str, input: PathBuf, info: Value, p: Params) -> Result<Value> {
    let start = Instant::now();
    let stem = Path::new(info["name"].as_str().unwrap_or("video")).file_stem()
        .and_then(|s| s.to_str()).unwrap_or("video");
    let name = format!("{stem}_picpress.{}", p.format);
    let output = state.access(id, |e| e.dir.path().join(format!("output.{}",p.format)))?;
    let target = if p.mode == "size" { (p.max_size_mb * 1e6) as u64 } else { 0 };
    let duration = ratio(&info["duration"]);
    let mut rate = if target > 0 { target as f64 * 0.00768 / duration - p.audio_rate(&info) as f64 }
        else { p.bitrate_mbps * 1000. };
    for attempt in 1..=3 {
        state.access(id, |e| {
            e.job["attempt"] = json!(attempt);
            e.job["stage"] = json!(if attempt == 1 { "encoding" } else { "retrying" });
            e.job["progress"] = json!(0);
        })?;
        let mut cmd = state.tool("ffmpeg");
        cmd.args(["-nostdin","-loglevel","error","-y","-protocol_whitelist","file,pipe","-i"]).arg(&input);
        p.configure(&mut cmd, &info, rate.clamp(1., 1e7) as u64);
        let mut child = cmd.arg(&output).stdout(Stdio::piped()).spawn().map_err(|_| "encoderUnavailable")?;
        let mut lines = BufReader::new(child.stdout.take().ok_or("processingFailed")?).lines();
        while let Some(line) = lines.next_line().await.map_err(|_| "processingFailed")? {
            if let Some(us) = line.strip_prefix("out_time_us=").and_then(|s| s.parse::<f64>().ok()) {
                state.access(id, |e| {
                    e.job["elapsed"] = json!(start.elapsed().as_secs());
                    e.job["progress"] = json!((us/1e4/duration).clamp(0.,99.5));
                })?;
            }
        }
        if !child.wait().await.map_err(|_| "processingFailed")?.success() { return Err("processingFailed"); }
        let size = output.metadata().map_err(|_| "processingFailed")?.len();
        if target == 0 || size <= target { break; }
        rate *= target as f64 / size as f64 * 0.94;
    }
    state.access(id, |e| e.job["stage"] = json!("verifying"))?;
    let result = probe(state, &output, &name).await?;
    let met = target == 0 || result["size"].as_u64().unwrap_or(u64::MAX) <= target;
    app.asset_protocol_scope().allow_file(&output).map_err(|_| "forbidden")?;
    state.access(id, |e| e.output = Some(output.clone()))?;
    Ok(json!({"info":result,"previewUrl":output,"name":name,"targetBytes":target,"metTarget":met}))
}

#[test]
fn probe_handles_rotation_and_cover_art() {
    let info = metadata(&json!({"streams":[
        {"codec_type":"video","disposition":{"attached_pic":1}},
        {"codec_type":"video","width":1920,"height":1080,"avg_frame_rate":"30000/1001",
         "side_data_list":[{"side_data_type":"Display Matrix","rotation":-90}],"duration":"12.5"}
    ]}), 100, "test.mov").unwrap();
    assert_eq!(info["width"],1080);
    assert_eq!(info["height"],1920);
    assert_eq!(info["rotation"],270);
    assert_eq!(info["extraVideoCount"],0);
    assert_eq!(ratio(&json!("0/0")),0.);
}

#[tokio::test]
async fn native_media_roundtrip() {
    let temp = tempfile::tempdir().unwrap();
    let lock = std::fs::File::create(temp.path().join("test.lock")).unwrap();
    let state = Session {
        root: Arc::new(temp),
        media: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("media"),
        _session_lock: Arc::new(lock),
        entries: Default::default(),
        slots: Arc::new(tokio::sync::Semaphore::new(1)),
    };
    let src = state.root.path().join("source.mp4");
    let status = state.tool("ffmpeg").args(["-v","error","-f","lavfi","-i",
        "testsrc2=s=320x240:r=30","-t","1","-c:v","libx264"]).arg(&src).status().await.unwrap();
    assert!(status.success());
    let info = probe(&state, &src, "test.mp4").await.unwrap();
    assert_eq!(info["width"],320);
    for format in ["mp4", "webm"] {
        let dst = state.root.path().join(format!("output.{format}"));
        let mut cmd = state.tool("ffmpeg");
        cmd.args(["-v","error","-i"]).arg(&src);
        let p: Params = serde_json::from_value(json!({
            "mode":"quality", "format":format, "quality":72, "maxSizeMB":20, "bitrateMbps":2,
            "width":160, "height":120, "fps":24, "speed":"fast", "mute":true,
            "audioBitrateK":0, "audioTrack":-1
        })).unwrap();
        p.validate(&info).unwrap();
        p.configure(&mut cmd, &info, 0);
        assert!(cmd.arg(&dst).output().await.unwrap().status.success());
        let out = probe(&state, &dst, "out").await.unwrap();
        assert_eq!(out["width"],160);
        assert_eq!(out["height"],120);
        assert_eq!(ratio(&out["fps"]),24.);
        assert_eq!(out["audio"],json!([]));
    }
}
