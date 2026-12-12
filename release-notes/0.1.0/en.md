# PicPress Media 0.1.0 · Development preview

- Uses Tauri 2, Rust and Vue 3 with local IPC and a separate application identifier.
- Adds a sidebar, settings, system appearance and an image comparison slider.
- Processes images with libvips, including concurrent batches and ZIP export with folders.
- Uses FFmpeg for quality, size and bitrate modes with progress and cancellation.

Desktop and cross-platform validation is pending. Save results before quitting. Dropped videos require additional disk space.
