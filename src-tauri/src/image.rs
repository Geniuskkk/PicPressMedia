use super::*;
use serde_json::json;
use std::path::Path;

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)] output_width: u32,
    #[serde(default)] output_height: u32,
    format: String,
    quality: u8,
    #[serde(rename = "maxSizeKB")] max_size_kb: u64,
}

impl Settings {
    fn validate(&self) -> Result<()> {
        if !matches!(self.format.as_str(), "jpg"|"png"|"webp"|"avif") ||
            !(1..=100).contains(&self.quality) || self.output_width.max(self.output_height) > 32768 {
            return Err("invalidSettings");
        }
        Ok(())
    }
    fn command(&self, state: &Session, input: &Path, output: &Path, quality: u8) -> tokio::process::Command {
        let mut cmd = state.tool("vips");
        let options = if self.format == "png" { "compression=9,strip".into() } else { format!("Q={quality},strip") };
        let dest = format!("{}[{options}]", output.display());
        let (w,h) = (self.output_width, self.output_height);
        if w == 0 && h == 0 {
            cmd.arg("autorot").arg(input).arg(dest);
        } else {
            cmd.arg("thumbnail").arg(input).arg(dest)
                .arg(if w == 0 { 1000000 } else { w }.to_string())
                .arg(format!("--height={}", if h == 0 { 1000000 } else { h }));
            if w > 0 && h > 0 { cmd.arg("--size=force"); }
        }
        cmd.env("VIPS_CONCURRENCY", "2").env("VIPS_DISC_THRESHOLD", "64m");
        cmd
    }
}

#[tauri::command]
pub async fn encode_image(app: AppHandle, id: String, settings: Settings) -> Result<Value> {
    settings.validate()?;
    let state = session(&app);
    let (dir, cancel) = state.access(&id, |e| (e.dir.path().to_owned(), e.cancel.clone()))?;
    let _slot = tokio::select! {
        _ = cancel.cancelled() => return Err("cancelled"),
        slot = state.slots.acquire() => slot.map_err(|_| "busy")?,
    };
    let input = dir.join("upload");
    let output = dir.join(format!("image.{}", settings.format));
    let mut q = settings.quality;
    let size = loop {
        let mut cmd = settings.command(&state, &input, &output, q);
        let status = tokio::select! {
            _ = cancel.cancelled() => return Err("cancelled"),
            result = cmd.status() => result.map_err(|_| "encoderUnavailable")?,
        };
        if !status.success() { return Err("processingFailed"); }
        let bytes = output.metadata().map_err(|_| "processingFailed")?.len();
        if settings.max_size_kb == 0 || bytes <= settings.max_size_kb.saturating_mul(1024)
            || q <= 10 || settings.format == "png" { break bytes; }
        q -= 5;
    };
    let _ = std::fs::remove_file(input);
    app.asset_protocol_scope().allow_file(&output).map_err(|_| "forbidden")?;
    state.access(&id, |e| e.output = Some(output.clone()))?;
    Ok(json!({"id":id,"path":output,"size":size}))
}

#[test]
fn reject_arbitrary_extensions() {
    let mut s: Settings = serde_json::from_value(json!({"quality":85,"format":"webp","maxSizeKB":300})).unwrap();
    assert!(s.validate().is_ok());
    s.format = "../other".to_owned();
    assert!(s.validate().is_err());
}
