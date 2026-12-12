#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod storage;
mod image;
mod video;
mod batch;

use std::{collections::HashMap, path::PathBuf, sync::{Arc, Mutex}};
use tauri::{AppHandle, Manager};
use tokio_util::sync::CancellationToken;
use serde_json::Value;
use tempfile::TempDir;

type Result<T> = std::result::Result<T, &'static str>;

struct Entry {
    dir: TempDir,
    input: Option<PathBuf>,
    output: Option<PathBuf>,
    saved: Option<PathBuf>,
    info: Value,
    job: Value,
    cancel: CancellationToken,
}

#[derive(Clone)]
struct Session {
    root: Arc<TempDir>,
    _session_lock: Arc<std::fs::File>,
    media: PathBuf,
    entries: Arc<Mutex<HashMap<String, Entry>>>,
    slots: Arc<tokio::sync::Semaphore>,
}

impl Session {
    fn create(&self) -> Result<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let dir = tempfile::tempdir_in(self.root.path()).map_err(|_| "diskSpace")?;
        self.entries.lock().unwrap().insert(id.clone(), Entry {
            dir, input: None, output: None, saved: None,
            info: Value::Null, job: Value::Null, cancel: CancellationToken::new(),
        });
        Ok(id)
    }
    fn access<T>(&self, id: &str, f: impl FnOnce(&mut Entry) -> T) -> Result<T> {
        self.entries.lock().unwrap().get_mut(id).map(f).ok_or("notFound")
    }
    fn tool(&self, name: &str) -> tokio::process::Command {
        let exe = self.media.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        let mut cmd = tokio::process::Command::new(if cfg!(target_os="linux") && name == "vips" {
            PathBuf::from("/usr/bin/vips")
        } else { exe });
        if name == "vips" && !cfg!(target_os="linux") {
            cmd.env("VIPSHOME", &self.media).env("LIBHEIF_PLUGIN_PATH", self.media.join("lib/libheif"));
        }
        #[cfg(windows)]
        cmd.creation_flags(0x08000000);
        cmd.kill_on_drop(true);
        cmd
    }
}

fn session(app: &AppHandle) -> Session { app.state::<Session>().inner().clone() }

#[tauri::command]
fn cancel(state: tauri::State<'_, Session>, id: String) -> Result<()> {
    state.access(&id, |entry| entry.cancel.cancel())
}

#[tauri::command]
fn release(app: AppHandle, id: String) {
    if let Some(entry) = session(&app).entries.lock().unwrap().remove(&id) {
        entry.cancel.cancel();
        if let Some(path) = entry.output {
            let _ = app.asset_protocol_scope().forbid_file(path);
        }
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let root = app.path().app_cache_dir()?.join("sessions");
            std::fs::create_dir_all(&root)?;
            let temp = tempfile::Builder::new().prefix("session-").tempdir_in(root)?;
            let lock = std::fs::File::create(temp.path().join("active.lock"))?;
            lock.lock()?;
            let media = if cfg!(debug_assertions) {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("media")
            } else { app.path().resource_dir()?.join("media") };
            let cores = std::thread::available_parallelism().map_or(1, usize::from);
            app.manage(Session {
                root: Arc::new(temp), media, _session_lock: Arc::new(lock),
                entries: Default::default(),
                slots: Arc::new(tokio::sync::Semaphore::new((cores / 2).clamp(1, 4))),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            storage::begin_upload, storage::append_upload, storage::save, storage::directory,
            storage::cleanup, storage::reveal, batch::export_zip, batch::encode_batch, image::encode_image,
            video::register_video, video::start_video, video::read_job, cancel, release
        ])
        .build(tauri::generate_context!()).expect("Could not start PicPress Media")
        .run(|app, event| {
            match event {
                #[cfg(target_os="macos")]
                tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::CloseRequested { api, .. }, .. } => {
                    api.prevent_close();
                    if let Some(window) = app.get_webview_window(&label) { let _ = window.hide(); }
                }
                #[cfg(target_os="macos")]
                tauri::RunEvent::Reopen { .. } => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
                tauri::RunEvent::Exit => {
                    let state = session(app);
                    for entry in state.entries.lock().unwrap().values() { entry.cancel.cancel(); }
                    state.entries.lock().unwrap().clear();
                    let _ = std::fs::remove_dir_all(state.root.path());
                }
                _ => {}
            }
        });
}
