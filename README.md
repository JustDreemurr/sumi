# Sumi 映窗 · Linux 视觉小说实时超分与着色器滤镜

基于 **Tauri v2 + Rust + React + shadcn/ui + Framer Motion + OpenGL 3.3 Core** 构建的原生 Linux 视觉小说与游戏实时超分滤镜工作台。

## 核心特性

- **原生 Rust + OpenGL 3.3 Core 多通道 MRT 渲染器**：支持零拷贝 `DRI3 + EGL DMA-BUF` 导入（`GL_EXT_EGL_image_storage`）与 `XGetImage` CPU 自动回退，内置 **46 款** Magpie 兼容滤镜与新兴视觉小说神经网络超分模型（均已通过 GLSL 330 core / WebGL2 ES 3.00 双重校验）：
  - **新兴 VN / 动漫神经网络（×2）**：`ArtCNN_C4F16` / `ArtCNN_C4F16_DS`（去过锐）/ `ArtCNN_C4F16_DN`（降噪）、`CuNNy2 NVL`（`veryfast` / `fast` / `4x12 RGB` / `4x16 RGB`）、`k7_modernAnime_FHD_x2`（面向现代 1080p 动漫/视觉小说 → 4K 的 8 层 Real-ESRNet）。
  - **Anime4K 全系与经典神经网络**：`Anime4K` S/M/L 放大与修复、`Anime4K_Upscale_GAN_x2_S`、`FSRCNNX` / `FSRCNNX_LineArt`、`ACNet`。
  - **空间超分与高级重采样**：`AMD FSR 1.0`（`FSR_EASU` + `FSR_RCAS`）、`Snapdragon SGSR`、`CAS_Scaling`、`Jinc`（EWA 圆形重采样）、`SSimDownscaler`（结构保真下采样）、`Lanczos`、`Bicubic`、`Bilinear`、`Nearest`。
  - **锐化、修复、抗锯齿与复古像素**：`CAS`、`AdaptiveSharpen`、`FineSharp`、`LumaSharpen`、`Deband`（去色带去断层）、`FXAA_High`、`Anime4K_Thin_HQ`、`Anime4K_Denoise_Bilateral_Mode`、`Pixellate`、`SharpBilinear`、`MMPX ×2`、`xBRZ ×2`、`CRT_Geom`、`ImageAdjustment`。
- **通用两阶段 Launcher 识别 + 独立虚拟显示器**：自动按窗口尺寸比例与对话框属性区分游戏启动器与正式游戏窗口（支持 `F9` 手动切换直通/超分），支持 `Gamescope` 硬件加速无头模式与 `Xvfb + xauth` 隔离模式、Wine 前缀 / Proton 路径配置，以及 Steam 启动选项 `sumi-steam %command%`。
- **实时 WebGL2 截图对比工作台**：在「截图预览」标签内按需拉取 Rust 后端着色器图，按输出比例居中显示，支持全部 46 款滤镜、拖拽分屏与 1×/2×/3× 放大镜。
- **游戏内状态栏**：`F8` 开关、`Shift+F8` 切换四角位置，实时显示 FPS、帧时间波动曲线（Sparkline）、1% Low、采集后端与输入/输出分辨率。
- **游戏内截图与动态帧率**：默认保存最后一级滤镜输出，按内容变化调整渲染频率，可独立设置最低帧率和上限。
- **分类检索滤镜编排器（支持 F7 实时热更新）**：支持分类筛选与搜索、拖拽排序、单步开关（保留参数）、全参数双控微调与 768 MiB 纹理池显存预估，完全兼容 Magpie JSON 方案导入与导出。

## 快捷键（映窗渲染窗口内）

| 按键 | 功能 |
|---|---|
| `F1` | 打开或关闭快捷键面板 |
| `F2` | 切换左右分屏对比（移动鼠标调整分界线），再按恢复游戏点击 |
| `F3` | 循环切换已保存的缩放方案 |
| `F4 / F5` | 整体滤镜强度减 / 加 5% |
| `Alt+Shift+S` 或 `F6` | 保存最后一级滤镜输出的原尺寸 PNG |
| `F7` | 唤起主窗口滤镜编排器，保存后实时热更新当前渲染管线 |
| `F8 / Shift+F8` | 开关实时帧率监控 HUD / 切换显示角落 |
| `F9` | 手动切换「启动器直通」与「强制超分」模式 |
| `F11 / F12` | 切换全屏 / 返回主界面 |

## 游戏内截图

让映窗渲染窗口获得焦点，按 `Alt+Shift+S` 或 `F6`。默认保存到系统图片目录下的 `Screenshots` 子目录。可在主界面「渲染与输出 → 游戏内截图」选择目录、修改文件名模板，设置在下次启动映窗时生效。

- 截图读取最后一级滤镜的输出纹理，保留滤镜输出尺寸，不含窗口黑边、分屏线、状态栏和提示。窗口缩放和最后的屏幕强度混合不会写入图片。直通、无滤镜或强度为零时保存源图。
- 默认模板 `%PN:20%` 使用进程名前 20 个字符，重名时依次添加 ` (2)`、` (3)`。也可以使用 `%WT%`（窗口标题）或 `%PN:20%-%Y%%m%%D%-%H%%M%%S%-%MS%`（进程名和毫秒时间）。取不到进程名时使用来源文件名或 Sumi。
- GPU 读回和 PNG 编码分阶段执行，同时最多接受三张。正常退出映窗时会等已受理的截图保存完毕。成功和失败均有屏幕提示。

## 动态帧率和游戏内状态栏

「渲染与输出」默认最低 **10 FPS**，上限「自动」跟随映窗所在显示器的刷新率，无法识别时采用 60 Hz。旧版配置保留原帧率上限，可切换到「自动」。手动上限与刷新率取较低值。静止时按整帧间隔刷新，实际最低帧率可能略高于设置值。选择「仅新帧」可让静止画面的渲染帧率降至零。图片预览只在需要时重绘。动态调度不会生成插值帧。

- **FPS** 显示最近一秒内成功渲染并提交的新帧和最低帧率触发的刷新。游戏引擎帧率、显示器刷新率可能与它不同。
- **采集** 显示采集端识别到的新帧数。SHM 和普通 CPU 采集逐帧比较像素。DMA-BUF 结合 XDamage 和 GPU 像素对比，连续检测到变化后逐步跳过部分比较，遇到重复帧立即恢复逐帧检测。跳过检测时，相同内容也可能计为新帧。显卡不支持检测时回退到采集事件判断。
- **总提交** 包括状态栏、提示动画和窗口调整等重绘。**绘制+提交** 是 CPU 侧从开始绘制到交换缓冲区返回的耗时，包含等待时间。
- **帧时间** 和 **1% Low** 使用最近两秒的渲染帧间隔。1% Low 取最慢 1% 帧的平均间隔换算为 FPS。等待输入超过一秒会重置历史，绘制卡顿会保留。

截图与调度参考 [Magpie 的 Renderer](https://github.com/Blinue/Magpie/blob/6964bacf712ecf9bda8778db73f986fc262e3697/src/Magpie.Core/Renderer.cpp)、[StepTimer](https://github.com/Blinue/Magpie/blob/6964bacf712ecf9bda8778db73f986fc262e3697/src/Magpie.Core/StepTimer.cpp) 和 [FrameSourceBase](https://github.com/Blinue/Magpie/blob/6964bacf712ecf9bda8778db73f986fc262e3697/src/Magpie.Core/FrameSourceBase.cpp)，在 Linux 上用 OpenGL 和 X11 实现。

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

### 截图工作台回归验证

从项目根目录运行。需要 Node.js 22.18 或更高版本、可供 Node 加载的 Playwright、Chromium，以及安装了 Pillow 和 NumPy 的 Python 3。若 Chromium 路径不同，可设置环境变量 `CHROMIUM`。测试使用构建后的前端，通过测试接口提供 Rust 实际导出的着色器图，避免普通浏览器预览的直通回退。

```sh
pnpm run build
python3 scripts/workbench_chart.py
V=src-tauri/target/verification
cargo run --offline --locked --manifest-path src-tauri/Cargo.toml --example export_graphs > "$V/graphs.json"
node scripts/check-workbench.mjs "$V" 800 450
python3 scripts/check-workbench-pixels.py "$V"
```

输出在 `$V/workbench`，包括每项最后一级滤镜的 PNG、分屏截图、通道记录和 `pixels.csv`。可将目标区域改为 1600 × 900 复测。最近邻按最大整数倍检查，SSim 使用指定的下采样尺寸。另测红通道增益、两条滤镜链，以及三种 ArtCNN 的超宽输入。

## 来源与许可

本项目按 [GPL v3](LICENSE) 发布。所有上游着色器与神经网络模型（Magpie、ArtCNN、CuNNy2、Anime4K、FSRCNNX、ACNet、k7_modernAnime、AMD FSR/CAS、Qualcomm SGSR、MMPX 等）的版权与许可证声明详见 [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) 与 [Anime4K-LICENSE](Anime4K-LICENSE)。神经网络转换与双端 GLSL 校验脚本见 [scripts/build_shaders.py](scripts/build_shaders.py)。
