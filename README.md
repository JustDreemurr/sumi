# Sumi 映窗 · Linux 视觉小说实时超分与着色器滤镜

基于 **Tauri v2 + Rust + React + Framer Motion + OpenGL 3.3 Core** 重构的原生 Linux 视觉小说与游戏实时超分滤镜工作台。

## 核心特性

- **原生 Rust + OpenGL 3.3 Core 渲染器**：支持零拷贝 `DRI3 + EGL DMA-BUF` 导入（`GL_EXT_EGL_image_storage`）与 `XGetImage` CPU 自动回退，内置 4 套 Anime4K S 卷积神经网络模型（16 层 GLSL）、AMD FidelityFX CAS、Bicubic、Nearest、Bilinear、Lanczos 6-tap 抗振铃、ImageAdjustment 10 项调色。
- **独立虚拟显示器支持**：支持 `Gamescope` 硬件加速无头隔离运行与 `Xvfb + xauth` 隔离模式，自动转发键盘、鼠标与滚轮输入，兼容 Steam 启动项（`sumi-steam %command%`）。
- **实时 WebGL2 截图对比工作台**：在「截图预览」标签内直接运行与原生渲染器完全一致的 10 项着色器管线，支持平滑拖拽左右分屏对比与 1×/2×/3× 细节放大镜。
- **可视化滤镜编排器（支持 F7 实时热更新）**：支持丝滑拖拽排序、单步开关（保留参数）、全参数双控微调、实时分辨率流水线与 768 MiB 纹理池显存预估，兼容 Magpie JSON 导入与导出。

## 快捷键（映窗渲染窗口内）

| 按键 | 功能 |
|---|---|
| `F1` | 显示快捷键帮助 |
| `F2` | 切换左右分屏对比（移动鼠标调整分界线），再按恢复游戏点击 |
| `F3` | 循环切换已保存的缩放方案 |
| `F4 / F5` | 整体滤镜强度减 / 加 5% |
| `F6` | 保存当前渲染画面至系统图片目录 |
| `F7` | 唤起主窗口滤镜编排器，保存后实时热更新当前渲染管线 |
| `F8` | 切换实时性能 HUD（DMA-BUF/CPU、输入输出分辨率、采集/渲染/提交 FPS） |
| `F11 / F12` | 切换全屏 / 返回主界面 |

## 命令行用法

```sh
./sumi
./sumi --image "/path/to/screenshot.png"
./sumi -- wine "/path/to/game.exe"
./sumi --steam 412830
./sumi --virtual 1920x1080 -- <game command...>
```

## 构建与测试

Arch Linux 依赖：`webkit2gtk-4.1`、`gtk3`、`libx11`、`libxcomposite`、`libxdamage`、`libxtst`、`libxcb`、`mesa`（OpenGL 3.3 / EGL）、`rust`、`pnpm`；独立虚拟屏幕另需 `gamescope` 或 `xorg-server-xvfb` + `xorg-xauth`。

```sh
# 安装前端依赖
pnpm install

# 开发模式运行
pnpm tauri dev

# 运行 Rust 单元测试与 ABI 校验
cargo test --manifest-path src-tauri/Cargo.toml

# 构建发布版本
pnpm tauri build
```

配置保存在 `~/.config/Sumi/config.json`（首次启动时若存在旧版 Qt 配置 `~/.config/Sumi/Sumi.conf` 会自动迁移方案）。示例方案见 [VN.json](VN.json) 与 [SteinsGate-4K.json](SteinsGate-4K.json)。

## 来源与许可

本项目按 [GPL v3](LICENSE) 发布。参考 [Blinue/Magpie](https://github.com/Blinue/Magpie/tree/455885ec6a1e1130f135038eec53e1ee5ff5c762) 的 ScalingModesService、EffectDrawer 和 Effects，内嵌四套 [Anime4K](https://github.com/bloc97/Anime4K/tree/7684e9586f8dcc738af08a1cdceb024cc184f426) S 模型，保留 [bloc97 的 MIT 声明](Anime4K-LICENSE)。如需重新生成 `src-tauri/src/models.rs` 与 `src/lib/anime4kModels.ts`，可执行 `python3 convert.py /path/to/Magpie`。
