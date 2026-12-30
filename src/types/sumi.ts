export interface Size2D {
  width: number;
  height: number;
}

export interface Step {
  kind: number;
  scalingType: number;
  x: number;
  y: number;
  enabled: boolean;
  params: Record<string, number>;
}

export interface Profile {
  name: string;
  steps: Step[];
}

export interface AppConfig {
  profiles: Profile[];
  selected: number;
  amount: number;
  fps_index: number;
  min_fps: number;
  screenshots_dir: string;
  screenshot_template: string;
  full: boolean;
  virtual_size: string;
  virtual_gpu: boolean;
  wine_prefix: string;
  proton_path: string;
  steam_id: string;
  auto_skip_launcher: boolean;
  launcher_size_ratio: number;
  show_fps_overlay: boolean;
  fps_overlay_position: "top-left" | "top-right" | "bottom-left" | "bottom-right";
  display_migration: boolean;
}

export interface WindowInfo {
  id: number;
  title: string;
  width: number;
  height: number;
}

export interface MonitorInfo {
  index: number;
  name: string;
  width: number;
  height: number;
  scale_factor: number;
}

export interface SystemCapabilities {
  has_x11: boolean;
  has_wayland: boolean;
  has_gamescope: boolean;
  has_xvfb: boolean;
  has_wine: boolean;
  has_steam: boolean;
  sumi_steam_path: string;
  steam_launch_option: string;
  config_path: string;
  initial_steam_id: string | null;
}

export interface ImagePreviewData {
  data_url: string;
  width: number;
  height: number;
  path: string;
}

export interface ImportResult {
  added: number;
  errors: string[];
  config: AppConfig;
}

export interface ViewerStatsEvent {
  backend: string;
  src_w: number;
  src_h: number;
  dst_w: number;
  dst_h: number;
  capture_fps: number;
  render_fps: number;
  swap_fps: number;
}

export interface OpenEditorEvent {
  profile_index: number;
  profile: Profile;
  source_size: Size2D;
  viewport_size: Size2D;
}

export interface ParamSpec {
  key: string;
  label: string;
  def: number;
  min: number;
  max: number;
  step?: number;
}

export type EffectCategory =
  | "vn_neural"
  | "anime4k"
  | "classic_neural"
  | "spatial_sr"
  | "resample"
  | "sharpen"
  | "restore_aa"
  | "pixel_retro"
  | "color";

export const EFFECT_CATEGORIES: readonly { id: EffectCategory; label: string }[] = [
  { id: "vn_neural", label: "新兴 VN 神经" },
  { id: "anime4k", label: "Anime4K" },
  { id: "classic_neural", label: "经典神经" },
  { id: "spatial_sr", label: "空间超分" },
  { id: "resample", label: "重采样" },
  { id: "sharpen", label: "锐化" },
  { id: "restore_aa", label: "修复与抗锯齿" },
  { id: "pixel_retro", label: "像素与复古" },
  { id: "color", label: "调色" },
] as const;

export interface EffectMeta {
  kind: number;
  id: string;
  label: string;
  shortLabel: string;
  tag: string;
  category: EffectCategory;
  description: string;
  scalable: boolean;
  isDouble: boolean;
  peakTemps: number;
  specs: ParamSpec[];
}

export type WireSlotRef =
  | { kind: "input" }
  | { kind: "temp"; slot: number };

export interface WireShaderPass {
  id: string;
  inputs: WireSlotRef[];
  outputs: number[];
  size: "input" | "output";
  glsl: string;
}

export const FPS_OPTIONS = [30, 60, 15, 90, 120, 144, 160, 0] as const;

export const SCALE_LABELS = [
  "相对上一步",
  "适应输出区域",
  "指定像素尺寸",
  "拉伸填满",
  "最大整数倍",
] as const;

export const RESOLUTION_PRESETS = [
  "1280x720",
  "1920x1080",
  "1600x900",
  "1280x960",
  "1024x768",
  "800x600",
  "640x480",
] as const;

export const EFFECT_META: readonly EffectMeta[] = [
  // 0..=9 (preserved indices)
  {
    kind: 0,
    id: "Anime4K\\Anime4K_Upscale_S",
    label: "Anime4K · 放大 S ×2",
    shortLabel: "Anime4K S ×2",
    tag: "CNN ×2",
    category: "anime4k",
    description: "轻量 4 层卷积神经网络实时 2 倍超分，低开销重建动漫线条与对白边缘。",
    scalable: false,
    isDouble: true,
    peakTemps: 2,
    specs: [],
  },
  {
    kind: 1,
    id: "Anime4K\\Anime4K_Upscale_Denoise_S",
    label: "Anime4K · 降噪放大 S ×2",
    shortLabel: "A4K 降噪 S ×2",
    tag: "CNN ×2",
    category: "anime4k",
    description: "在 2 倍超分的同时抑制压缩块效应与背景噪点，适合老旧 CG 资源。",
    scalable: false,
    isDouble: true,
    peakTemps: 2,
    specs: [],
  },
  {
    kind: 2,
    id: "Anime4K\\Anime4K_Restore_S",
    label: "Anime4K · 修复 S",
    shortLabel: "A4K 修复 S",
    tag: "CNN",
    category: "anime4k",
    description: "保持原分辨率重建退化的细线条并抑制振铃伪影。",
    scalable: false,
    isDouble: false,
    peakTemps: 2,
    specs: [],
  },
  {
    kind: 3,
    id: "Anime4K\\Anime4K_Restore_Soft_S",
    label: "Anime4K · 柔和修复 S",
    shortLabel: "A4K 柔修 S",
    tag: "CNN",
    category: "anime4k",
    description: "更温和的画质恢复模型，保留原画颗粒质感，不易使黑线变粗。",
    scalable: false,
    isDouble: false,
    peakTemps: 2,
    specs: [],
  },
  {
    kind: 4,
    id: "CAS\\CAS",
    label: "CAS · 自适应锐化",
    shortLabel: "CAS 锐化",
    tag: "SHARP",
    category: "sharpen",
    description: "AMD FidelityFX 局部对比度自适应锐化，增强纹理清晰度且避免过冲。",
    scalable: false,
    isDouble: false,
    peakTemps: 0,
    specs: [{ key: "sharpness", label: "锐度", def: 0.4, min: 0, max: 1, step: 0.01 }],
  },
  {
    kind: 5,
    id: "Bicubic",
    label: "Bicubic · 双三次",
    shortLabel: "Bicubic",
    tag: "SCALE",
    category: "resample",
    description: "可调 B / C 权重的双三次重采样（B=0, C=0.5 为 Catmull-Rom）。",
    scalable: true,
    isDouble: false,
    peakTemps: 0,
    specs: [
      { key: "paramB", label: "参数 B", def: 0.33, min: 0, max: 1, step: 0.01 },
      { key: "paramC", label: "参数 C", def: 0.33, min: 0, max: 1, step: 0.01 },
    ],
  },
  {
    kind: 6,
    id: "Nearest",
    label: "Nearest · 最近邻",
    shortLabel: "Nearest",
    tag: "PIXEL",
    category: "resample",
    description: "无插值锐利像素采样，搭配整数倍缩放完美呈现像素艺术。",
    scalable: true,
    isDouble: false,
    peakTemps: 0,
    specs: [],
  },
  {
    kind: 7,
    id: "Bilinear",
    label: "Bilinear · 双线性",
    shortLabel: "Bilinear",
    tag: "SCALE",
    category: "resample",
    description: "轻量快速的平滑线性缩放，可用于快速缩放或下采样。",
    scalable: true,
    isDouble: false,
    peakTemps: 0,
    specs: [],
  },
  {
    kind: 8,
    id: "Lanczos",
    label: "Lanczos · 6 抽头",
    shortLabel: "Lanczos 6T",
    tag: "SCALE",
    category: "resample",
    description: "6 抽头 sinc 重采样配合抗振铃钳位，适合高精度缩放到物理分辨率。",
    scalable: true,
    isDouble: false,
    peakTemps: 0,
    specs: [{ key: "ARStrength", label: "抗振铃", def: 0.5, min: 0, max: 1, step: 0.01 }],
  },
  {
    kind: 9,
    id: "ImageAdjustment",
    label: "ImageAdjustment · 调色",
    shortLabel: "调色分级",
    tag: "COLOR",
    category: "color",
    description: "精细调整饱和度、明度、对比度、黑位、伽马曲线与 RGB 三通道增益。",
    scalable: false,
    isDouble: false,
    peakTemps: 0,
    specs: [
      { key: "saturation", label: "饱和度", def: 1.0, min: 0, max: 5, step: 0.02 },
      { key: "luminance", label: "明度", def: 1.0, min: 0, max: 2, step: 0.02 },
      { key: "contrast", label: "对比度", def: 1.0, min: 0, max: 10, step: 0.02 },
      { key: "brightBoost", label: "亮度增益", def: 0.0, min: -1, max: 1, step: 0.01 },
      { key: "blackLevel", label: "黑位", def: 0.0, min: -1, max: 1, step: 0.01 },
      { key: "targetGamma", label: "目标伽马", def: 2.2, min: 0.01, max: 5, step: 0.02 },
      { key: "monitorGamma", label: "屏幕伽马", def: 2.2, min: 0.01, max: 5, step: 0.02 },
      { key: "r", label: "红通道 R", def: 1.0, min: 0, max: 2, step: 0.01 },
      { key: "g", label: "绿通道 G", def: 1.0, min: 0, max: 2, step: 0.01 },
      { key: "b", label: "蓝通道 B", def: 1.0, min: 0, max: 2, step: 0.01 },
    ],
  },
  // 10..=17 Emerging VN / Anime Neural Models
  {
    kind: 10,
    id: "CuNNy2\\CuNNy-veryfast-NVL",
    label: "CuNNy2 · VeryFast NVL ×2",
    shortLabel: "CuNNy2 VF ×2",
    tag: "NEW ×2",
    category: "vn_neural",
    description: "新兴 CuNNy2 系列超轻量 NVL 模型，核显/高刷也能流畅运行的 2× 动漫亮度超分。",
    scalable: false,
    isDouble: true,
    peakTemps: 4,
    specs: [],
  },
  {
    kind: 11,
    id: "CuNNy2\\CuNNy-fast-NVL",
    label: "CuNNy2 · Fast NVL ×2",
    shortLabel: "CuNNy2 Fast ×2",
    tag: "NEW ×2",
    category: "vn_neural",
    description: "CuNNy2 高速 NVL 模型，在极低 GPU 占用下提供干净锐利的视觉小说立绘线条。",
    scalable: false,
    isDouble: true,
    peakTemps: 6,
    specs: [],
  },
  {
    kind: 12,
    id: "CuNNy2\\CuNNy-4x12-NVL",
    label: "CuNNy2 · 4×12 NVL RGB ×2",
    shortLabel: "CuNNy2 4×12",
    tag: "RGB ×2",
    category: "vn_neural",
    description: "全 RGB 三通道训练的 CuNNy2 4×12 NVL 模型，色彩边缘无渗色，极适合高精细立绘与 UI 字体。",
    scalable: false,
    isDouble: true,
    peakTemps: 6,
    specs: [],
  },
  {
    kind: 13,
    id: "CuNNy2\\CuNNy-4x16-NVL",
    label: "CuNNy2 · 4×16 NVL RGB ×2",
    shortLabel: "CuNNy2 4×16",
    tag: "RGB ×2",
    category: "vn_neural",
    description: "旗舰级全 RGB CuNNy2 4×16 NVL 网络，中高端独显（如 RTX 40 系列）首选的高保真视觉小说超分。",
    scalable: false,
    isDouble: true,
    peakTemps: 8,
    specs: [],
  },
  {
    kind: 14,
    id: "ArtCNN\\ArtCNN_C4F16",
    label: "ArtCNN · C4F16 标准 ×2",
    shortLabel: "ArtCNN ×2",
    tag: "NEW ×2",
    category: "vn_neural",
    description: "专为插画、动漫与视觉小说 CG 训练的新一代残差 CNN，线稿自然、质感极佳且极少油画感。",
    scalable: false,
    isDouble: true,
    peakTemps: 12,
    specs: [],
  },
  {
    kind: 15,
    id: "ArtCNN\\ArtCNN_C4F16_DS",
    label: "ArtCNN · C4F16 DS 去过锐 ×2",
    shortLabel: "ArtCNN DS ×2",
    tag: "NEW ×2",
    category: "vn_neural",
    description: "ArtCNN De-Sharpen 变体，专门修复原生已被过度锐化或带有白边振铃的 Galgame CG。",
    scalable: false,
    isDouble: true,
    peakTemps: 12,
    specs: [],
  },
  {
    kind: 16,
    id: "ArtCNN\\ArtCNN_C4F16_DN",
    label: "ArtCNN · C4F16 DN 降噪 ×2",
    shortLabel: "ArtCNN DN ×2",
    tag: "NEW ×2",
    category: "vn_neural",
    description: "ArtCNN De-Noise 变体，2× 超分同时抹平 JPEG/WebP/旧引擎视频压缩噪点与块效应。",
    scalable: false,
    isDouble: true,
    peakTemps: 12,
    specs: [],
  },
  {
    kind: 17,
    id: "k7_modernAnime_FHD_x2",
    label: "k7 · ModernAnime FHD ×2",
    shortLabel: "k7 ESRNet ×2",
    tag: "ESR ×2",
    category: "vn_neural",
    description: "面向现代 1080p 动漫/视觉小说 → 4K 蒸馏的 8 层 PReLU Real-ESRNet，细节质感与清晰度极强。",
    scalable: false,
    isDouble: true,
    peakTemps: 8,
    specs: [],
  },
  // 18..=27 Upgraded Anime4K & Classic Neural Models
  {
    kind: 18,
    id: "Anime4K\\Anime4K_Upscale_L",
    label: "Anime4K · 放大 L ×2",
    shortLabel: "Anime4K L ×2",
    tag: "CNN ×2",
    category: "anime4k",
    description: "Anime4K 大型双 MRT 网络，比 S 版通道数翻倍，边缘平滑度与线条连贯性明显更优。",
    scalable: false,
    isDouble: true,
    peakTemps: 5,
    specs: [],
  },
  {
    kind: 19,
    id: "Anime4K\\Anime4K_Upscale_Denoise_L",
    label: "Anime4K · 降噪放大 L ×2",
    shortLabel: "A4K 降噪 L ×2",
    tag: "CNN ×2",
    category: "anime4k",
    description: "Anime4K L 级降噪超分网络，适合 720p 或存在压缩瑕疵的经典视觉小说。",
    scalable: false,
    isDouble: true,
    peakTemps: 5,
    specs: [],
  },
  {
    kind: 20,
    id: "Anime4K\\Anime4K_Restore_M",
    label: "Anime4K · 修复 M",
    shortLabel: "A4K 修复 M",
    tag: "CNN",
    category: "anime4k",
    description: "7 层密集跳跃连接的中型修复网络，有效清理模糊、双线性残影与老旧重编码损伤。",
    scalable: false,
    isDouble: false,
    peakTemps: 6,
    specs: [],
  },
  {
    kind: 21,
    id: "Anime4K\\Anime4K_Restore_L",
    label: "Anime4K · 修复 L",
    shortLabel: "A4K 修复 L",
    tag: "CNN",
    category: "anime4k",
    description: "高容量 Anime4K 修复模型，重建退化线条与微弱细节。",
    scalable: false,
    isDouble: false,
    peakTemps: 4,
    specs: [],
  },
  {
    kind: 22,
    id: "Anime4K\\Anime4K_Restore_Soft_M",
    label: "Anime4K · 柔和修复 M",
    shortLabel: "A4K 柔修 M",
    tag: "CNN",
    category: "anime4k",
    description: "7 层密集跳跃柔和修复，保留手绘笔触与胶片颗粒。",
    scalable: false,
    isDouble: false,
    peakTemps: 6,
    specs: [],
  },
  {
    kind: 23,
    id: "Anime4K\\Anime4K_Restore_Soft_L",
    label: "Anime4K · 柔和修复 L",
    shortLabel: "A4K 柔修 L",
    tag: "CNN",
    category: "anime4k",
    description: "大型柔和修复模型，兼顾线条净化与原画柔和过渡。",
    scalable: false,
    isDouble: false,
    peakTemps: 4,
    specs: [],
  },
  {
    kind: 24,
    id: "Anime4K\\Anime4K_Upscale_GAN_x2_S",
    label: "Anime4K · GAN 放大 S ×2",
    shortLabel: "A4K GAN ×2",
    tag: "GAN ×2",
    category: "anime4k",
    description: "基于对抗生成网络训练的 2× 超分模型，线条锐度与纹理重建更具立体感。",
    scalable: false,
    isDouble: true,
    peakTemps: 8,
    specs: [],
  },
  {
    kind: 25,
    id: "FSRCNNX\\FSRCNNX",
    label: "FSRCNNX · 8-0-4-1 ×2",
    shortLabel: "FSRCNNX ×2",
    tag: "CNN ×2",
    category: "classic_neural",
    description: "经典 5×5 + 4 层映射的 PReLU 亮度超分网络，自然耐看，几乎不引入虚假纹理。",
    scalable: false,
    isDouble: true,
    peakTemps: 6,
    specs: [],
  },
  {
    kind: 26,
    id: "FSRCNNX\\FSRCNNX_LineArt",
    label: "FSRCNNX · LineArt 线条 ×2",
    shortLabel: "FSRCNNX LA",
    tag: "CNN ×2",
    category: "classic_neural",
    description: "针对二次元线稿专门微调的 FSRCNNX 经典款，深受视觉小说玩家喜爱的平衡方案。",
    scalable: false,
    isDouble: true,
    peakTemps: 6,
    specs: [],
  },
  {
    kind: 27,
    id: "ACNet",
    label: "ACNet · 9 层超分 ×2",
    shortLabel: "ACNet ×2",
    tag: "CNN ×2",
    category: "classic_neural",
    description: "Anime4KCPP 经典的 9 层深度卷积超分网络，黑色描边利落干净、层次分明。",
    scalable: false,
    isDouble: true,
    peakTemps: 4,
    specs: [],
  },
  // 28..=31 Spatial Super-Resolution
  {
    kind: 28,
    id: "FSR\\FSR_EASU",
    label: "AMD FSR · EASU 空间超分",
    shortLabel: "FSR EASU",
    tag: "FSR",
    category: "spatial_sr",
    description: "AMD FidelityFX Super Resolution 1.0 12 抽头边缘自适应空间放大，推荐搭配 FSR RCAS。",
    scalable: true,
    isDouble: false,
    peakTemps: 0,
    specs: [],
  },
  {
    kind: 29,
    id: "FSR\\FSR_RCAS",
    label: "AMD FSR · RCAS 稳健锐化",
    shortLabel: "FSR RCAS",
    tag: "FSR",
    category: "spatial_sr",
    description: "AMD FSR 配套稳健自适应锐化，有效压制噪点与过冲，常置于超分步骤之后。",
    scalable: false,
    isDouble: false,
    peakTemps: 0,
    specs: [{ key: "sharpness", label: "锐度", def: 0.87, min: 0, max: 1, step: 0.01 }],
  },
  {
    kind: 30,
    id: "SGSR",
    label: "Snapdragon SGSR · 边缘超分",
    shortLabel: "SGSR 超分",
    tag: "SGSR",
    category: "spatial_sr",
    description: "高通骁龙单通道边缘定向 Lanczos 超分，速度快、对 3D/2D 混合画面及 UI 文字友好。",
    scalable: true,
    isDouble: false,
    peakTemps: 0,
    specs: [
      { key: "EdgeSharpness", label: "边缘锐度", def: 2.0, min: 0, max: 10, step: 0.1 },
      { key: "EdgeThreshold", label: "边缘阈值", def: 8.0, min: 0, max: 16, step: 0.2 },
    ],
  },
  {
    kind: 31,
    id: "CAS\\CAS_Scaling",
    label: "CAS · 自适应锐化缩放",
    shortLabel: "CAS 缩放",
    tag: "CAS",
    category: "spatial_sr",
    description: "单通道完成缩放与 AMD CAS 对比度自适应锐化，适合轻度放大。",
    scalable: true,
    isDouble: false,
    peakTemps: 0,
    specs: [{ key: "sharpness", label: "锐度", def: 0.4, min: 0, max: 1, step: 0.01 }],
  },
  // 32..=33 Advanced Resamplers
  {
    kind: 32,
    id: "Jinc",
    label: "Jinc · EWA 圆形重采样",
    shortLabel: "Jinc EWA",
    tag: "SCALE",
    category: "resample",
    description: "二维圆形对称 EWA Jinc2 重采样，斜线锯齿比可分离 Lanczos 更少，带抗振铃钳位。",
    scalable: true,
    isDouble: false,
    peakTemps: 0,
    specs: [
      { key: "windowSinc", label: "窗函数", def: 0.5, min: 0, max: 1, step: 0.01 },
      { key: "sinc", label: "Sinc 参数", def: 0.825, min: 0, max: 1, step: 0.005 },
      { key: "ARStrength", label: "抗振铃", def: 0.5, min: 0, max: 1, step: 0.05 },
    ],
  },
  {
    kind: 33,
    id: "SSimDownscaler",
    label: "SSimDownscaler · 结构保真下采样",
    shortLabel: "SSim 下采样",
    tag: "DOWN",
    category: "resample",
    description: "基于结构相似度方差匹配的高质量下采样器，将 2× 超分结果缩回 1440p/1080p 时保留最多微细节。",
    scalable: true,
    isDouble: false,
    peakTemps: 2,
    specs: [{ key: "oversharp", label: "过锐化补偿", def: 1.0, min: 1.0, max: 3.0, step: 0.05 }],
  },
  // 34..=36 Sharpeners
  {
    kind: 34,
    id: "Sharpen\\AdaptiveSharpen",
    label: "AdaptiveSharpen · 自适应锐化",
    shortLabel: "AdaptiveSharp",
    tag: "SHARP",
    category: "sharpen",
    description: "感知亮度自适应锐化，在平坦与强边缘之间平滑衰减以减少振铃。",
    scalable: false,
    isDouble: false,
    peakTemps: 0,
    specs: [{ key: "curveHeight", label: "锐化强度", def: 0.8, min: 0, max: 2, step: 0.05 }],
  },
  {
    kind: 35,
    id: "Sharpen\\FineSharp",
    label: "FineSharp · 微对比锐化",
    shortLabel: "FineSharp",
    tag: "SHARP",
    category: "sharpen",
    description: "专为精细线条与小纹理设计的非线性微对比度锐化器，带伪影抑制。",
    scalable: false,
    isDouble: false,
    peakTemps: 0,
    specs: [
      { key: "sstr", label: "锐化强度", def: 2.0, min: 0, max: 8, step: 0.1 },
      { key: "cstr", label: "均衡系数", def: 0.9, min: 0, max: 2, step: 0.05 },
      { key: "xstr", label: "细节增强", def: 0.19, min: 0, max: 1, step: 0.01 },
      { key: "xrep", label: "伪影抑制", def: 0.25, min: 0, max: 1, step: 0.01 },
    ],
  },
  {
    kind: 36,
    id: "Sharpen\\LumaSharpen",
    label: "LumaSharpen · 亮度锐化",
    shortLabel: "LumaSharpen",
    tag: "SHARP",
    category: "sharpen",
    description: "仅作用于亮度通道的经典轻量锐化，不会引发色彩边缘紫边。",
    scalable: false,
    isDouble: false,
    peakTemps: 0,
    specs: [
      { key: "sharpStrength", label: "锐化强度", def: 0.65, min: 0, max: 3, step: 0.05 },
      { key: "sharpClamp", label: "锐化钳位", def: 0.035, min: 0, max: 1, step: 0.005 },
      { key: "offsetBias", label: "采样半径", def: 1.0, min: 0, max: 6, step: 0.1 },
    ],
  },
  // 37..=40 Restoration & Anti-Aliasing
  {
    kind: 37,
    id: "Deband",
    label: "Deband · 去色带去断层",
    shortLabel: "Deband 去色带",
    tag: "CLEAN",
    category: "restore_aa",
    description: "mpv 同款随机半径去色带，消除视觉小说天空、黄昏与暗部渐变中的 8-bit 色阶断层（建议放在超分前）。",
    scalable: false,
    isDouble: false,
    peakTemps: 0,
    specs: [
      { key: "threshold", label: "色带阈值", def: 64, min: 0, max: 512, step: 4 },
      { key: "range", label: "采样半径", def: 8, min: 0, max: 16, step: 0.5 },
      { key: "iterations", label: "迭代次数", def: 4, min: 1, max: 10, step: 1 },
      { key: "grain", label: "颗粒抖动", def: 48, min: 0, max: 256, step: 4 },
    ],
  },
  {
    kind: 38,
    id: "FXAA\\FXAA_High",
    label: "FXAA · 高质量抗锯齿",
    shortLabel: "FXAA High",
    tag: "AA",
    category: "restore_aa",
    description: "高质量快速近似抗锯齿，抚平老式游戏斜线、立绘边缘与 3D 模型锯齿。",
    scalable: false,
    isDouble: false,
    peakTemps: 0,
    specs: [],
  },
  {
    kind: 39,
    id: "Anime4K\\Anime4K_Thin_HQ",
    label: "Anime4K · 线条细化 HQ",
    shortLabel: "A4K 线条细化",
    tag: "LINE",
    category: "restore_aa",
    description: "沿亮度梯度自动收细过粗或发胀的深色描边，常用于 480p/720p 怀旧视觉小说。",
    scalable: false,
    isDouble: false,
    peakTemps: 2,
    specs: [{ key: "strength", label: "细化强度", def: 0.6, min: 0.1, max: 10, step: 0.1 }],
  },
  {
    kind: 40,
    id: "Anime4K\\Anime4K_Denoise_Bilateral_Mode",
    label: "Anime4K · 双边众数降噪",
    shortLabel: "双边降噪",
    tag: "CLEAN",
    category: "restore_aa",
    description: "保边双边滤波降噪，清理老游戏背景颗粒而不糊掉清晰黑线。",
    scalable: false,
    isDouble: false,
    peakTemps: 0,
    specs: [{ key: "intensitySigma", label: "降噪平滑度", def: 0.1, min: 0.01, max: 5, step: 0.02 }],
  },
  // 41..=45 Pixel Art & Retro CRT
  {
    kind: 41,
    id: "Pixel Art\\Pixellate",
    label: "Pixellate · 亚像素锐利缩放",
    shortLabel: "Pixellate",
    tag: "PIXEL",
    category: "pixel_retro",
    description: "非整数倍缩放像素画时通过亚像素面积混合消除像素大小不均。",
    scalable: true,
    isDouble: false,
    peakTemps: 0,
    specs: [],
  },
  {
    kind: 42,
    id: "Pixel Art\\SharpBilinear",
    label: "SharpBilinear · 锐利双线性",
    shortLabel: "SharpBilinear",
    tag: "PIXEL",
    category: "pixel_retro",
    description: "在保持像素锐利方块感的同时平滑非整数比例边缘，极低开销。",
    scalable: true,
    isDouble: false,
    peakTemps: 0,
    specs: [],
  },
  {
    kind: 43,
    id: "Pixel Art\\MMPX",
    label: "MMPX · 现代像素艺术 ×2",
    shortLabel: "MMPX ×2",
    tag: "PX ×2",
    category: "pixel_retro",
    description: "Morgan McGuire 现代风格感知像素艺术 2× 放大算法，忠实还原斜线与点阵质感。",
    scalable: false,
    isDouble: true,
    peakTemps: 0,
    specs: [],
  },
  {
    kind: 44,
    id: "xBRZ\\xBRZ_2x",
    label: "xBRZ · 矢量像素平滑 ×2",
    shortLabel: "xBRZ ×2",
    tag: "PX ×2",
    category: "pixel_retro",
    description: "经典感知色差矢量风格 2× 放大，适合 90 年代像素风 AVG/RPG 怀旧游戏。",
    scalable: false,
    isDouble: true,
    peakTemps: 0,
    specs: [],
  },
  {
    kind: 45,
    id: "CRT\\CRT_Geom",
    label: "CRT-Geom · 曲面扫描线",
    shortLabel: "CRT-Geom",
    tag: "CRT",
    category: "pixel_retro",
    description: "模拟经典显像管显示器曲率、扫描线与荧光粉荫罩纹理。",
    scalable: true,
    isDouble: false,
    peakTemps: 0,
    specs: [
      { key: "curvature", label: "曲面强度", def: 1.0, min: 0, max: 1, step: 0.05 },
      { key: "scanlineWeight", label: "扫描线强度", def: 0.3, min: 0.1, max: 0.5, step: 0.02 },
      { key: "dotMask", label: "荫罩强度", def: 0.3, min: 0, max: 0.3, step: 0.01 },
      { key: "CRTGamma", label: "CRT 伽马", def: 2.4, min: 0.1, max: 5, step: 0.05 },
      { key: "monitorGamma", label: "屏幕伽马", def: 2.2, min: 0.1, max: 5, step: 0.05 },
    ],
  },
];

export function createStep(kind: number): Step {
  const meta = EFFECT_META[kind] ?? EFFECT_META[0];
  const params: Record<string, number> = {};
  for (const s of meta.specs) {
    params[s.key] = s.def;
  }
  return {
    kind,
    scalingType: meta.scalable ? (kind === 6 ? 4 : 1) : 0,
    x: 1,
    y: 1,
    enabled: true,
    params,
  };
}

export function getParamVal(step: Step, spec: ParamSpec): number {
  const v = step.params[spec.key];
  return typeof v === "number" && Number.isFinite(v) ? v : spec.def;
}

export function computeStepOutput(step: Step, input: Size2D, target: Size2D): Size2D {
  if (!step.enabled || input.width <= 0 || input.height <= 0) {
    return input;
  }
  const meta = EFFECT_META[step.kind];
  if (!meta) return input;
  if (meta.isDouble) {
    return { width: input.width * 2, height: input.height * 2 };
  }
  if (!meta.scalable) {
    return input;
  }
  if (step.scalingType === 2) {
    return {
      width: Math.max(1, Math.round(step.x)),
      height: Math.max(1, Math.round(step.y)),
    };
  }
  if (step.scalingType === 3) {
    return target;
  }
  let f = Math.min(target.width / input.width, target.height / input.height);
  if (step.scalingType === 4) {
    const m = Math.max(1, Math.floor(f));
    return { width: input.width * m, height: input.height * m };
  }
  if (step.scalingType === 0) {
    f = 1;
  }
  return {
    width: Math.max(1, Math.round(input.width * step.x * f)),
    height: Math.max(1, Math.round(input.height * step.y * f)),
  };
}

export interface LocalChainEstimate {
  sizes: Size2D[];
  overflow: boolean;
  vramMb: number;
}

export function estimateChainLocal(
  steps: Step[],
  input: Size2D,
  target: Size2D
): LocalChainEstimate {
  let cur = input;
  const sizes: Size2D[] = [input];
  let overflow = false;
  let bytes = input.width * input.height * 4;
  let peakTempBytes = 0;

  for (const s of steps) {
    if (!s.enabled) continue;
    const next = computeStepOutput(s, cur, target);
    if (next.width > 16384 || next.height > 16384 || next.width * next.height > 33_554_432) {
      overflow = true;
      break;
    }
    const meta = EFFECT_META[s.kind];
    if (meta && meta.peakTemps > 0) {
      peakTempBytes = Math.max(peakTempBytes, cur.width * cur.height * 8 * meta.peakTemps);
    }
    bytes += next.width * next.height * 4;
    cur = next;
    sizes.push(cur);
  }

  bytes += peakTempBytes;

  return {
    sizes,
    overflow,
    vramMb: bytes / (1024 * 1024),
  };
}
