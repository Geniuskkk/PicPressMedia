use super::*;
use std::{collections::HashSet, fs::File};
use zip::{write::SimpleFileOptions, ZipWriter};

#[derive(serde::Deserialize)]
pub struct ExportItem { id: String, name: String }

fn valid(name: &str) -> bool {
    !name.contains(['\\', ':', '\0']) && name.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

#[tauri::command]
pub async fn export_zip(app: AppHandle, entries: Vec<ExportItem>, name: String, directory: String) -> Result<()> {
    let state = session(&app);
    let Some(path) = storage::destination(name, directory).await? else { return Ok(()) };
    tokio::task::spawn_blocking(move || {
        storage::write_export(&path, |out| {
            let mut seen = HashSet::new();
            let mut zip = ZipWriter::new(out);
            for item in entries {
                if !valid(&item.name) || !seen.insert(item.name.to_lowercase()) { return Err("invalidSettings"); }
                let source = state.access(&item.id, |e| e.output.clone())?.ok_or("notFound")?;
                let mut input = File::open(source).map_err(|_| "notFound")?;
                let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(true);
                zip.start_file(item.name, options).map_err(|_| "saveFailed")?;
                std::io::copy(&mut input, &mut zip).map_err(|_| "diskSpace")?;
            }
            zip.finish().map_err(|_| "saveFailed")?;
            Ok(())
        })
    }).await.map_err(|_| "saveFailed")?
}

#[test]
fn safe_archive_names() {
    assert!(valid("旅行/1.jpg"));
    for bad in ["/abs", "../escape", "dir/../escape", "C:/evil", "a\\b", "a//b"] { assert!(!valid(bad)); }
}

// Keep IPC batches small. All windows share the same native CPU budget.
#[tauri::command]
pub async fn encode_batch(app: AppHandle, ids: Vec<String>, settings: image::Settings, workers: usize) -> Result<Value> {
    if ids.len() > 8 || workers == 0 || workers > 8 { return Err("invalidSettings"); }
    let mut jobs = tokio::task::JoinSet::new();
    let mut results = serde_json::Map::new();
    let mut ids = ids.into_iter();
    loop {
        while jobs.len() < workers {
            let Some(id) = ids.next() else { break };
            let app = app.clone();
            let settings = settings.clone();
            jobs.spawn(async move {
                let result = image::encode_image(app, id.clone(), settings).await;
                (id, result.unwrap_or(Value::Null))
            });
        }
        let Some(next) = jobs.join_next().await else { break };
        let (id, result) = next.map_err(|_| "processingFailed")?;
        results.insert(id, result);
    }
    Ok(Value::Object(results))
}
