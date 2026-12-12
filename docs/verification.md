# 迁移验收 / Migration checks

先运行 `npm ci`，准备好对应平台的 Rust、Tauri CLI 和 libvips。命令均在仓库根目录执行。

| 命令 | 验证范围 |
| --- | --- |
| `npm run typecheck && npm run build:web` | Vue 类型与生产资源 |
| `npm run test:ipc` | 4 MiB 分块、取消清理、ZIP 重名与非法路径 |
| `npm run media && npm run smoke:media` | 准备本机依赖并实际调用 libvips、FFmpeg、FFprobe |
| `npm run test:rust` | 参数校验、ZIP 路径、导出中断、视频探测与实际编码 |
| `npx playwright install chromium && npm test` | 测试专用模拟 IPC 下的裁剪像素、目录、语言与视频状态 |
| `npm run build` | 生成平台安装包 |

## 待验证

- 在具备联网能力的开发机执行干净安装与 Rust 编译，提交首次生成的 Cargo.lock，复核原生依赖版本。
- 使用实际安装包验证应用启动、系统文件选择和拖放、预览、保存取消、重新导出及 macOS 隐藏和退出。确认进程退出后没有遗留编码进程。
- 分平台检查 EXIF、HEIF/AVIF、透明图片、文件夹冲突、大批量任务、低磁盘空间、10 GB 边界、PQ/HLG、Dolby Vision 拦截和中途取消。浏览器模拟测试无法覆盖原生 WebView。
- 同机同素材比较旧版与新版的安装包大小、冷启动中位数、空闲及处理峰值内存（含 WebView 与子进程）、耗时、画面尺寸与质量。完成前不作性能承诺。
- 确认发行包的签名、第三方依赖许可证与分发材料。仅在 GitHub Actions 上传构建产物，发布说明手工维护。自动更新保持关闭。

## 实现约束

Vue 使用哈希路由。CropperJS 将裁剪、翻转和旋转一次性烘焙成源像素尺寸 PNG。Rust 通过 libvips 命令行执行转换，限制同时运行的进程数。批量导入按组暂存，原生层调度组内编码并流式写入 ZIP。图片和拖入的视频按块传入，系统对话框选择的视频直接使用本地路径。Rust 维护随机会话 ID、任务、输出和取消状态。FFmpeg 进度经 IPC 查询，预览使用限定文件的资产协议。

The browser suite uses a test-only IPC adapter. Run native tests, packaged desktop checks and performance comparisons before distributing a release. Keep updates disabled until signing and release infrastructure are ready.
