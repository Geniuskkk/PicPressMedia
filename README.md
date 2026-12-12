# PicPress Media

本地图片编辑、批量导出和视频压缩工具。桌面端使用 Tauri 2、Rust、Vue 3 和 TypeScript。媒体文件在本机处理。项目处于迁移验证阶段。

## 中文

### 使用

- **单图**　选择、拖入或粘贴图片，在预览区裁剪、旋转、翻转。调整尺寸和质量后处理，拖动对比分割线查看画质，再选择保存位置。支持 JPEG、PNG、WebP、AVIF。目标体积为尽力达到的上限，PNG 采用无损压缩。
- **批量**　可导入文件夹、跨目录选图、取消处理和重试失败项。导出 ZIP 时可保留目录或平铺。输出重名时自动编号。
- **视频**　支持单文件最高 10 GB（十进制），优先用系统选择器直接读取。拖入文件会分块缓存到磁盘。支持 MP4、WebM，质量、目标体积或平均码率模式，分辨率、帧率、音轨和静音。目标体积超限时最多重试两次。退出前请保存结果。
- **设置**　提供中英文、系统/明暗主题、默认图片格式与质量、保存目录、并发上限及过期缓存清理。

### 安装与开发

从通过验证的构建中选择对应平台的安装包。macOS 将应用拖至 Applications，Windows 运行 NSIS 安装程序，Linux 使用系统包管理器安装 DEB 或 RPM。新旧应用使用不同标识符，但应用名称相同。macOS 并存时请为两个应用选择不同目录或名称，避免覆盖。

开发环境需要 Node.js 24.20+（24.x）、Rust stable（至少 1.89）以及对应平台的 Tauri 2 构建依赖。

- macOS 需要 Xcode Command Line Tools，执行 `brew install vips dylibbundler`。
- Windows 需要 MSVC C++、WebView2 和 MSYS2 UCRT64 的 libvips、libheif、pkgconf、binutils。将 UCRT64 的 bin 目录加入 PATH。
- Linux 需要 WebKitGTK 4.1、GTK3、OpenSSL、librsvg 开发包。图片处理依赖 `/usr/bin/vips` 和 AVIF 编解码插件。Ubuntu 24.04 安装 `libvips-tools`、`libheif-plugin-aomenc` 和 `libheif-plugin-aomdec`，Fedora 44 安装 `vips-tools` 和 `vips-heif`。完整系统依赖见 [CI](.github/workflows/build.yml)。

```sh
cargo install tauri-cli --version "^2" --locked
npm ci
npm start
```

`npm run build` 生成本机安装包。推送到 `main` 或发起 PR 时，GitHub Actions 并行运行前端检查和 Ubuntu 原生测试。

推送 `v*.*.*` 标签后，前端检查和四个平台的打包任务全部通过时，GitHub Actions 会将 macOS（仅 Apple 芯片）、Windows、Ubuntu 和 Fedora 安装包自动发布到 [Releases](https://github.com/Geniuskkk/PicPressMedia/releases)。手动运行 **Desktop checks and packages** 只生成 Artifacts。如需补发已成功的标签构建，可手动运行 **Publish desktop release**，填入原构建的运行 ID。

验证命令及未完成的验收项见 [验证清单](docs/verification.md)。[发布说明](release-notes/README.md)

## English

PicPress Media is a local desktop image editor, batch exporter and video compressor. The migration is under validation.

- Crop, rotate, flip, resize and compare images. Export JPEG, PNG, WebP or AVIF. Target sizes are best effort. PNG uses lossless compression.
- Import folders, select across directories, cancel, retry and export a flat ZIP or preserve folders.
- Select videos up to 10 GB directly from disk. Dropped files require extra temporary space. Choose MP4 or WebM, quality, size or bitrate mode, dimensions, frame rate and audio. Save results before quitting.
- Set the language, appearance, image defaults, destination and concurrency in Settings.

Install the matching verified DMG, NSIS installer, DEB or RPM. On macOS use separate folders or distinct app names to keep an older installation. For development use Node 24.20+ (24.x), stable Rust 1.89+, Tauri 2 prerequisites and the native dependencies in [CI](.github/workflows/build.yml). Run the commands above. Use `npm run build` to package.

[Verification](docs/verification.md) · [Release notes](release-notes/README.md) · [MIT with Commons Clause](LICENSE)
