<div align="center">

# 希沃白板5 · Rust 重写版

**用 Rust 从零复刻的跨平台课堂白板 —— Windows / Linux / macOS / Android / Web**

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-eframe%2Fegui-orange.svg)](https://www.rust-lang.org/)
[![Release](https://img.shields.io/github/v/release/plank-bbbl/seewo-board-rust)](https://github.com/plank-bbbl/seewo-board-rust/releases)

> ⚠️ 非官方项目：从零复刻核心功能，不使用希沃的代码、素材或 logo，与希沃（Seewo）无任何关系。

![截图](docs/screenshot.png)

</div>

## ✨ 功能

- ✏️ **画布书写**：钢笔（速度模拟压感、平滑笔迹）、荧光笔（半透明宽笔）、橡皮擦、10 色笔盒、粗细调节
- 🔷 **图形工具**：直线、矩形、圆/椭圆、箭头；文本框输入；选择 / 移动 / 删除对象
- 📄 **多页白板**：新增 / 切换 / 删除页，左侧页缩略图列表
- ↩️ **撤销 / 重做**（Ctrl+Z / Ctrl+Y）、清空本页
- 🎨 **背景切换**：白板 / 黑板（绿）/ 网格 / 横线
- 🔍 **缩放平移**：按钮、Ctrl+滚轮、双指捏合；平移工具拖动画布
- 💾 **保存 / 打开**工程文件（JSON），**导出 PNG**
- 🖱️👆 鼠标、触摸、触控笔都能写；工具栏按课堂白板习惯布局（顶部功能条、左侧页面、底部笔盒）

## 📦 下载（Release）

到 [Releases](https://github.com/plank-bbbl/seewo-board-rust/releases) 下载对应平台：

| 平台 | 产物 | 说明 |
|---|---|---|
| Windows x86_64 | `seewo-board-rust-windows-x86_64.exe` | 双击运行 |
| Linux x86_64 | `seewo-board-rust-linux-x86_64` | `chmod +x` 后运行，需 libxkbcommon 等桌面库 |
| macOS Apple Silicon | `seewo-board-rust-macos-arm64` | 首次运行右键→打开（未签名） |
| macOS Intel | `seewo-board-rust-macos-x86_64` | 同上 |
| Android arm64 | `seewo-board-rust-android-arm64.apk` | 手机/平板安装，触摸书写 |
| Web | GitHub Pages 演示 | 浏览器直接打开 |

## 🖥️ 平台支持与验证情况

| 平台 | 构建 | 真机验证 |
|---|---|---|
| Linux x86_64 | ✅ 本地 release 构建 | ✅ 虚拟显示实际运行截图（见上图） |
| Windows | ✅ GitHub Actions 构建 | ⚠️ 未在 Windows 真机测试 |
| macOS (arm64/x86_64) | ✅ GitHub Actions 构建 | ⚠️ 未在 Mac 真机测试 |
| Android arm64 | ✅ GitHub Actions + cargo-apk 构建 APK | ⚠️ 未在手机真机安装测试 |
| Web (wasm) | ✅ wasm-bindgen 构建 | ⚠️ 演示页上线，浏览器实测以打开为准 |

## 🚀 从源码构建

```bash
cargo build --release
./target/release/seewo-board-rust
```

Android（需 Android SDK/NDK + cargo-apk）：

```bash
rustup target add aarch64-linux-android
cargo install cargo-apk
cargo apk build --release --target aarch64-linux-android --lib
```

Web（需 wasm32 target + wasm-bindgen-cli）：

```bash
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown --lib
wasm-bindgen --target web --out-dir dist-web target/wasm32-unknown-unknown/release/seewo_board_rust.wasm
cp web/index.html dist-web/
```

## ⚠️ 已知限制

- 导出 PNG 时文本以占位线条绘制（未内置字体光栅化），笔迹/图形完整导出
- 保存/打开使用顶部输入框里的文件路径（无系统文件对话框，为跨平台一致）
- 中文字体自动加载系统 CJK 字体（Windows 微软雅黑 / macOS 苹方 / Linux Noto / Android 系统字体）；Web 版无系统字体时中文可能缺字
- 橡皮擦为对象擦除（碰到整对象删除），不是像素擦除

## 🤝 贡献

欢迎 Issue / PR。提交前请 `cargo build --release` 通过。

## 📄 许可

[MIT](LICENSE) © 2026 鈴木
