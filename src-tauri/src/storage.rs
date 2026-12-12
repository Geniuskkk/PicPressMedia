use super::*;
use std::{fs, io::{Read, Write}, path::Path};
use tauri::ipc::{Request, InvokeBody};
use tempfile::NamedTempFile;

pub const MAX_BYTES: u64 = 10_000_000_000;

#[tauri::command]
pub fn begin_upload(state: tauri::State<'_, Session>) -> Result<String> {
    state.create()
}

#[tauri::command]
pub fn append_upload(state: tauri::State<'_, Session>, request: Request<'_>) -> Result<()> {
    let id = request.headers().get("x-upload").and_then(|x| x.to_str().ok()).ok_or("notFound")?;
    let InvokeBody::Raw(bytes) = request.body() else { return Err("uploadFailed") };
    let path = state.access(id, |e| e.dir.path().join("upload"))?;
    let mut f = fs::OpenOptions::new().create(true).append(true).open(path).map_err(|_| "diskSpace")?;
    if f.metadata().map_err(|_| "uploadFailed")?.len() + bytes.len() as u64 > MAX_BYTES {
        return Err("fileTooLarge");
    }
    f.write_all(bytes).map_err(|_| "diskSpace")
}

#[tauri::command]
pub async fn directory() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new().pick_folder().await.map(|p| p.path().to_owned())
}

pub async fn destination(name: String, directory: String) -> Result<Option<PathBuf>> {
    if name.is_empty() || name.contains(['/', '\\', ':', '\0']) || name == "." || name == ".." {
        return Err("saveFailed");
    }
    let mut dlg = rfd::AsyncFileDialog::new().set_file_name(name);
    if !directory.is_empty() { dlg = dlg.set_directory(directory); }
    Ok(dlg.save_file().await.map(|p| p.path().to_owned()))
}

// Stage on the destination volume. Never leave an incomplete export at the chosen path.
pub fn write_export(path: &Path, write: impl FnOnce(&mut fs::File) -> Result<()>) -> Result<()> {
    let stamp = || fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()));
    let original = stamp();
    let mut tmp = NamedTempFile::new_in(path.parent().ok_or("saveFailed")?).map_err(|_| "saveFailed")?;
    write(tmp.as_file_mut())?;
    tmp.as_file().sync_all().map_err(|_| "diskSpace")?;
    if original != stamp() { return Err("destinationChanged"); }
    if original.is_none() {
        tmp.persist_noclobber(path).map_err(|_| "destinationChanged")?;
    } else {
        tmp.persist(path).map_err(|_| "saveFailed")?;
    }
    Ok(())
}

#[tauri::command]
pub async fn save(app: AppHandle, id: String, name: String, directory: String) -> Result<bool> {
    let state = session(&app);
    let (source, token) = state.access(&id, |e| {
        e.cancel = CancellationToken::new();
        (e.output.clone(), e.cancel.clone())
    })?;
    let source = source.ok_or("notFound")?;
    let Some(path) = destination(name, directory).await? else { return Ok(false) };
    if let Ok(target) = path.canonicalize() {
        if state.entries.lock().unwrap().values().any(|e| e.input.as_ref() == Some(&target)) {
            return Err("sourceOverwrite");
        }
    }
    tokio::task::spawn_blocking(move || {
        write_export(&path, |out| {
            let mut input = fs::File::open(source).map_err(|_| "notFound")?;
            let mut buf = vec![0; 1024 * 1024];
            loop {
                if token.is_cancelled() { return Err("cancelled"); }
                let n = input.read(&mut buf).map_err(|_| "saveFailed")?;
                if n == 0 { break; }
                out.write_all(&buf[..n]).map_err(|_| "diskSpace")?;
            }
            Ok(())
        })?;
        state.access(&id, |e| e.saved = Some(path))?;
        Ok(true)
    }).await.map_err(|_| "saveFailed")?
}

#[tauri::command]
pub fn reveal(state: tauri::State<'_, Session>, id: String) -> Result<()> {
    let path = state.access(&id, |e| e.saved.clone())?.ok_or("notFound")?;
    let folder = path.parent().ok_or("notFound")?;
    let tool = if cfg!(windows) { "explorer" } else if cfg!(target_os="macos") { "open" } else { "xdg-open" };
    std::process::Command::new(tool).arg(folder).spawn().map_err(|_| "notFound")?;
    Ok(())
}

#[tauri::command]
pub fn cleanup(state: tauri::State<'_, Session>) -> Result<usize> {
    let root = state.root.path();
    let dirs = fs::read_dir(root.parent().ok_or("notFound")?).map_err(|_| "notFound")?;
    let mut count = 0;
    for entry in dirs.flatten() {
        let path = entry.path();
        if path == root || !entry.file_name().to_string_lossy().starts_with("session-") { continue; }
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        if meta.is_dir() && meta.modified().ok().and_then(|m| m.elapsed().ok()).is_some_and(|t| t.as_secs() > 604800)
        {
            let Ok(lock) = fs::OpenOptions::new().read(true).write(true).open(path.join("active.lock")) else { continue };
            if lock.try_lock().is_err() { continue; }
            drop(lock);
            if fs::remove_dir_all(path).is_ok() { count += 1; }
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_export_preserves_previous_file() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("previous.mp4");
        fs::write(&dest, b"previous").unwrap();
        let result = write_export(&dest, |file| {
            file.write_all(b"incomplete").unwrap();
            Err("cancelled")
        });
        assert_eq!(result, Err("cancelled"));
        assert_eq!(fs::read(&dest).unwrap(), b"previous");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
