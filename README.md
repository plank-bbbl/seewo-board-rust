<div align="center">

# 希沃白板5 · Rust 重写版

**用 Rust 从零复刻的跨平台课堂白板 —— Windows / Linux / macOS / Android / Web**

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-eframe%2Fegui-orange.svg)](https://www.rust-lang.org/)
[![Release](https://img.shields.io/github/v/release/plank-bbbl/seewo-board-rust)](https://github.com/plank-bbbl/seewo-board-rust/releases)

> ⚠️ 非官方项目：从零复刻核心功能，不使用希沃的代码、素材或 logo，与希沃（Seewo）无任何关系。

![备课模式](docs/screenshot-prep.png)

![授课模式](docs/screenshot-teach.png)

</div>

## ✨ 功能

### 备课模式（默认打开）
- 🖥️ **希沃白板5 式布局**：顶部深色标题栏（课件名 - 已保存/未保存、文件/分享）、功能带 Ribbon、左侧页面栏、中间白色课件画布（16:9 页面边界）、右侧「属性 / 动画 / 版式与背景」面板、底部状态栏（第N页共M页、缩放）
- 🟢 **开始授课**：绿色大按钮一键进授课模式
- 🎀 **Ribbon**：文本、形状、多媒体、表格、课堂活动、思维导图、统计图表、几何、公式、函数、学科工具（图标自绘）
  - 形状/几何下拉面板：直线/矩形/圆/三角形/菱形/五边形/六边形/箭头/立方体/圆柱/圆锥/球体，选中在画布拖动画
  - 表格插入、思维导图骨架、柱状图、公式文本、y=x² 函数图像、直尺/量角器，真插入可拖动
  - 课堂活动：计时器、随机点名（真能用）；多媒体为占位框（文件插入未实现，面板明说）
- 📄 **页面栏**：「+ 新建页面」、缩略图带页码、选中高亮、右键复制/删除页面
- 🎨 **版式与背景**：白板/黑板/网格/横线背景预览切换，标题页/标题+正文版式一键插入；动画页签明说未实现

### 授课模式
- 全屏课件 + 底部悬浮工具条：选择/笔/荧光笔/橡皮/形状/文本、笔色、撤销、上一页/下一页（末页自动新建）
- 右上角「退出授课」回备课（Esc 也可以）

### 书写与文件
- ✏️ 钢笔（速度模拟压感、平滑）、荧光笔、橡皮、10 色笔盒、粗细；文本框；选择/移动/复制/删除
- ↩️ 撤销/重做（Ctrl+Z / Ctrl+Y）、清空本页、缩放平移
- 💾 保存/打开课件 JSON、导出 PNG；鼠标、触摸、触控笔都能写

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
