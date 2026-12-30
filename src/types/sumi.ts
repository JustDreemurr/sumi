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

export interface EffectMeta {
  kind: number;
  id: string;
  label: string;
  shortLabel: string;
  tag: string;
  category: "cnn" | "sharpen" | "resample" | "color";
  description: string;
  scalable: boolean;
  isDouble: boolean;
  specs: ParamSpec[];
}

export const FPS_OPTIONS = [30, 60, 15, 90, 120, 144, 160] as const;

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
  {
    kind: 0,
    id: "Anime4K\\Anime4K_Upscale_S",
    label: "Anime4K · 放大 S ×2",
    shortLabel: "Anime4K 放大 ×2",
    tag: "CNN ×2",
    category: "cnn",
    description: "4 层卷积神经网络实时 2 倍超分，精准重建动漫线条与对白边缘。",
    scalable: false,
    isDouble: true,
    specs: [],
  },
  {
    kind: 1,
    id: "Anime4K\\Anime4K_Upscale_Denoise_S",
    label: "Anime4K · 降噪放大 S ×2",
    shortLabel: "Anime4K 降噪 ×2",
    tag: "CNN ×2",
    category: "cnn",
    description: "在 2 倍超分的同时抑制压缩块效应与背景噪点，适合老旧 CG 资源。",
    scalable: false,
    isDouble: true,
    specs: [],
  },
  {
    kind: 2,
    id: "Anime4K\\Anime4K_Restore_S",
    label: "Anime4K · 修复 S",
    shortLabel: "Anime4K 修复",
    tag: "CNN",
    category: "cnn",
    description: "保持原分辨率重建退化的细线条并抑制振铃伪影。",
    scalable: false,
    isDouble: false,
    specs: [],
  },
  {
    kind: 3,
    id: "Anime4K\\Anime4K_Restore_Soft_S",
    label: "Anime4K · 柔和修复 S",
    shortLabel: "柔和修复 S",
    tag: "CNN",
    category: "cnn",
    description: "更温和的画质恢复模型，保留原画颗粒质感，不易使黑线变粗。",
    scalable: false,
    isDouble: false,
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
    specs: [],
  },
  {
    kind: 7,
    id: "Bilinear",
    label: "Bilinear · 双线性",
    shortLabel: "Bilinear",
    tag: "SCALE",
    category: "resample",
    description: "轻量快速的平滑线性缩放，可用于下采样回原始基准分辨率。",
    scalable: true,
    isDouble: false,
    specs: [],
  },
  {
    kind: 8,
    id: "Lanczos",
    label: "Lanczos · 6 抽头",
    shortLabel: "Lanczos 6T",
    tag: "SCALE",
    category: "resample",
    description: "6 抽头 sinc 重采样配合抗振铃钳位，适合高精度缩放到屏幕物理分辨率。",
    scalable: true,
    isDouble: false,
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

  for (const s of steps) {
    if (!s.enabled) continue;
    const next = computeStepOutput(s, cur, target);
    if (next.width > 16384 || next.height > 16384 || next.width * next.height > 33_554_432) {
      overflow = true;
      break;
    }
    if (s.kind < 4) {
      bytes += cur.width * cur.height * 8 * 2;
    }
    bytes += next.width * next.height * 4;
    cur = next;
    sizes.push(cur);
  }

  return {
    sizes,
    overflow,
    vramMb: bytes / (1024 * 1024),
  };
}
