# Sumi 映窗 · Linux 视觉小说实时超分与着色器滤镜

基于 **Tauri v2 + Rust + React + shadcn/ui + Framer Motion + OpenGL 3.3 Core** 构建的原生 Linux 视觉小说与游戏实时超分滤镜工作台。

## 核心特性

- **原生 Rust + OpenGL 3.3 Core 多通道 MRT 渲染器**：支持零拷贝 `DRI3 + EGL DMA-BUF` 导入（`GL_EXT_EGL_image_storage`）与 `XGetImage` CPU 自动回退，内置 **46 款** Magpie 兼容滤镜与新兴视觉小说神经网络超分模型（均已通过 GLSL 330 core / WebGL2 ES 3.00 双重校验）：
  - **新兴 VN / 动漫神经网络（×2）**：`ArtCNN_C4F16` / `ArtCNN_C4F16_DS`（去过锐）/ `ArtCNN_C4F16_DN`（降噪）、`CuNNy2 NVL`（`veryfast` / `fast` / `4x12 RGB` / `4x16 RGB`）、`k7_modernAnime_FHD_x2`（面向现代 1080p 动漫/视觉小说 → 4K 的 8 层 Real-ESRNet）。
  - **Anime4K 全系与经典神经网络**：`Anime4K` S/M/L 放大与修复、`Anime4K_Upscale_GAN_x2_S`、`FSRCNNX` / `FSRCNNX_LineArt`、`ACNet`。
  - **空间超分与高级重采样**：`AMD FSR 1.0`（`FSR_EASU` + `FSR_RCAS`）、`Snapdragon SGSR`、`CAS_Scaling`、`Jinc`（EWA 圆形重采样）、`SSimDownscaler`（结构保真下采样）、`Lanczos`、`Bicubic`、`Bilinear`、`Nearest`。
  - **锐化、修复、抗锯齿与复古像素**：`CAS`、`AdaptiveSharpen`、`FineSharp`、`LumaSharpen`、`Deband`（去色带去断层）、`FXAA_High`、`Anime4K_Thin_HQ`、`Anime4K_Denoise_Bilateral_Mode`、`Pixellate`、`SharpBilinear`、`MMPX ×2`、`xBRZ ×2`、`CRT_Geom`、`ImageAdjustment`。
- **通用两阶段 Launcher 识别 + 独立虚拟显示器**：自动按窗口尺寸比例与对话框属性区分游戏启动器与正式游戏窗口（支持 `F9` 手动切换直通/超分），支持 `Gamescope` 硬件加速无头模式与 `Xvfb + xauth` 隔离模式、Wine 前缀 / Proton 路径配置，以及 Steam 启动选项 `sumi-steam %command%`。
- **实时 WebGL2 截图对比工作台**：在「截图预览」标签内按需拉取 Rust 后端着色器图，与原生渲染器 100% 同步运行全部 46 款多通道 MRT 滤镜，支持拖拽分屏与 1×/2×/3× 放大镜。
- **游戏内实时帧率叠加层 HUD**：`F8` 开关、`Shift+F8` 切换四角位置，实时显示 FPS、帧时间波动曲线（Sparkline）、1% Low、采集后端与输入/输出分辨率。
- **分类检索滤镜编排器（支持 F7 实时热更新）**：支持分类筛选与搜索、拖拽排序、单步开关（保留参数）、全参数双控微调与 768 MiB 纹理池显存预估，完全兼容 Magpie JSON 方案导入与导出。

## 快捷键（映窗渲染窗口内）

| 按键 | 功能 |
|---|---|
| `F1` | 打开或关闭快捷键面板 |
| `F2` | 切换左右分屏对比（移动鼠标调整分界线），再按恢复游戏点击 |
| `F3` | 循环切换已保存的缩放方案 |
| `F4 / F5` | 整体滤镜强度减 / 加 5% |
| `F6` | 保存当前渲染画面至系统图片目录 |
| `F7` | 唤起主窗口滤镜编排器，保存后实时热更新当前渲染管线 |
| `F8 / Shift+F8` | 开关实时帧率监控 HUD / 切换显示角落 |
| `F9` | 手动切换「启动器直通」与「强制超分」模式 |
| `F11 / F12` | 切换全屏 / 返回主界面 |

## 如何看帧率

主窗口和 F8 叠加层的大号 **FPS** 表示最近一秒内，映窗成功绘制并提交了多少个新采集帧。读数反映画面更新频率，游戏引擎内部帧率和显示器刷新率可能与它不同。静止画面可降至 0 FPS，变动后会自动恢复。

- **采集** 统计采集端交给渲染器的新帧。SHM 和普通 CPU 采集会跳过像素完全相同的帧。DMA-BUF 通过 XDamage 通知和缓冲区更换判断更新，游戏反复提交的相同内容仍可能计入。无 XDamage 时，DMA-BUF 按采集轮询计数。
- **总提交** 包括 HUD、提示动画和窗口调整等重绘，因此可能高于渲染 FPS。**绘制+提交** 是 CPU 侧从开始绘制到交换缓冲区返回的耗时，包含等待时间。
- **帧时间** 和 **1% Low** 使用最近两秒的新帧间隔。1% Low 取最慢 1% 帧的平均间隔换算为 FPS。等待输入超过一秒会重置历史，绘制卡顿会保留。

启动时设置 `SUMI_STATS=1` 可在终端每秒查看采集后端、分辨率、各项帧率和绘制提交耗时。设置 `SUMI_CPU_CAPTURE=1` 可关闭 DMA-BUF 做对照。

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

# 运行 Rust 单元测试与 ABI / 滤镜图校验
cargo test --manifest-path src-tauri/Cargo.toml

# 在 Xvfb 下验证采集、全部滤镜的像素输出和预览着色器编译（需 glslangValidator）
xvfb-run -a cargo test --manifest-path src-tauri/Cargo.toml -- --include-ignored

# 构建发布版本（请勿直接使用裸 cargo build --release，否则缺少前端打包资源）
pnpm tauri build --no-bundle
```

配置保存在 `~/.config/Sumi/config.json`（首次启动时若存在旧版 Qt 配置 `~/.config/Sumi/Sumi.conf` 会自动迁移方案）。示例方案见 [VN.json](VN.json) 与 [SteinsGate-4K.json](SteinsGate-4K.json)。

## 来源与许可

本项目按 [GPL v3](LICENSE) 发布。所有上游着色器与神经网络模型（Magpie、ArtCNN、CuNNy2、Anime4K、FSRCNNX、ACNet、k7_modernAnime、AMD FSR/CAS、Qualcomm SGSR、MMPX 等）的版权与许可证声明详见 [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) 与 [Anime4K-LICENSE](Anime4K-LICENSE)。神经网络转换与双端 GLSL 校验脚本见 [scripts/build_shaders.py](scripts/build_shaders.py)。
