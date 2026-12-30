use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

pub const EFFECT_COUNT: usize = 46;

pub const EFFECT_IDS: [&str; EFFECT_COUNT] = [
    // 0..=9 (preserved indices for backward compatibility)
    "Anime4K\\Anime4K_Upscale_S",
    "Anime4K\\Anime4K_Upscale_Denoise_S",
    "Anime4K\\Anime4K_Restore_S",
    "Anime4K\\Anime4K_Restore_Soft_S",
    "CAS\\CAS",
    "Bicubic",
    "Nearest",
    "Bilinear",
    "Lanczos",
    "ImageAdjustment",
    // 10..=17 Emerging VN / Anime Neural Models
    "CuNNy2\\CuNNy-veryfast-NVL",
    "CuNNy2\\CuNNy-fast-NVL",
    "CuNNy2\\CuNNy-4x12-NVL",
    "CuNNy2\\CuNNy-4x16-NVL",
    "ArtCNN\\ArtCNN_C4F16",
    "ArtCNN\\ArtCNN_C4F16_DS",
    "ArtCNN\\ArtCNN_C4F16_DN",
    "k7_modernAnime_FHD_x2",
    // 18..=27 Upgraded Anime4K & Classic Neural Models
    "Anime4K\\Anime4K_Upscale_L",
    "Anime4K\\Anime4K_Upscale_Denoise_L",
    "Anime4K\\Anime4K_Restore_M",
    "Anime4K\\Anime4K_Restore_L",
    "Anime4K\\Anime4K_Restore_Soft_M",
    "Anime4K\\Anime4K_Restore_Soft_L",
    "Anime4K\\Anime4K_Upscale_GAN_x2_S",
    "FSRCNNX\\FSRCNNX",
    "FSRCNNX\\FSRCNNX_LineArt",
    "ACNet",
    // 28..=31 Spatial Super-Resolution
    "FSR\\FSR_EASU",
    "FSR\\FSR_RCAS",
    "SGSR",
    "CAS\\CAS_Scaling",
    // 32..=33 Advanced Resamplers
    "Jinc",
    "SSimDownscaler",
    // 34..=36 Sharpeners
    "Sharpen\\AdaptiveSharpen",
    "Sharpen\\FineSharp",
    "Sharpen\\LumaSharpen",
    // 37..=40 Restoration & Anti-Aliasing
    "Deband",
    "FXAA\\FXAA_High",
    "Anime4K\\Anime4K_Thin_HQ",
    "Anime4K\\Anime4K_Denoise_Bilateral_Mode",
    // 41..=45 Pixel Art & Retro CRT
    "Pixel Art\\Pixellate",
    "Pixel Art\\SharpBilinear",
    "Pixel Art\\MMPX",
    "xBRZ\\xBRZ_2x",
    "CRT\\CRT_Geom",
];

pub const EFFECT_LABELS: [&str; EFFECT_COUNT] = [
    "Anime4K · 放大 S ×2",
    "Anime4K · 降噪放大 S ×2",
    "Anime4K · 修复 S",
    "Anime4K · 柔和修复 S",
    "CAS · 自适应锐化",
    "Bicubic · 双三次",
    "Nearest · 最近邻",
    "Bilinear · 双线性",
    "Lanczos · 6 抽头",
    "ImageAdjustment · 调色",
    "CuNNy2 · VeryFast NVL ×2",
    "CuNNy2 · Fast NVL ×2",
    "CuNNy2 · 4×12 NVL RGB ×2",
    "CuNNy2 · 4×16 NVL RGB ×2",
    "ArtCNN · C4F16 标准 ×2",
    "ArtCNN · C4F16 DS 去过锐 ×2",
    "ArtCNN · C4F16 DN 降噪 ×2",
    "k7 · ModernAnime FHD ×2",
    "Anime4K · 放大 L ×2",
    "Anime4K · 降噪放大 L ×2",
    "Anime4K · 修复 M",
    "Anime4K · 修复 L",
    "Anime4K · 柔和修复 M",
    "Anime4K · 柔和修复 L",
    "Anime4K · GAN 放大 S ×2",
    "FSRCNNX · 8-0-4-1 ×2",
    "FSRCNNX · LineArt 线条 ×2",
    "ACNet · 9 层超分 ×2",
    "AMD FSR · EASU 空间超分",
    "AMD FSR · RCAS 稳健锐化",
    "Snapdragon SGSR · 边缘超分",
    "CAS · 自适应锐化缩放",
    "Jinc · EWA 圆形重采样",
    "SSimDownscaler · 结构保真下采样",
    "AdaptiveSharpen · 自适应锐化",
    "FineSharp · 微对比锐化",
    "LumaSharpen · 亮度锐化",
    "Deband · 去色带去断层",
    "FXAA · 高质量抗锯齿",
    "Anime4K · 线条细化 HQ",
    "Anime4K · 双边众数降噪",
    "Pixellate · 亚像素锐利缩放",
    "SharpBilinear · 锐利双线性",
    "MMPX · 现代像素艺术 ×2",
    "xBRZ · 矢量像素平滑 ×2",
    "CRT-Geom · 曲面扫描线",
];

pub const SCALE_LABELS: [&str; 5] = [
    "相对上一步",
    "适应输出区域",
    "指定像素尺寸",
    "拉伸填满",
    "最大整数倍",
];

pub const KIND_UPSCALE: usize = 0;
pub const KIND_DENOISE: usize = 1;
pub const KIND_RESTORE: usize = 2;
pub const KIND_SOFT: usize = 3;
pub const KIND_CAS: usize = 4;
pub const KIND_BICUBIC: usize = 5;
pub const KIND_NEAREST: usize = 6;
pub const KIND_BILINEAR: usize = 7;
pub const KIND_LANCZOS: usize = 8;
pub const KIND_ADJUST: usize = 9;
pub const KIND_CUNNY_VERYFAST: usize = 10;
pub const KIND_CUNNY_FAST: usize = 11;
pub const KIND_CUNNY_4X12: usize = 12;
pub const KIND_CUNNY_4X16: usize = 13;
pub const KIND_ARTCNN: usize = 14;
pub const KIND_ARTCNN_DS: usize = 15;
pub const KIND_ARTCNN_DN: usize = 16;
pub const KIND_K7_MODERN_ANIME: usize = 17;
pub const KIND_A4K_UPSCALE_L: usize = 18;
pub const KIND_A4K_DENOISE_L: usize = 19;
pub const KIND_A4K_RESTORE_M: usize = 20;
pub const KIND_A4K_RESTORE_L: usize = 21;
pub const KIND_A4K_SOFT_M: usize = 22;
pub const KIND_A4K_SOFT_L: usize = 23;
pub const KIND_A4K_GAN_S: usize = 24;
pub const KIND_FSRCNNX: usize = 25;
pub const KIND_FSRCNNX_LINEART: usize = 26;
pub const KIND_ACNET: usize = 27;
pub const KIND_FSR_EASU: usize = 28;
pub const KIND_FSR_RCAS: usize = 29;
pub const KIND_SGSR: usize = 30;
pub const KIND_CAS_SCALING: usize = 31;
pub const KIND_JINC: usize = 32;
pub const KIND_SSIM_DOWNSCALER: usize = 33;
pub const KIND_ADAPTIVE_SHARPEN: usize = 34;
pub const KIND_FINE_SHARP: usize = 35;
pub const KIND_LUMA_SHARPEN: usize = 36;
pub const KIND_DEBAND: usize = 37;
pub const KIND_FXAA_HIGH: usize = 38;
pub const KIND_A4K_THIN_HQ: usize = 39;
pub const KIND_A4K_BILATERAL: usize = 40;
pub const KIND_PIXELLATE: usize = 41;
pub const KIND_SHARP_BILINEAR: usize = 42;
pub const KIND_MMPX: usize = 43;
pub const KIND_XBRZ_2X: usize = 44;
pub const KIND_CRT_GEOM: usize = 45;

pub const fn is_double_kind(kind: usize) -> bool {
    matches!(
        kind,
        KIND_UPSCALE
            | KIND_DENOISE
            | KIND_CUNNY_VERYFAST
            | KIND_CUNNY_FAST
            | KIND_CUNNY_4X12
            | KIND_CUNNY_4X16
            | KIND_ARTCNN
            | KIND_ARTCNN_DS
            | KIND_ARTCNN_DN
            | KIND_K7_MODERN_ANIME
            | KIND_A4K_UPSCALE_L
            | KIND_A4K_DENOISE_L
            | KIND_A4K_GAN_S
            | KIND_FSRCNNX
            | KIND_FSRCNNX_LINEART
            | KIND_ACNET
            | KIND_MMPX
            | KIND_XBRZ_2X
    )
}

pub const fn is_scalable_kind(kind: usize) -> bool {
    matches!(
        kind,
        KIND_BICUBIC
            | KIND_NEAREST
            | KIND_BILINEAR
            | KIND_LANCZOS
            | KIND_FSR_EASU
            | KIND_SGSR
            | KIND_CAS_SCALING
            | KIND_JINC
            | KIND_SSIM_DOWNSCALER
            | KIND_PIXELLATE
            | KIND_SHARP_BILINEAR
            | KIND_CRT_GEOM
    )
}

/// Number of `RGBA16F` intermediate temp buffers allocated at peak for this effect.
pub const fn effect_peak_temps(kind: usize) -> usize {
    match kind {
        KIND_UPSCALE | KIND_DENOISE | KIND_RESTORE | KIND_SOFT => 2,
        KIND_CUNNY_VERYFAST => 4,
        KIND_CUNNY_FAST | KIND_CUNNY_4X12 => 6,
        KIND_CUNNY_4X16 | KIND_K7_MODERN_ANIME | KIND_A4K_GAN_S => 8,
        KIND_ARTCNN | KIND_ARTCNN_DS | KIND_ARTCNN_DN => 12,
        KIND_A4K_UPSCALE_L | KIND_A4K_DENOISE_L => 5,
        KIND_A4K_RESTORE_M | KIND_A4K_SOFT_M | KIND_FSRCNNX | KIND_FSRCNNX_LINEART => 6,
        KIND_A4K_RESTORE_L | KIND_A4K_SOFT_L | KIND_ACNET => 4,
        KIND_SSIM_DOWNSCALER | KIND_A4K_THIN_HQ => 2,
        _ => 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size2D {
    pub width: u32,
    pub height: u32,
}

impl Size2D {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub def: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub kind: usize,
    #[serde(rename = "scalingType")]
    pub scaling_type: usize,
    pub x: f64,
    pub y: f64,
    pub enabled: bool,
    pub params: BTreeMap<String, f64>,
}

impl Step {
    pub fn new(kind: usize) -> Self {
        let scalable = is_scalable_kind(kind);
        let scaling_type = if scalable {
            if kind == KIND_NEAREST {
                4
            } else {
                1
            }
        } else {
            0
        };
        Self {
            kind,
            scaling_type,
            x: 1.0,
            y: 1.0,
            enabled: true,
            params: BTreeMap::new(),
        }
    }

    pub fn scalable(&self) -> bool {
        is_scalable_kind(self.kind)
    }

    pub fn is_double(&self) -> bool {
        is_double_kind(self.kind)
    }

    pub fn specs(&self) -> &'static [ParamSpec] {
        specs_for_kind(self.kind)
    }

    pub fn val(&self, spec: &ParamSpec) -> f64 {
        self.params.get(spec.key).copied().unwrap_or(spec.def)
    }

    pub fn output(&self, input: Size2D, target: Size2D) -> Size2D {
        if !self.enabled || input.is_empty() {
            return input;
        }
        if self.is_double() {
            return Size2D::new(input.width.saturating_mul(2), input.height.saturating_mul(2));
        }
        if !self.scalable() {
            return input;
        }
        if self.scaling_type == 2 {
            return Size2D::new(self.x.round().max(1.0) as u32, self.y.round().max(1.0) as u32);
        }
        if self.scaling_type == 3 {
            return target;
        }
        let mut f = (target.width as f64 / input.width as f64)
            .min(target.height as f64 / input.height as f64);
        if self.scaling_type == 4 {
            let m = (f.floor() as i64).max(1) as u32;
            return Size2D::new(input.width.saturating_mul(m), input.height.saturating_mul(m));
        }
        if self.scaling_type == 0 {
            f = 1.0;
        }
        let w = (input.width as f64 * self.x * f).round().max(1.0) as u32;
        let h = (input.height as f64 * self.y * f).round().max(1.0) as u32;
        Size2D::new(w, h)
    }

    pub fn to_magpie_json(&self) -> Value {
        let mut obj = Map::new();
        let id = EFFECT_IDS.get(self.kind).copied().unwrap_or(EFFECT_IDS[0]);
        obj.insert("name".into(), json!(id));
        if !self.enabled {
            obj.insert("enabled".into(), json!(false));
        }
        if self.scalable() {
            obj.insert("scalingType".into(), json!(self.scaling_type));
            obj.insert("scale".into(), json!({ "x": self.x, "y": self.y }));
        }
        let specs = self.specs();
        if !specs.is_empty() {
            let mut p = Map::new();
            for spec in specs {
                p.insert(spec.key.into(), json!(self.val(spec)));
            }
            obj.insert("parameters".into(), Value::Object(p));
        }
        Value::Object(obj)
    }
}

pub fn specs_for_kind(kind: usize) -> &'static [ParamSpec] {
    match kind {
        KIND_CAS | KIND_CAS_SCALING => &[ParamSpec {
            key: "sharpness",
            label: "锐度",
            def: 0.4,
            min: 0.0,
            max: 1.0,
        }],
        KIND_FSR_RCAS => &[ParamSpec {
            key: "sharpness",
            label: "锐度",
            def: 0.87,
            min: 0.0,
            max: 1.0,
        }],
        KIND_SGSR => &[
            ParamSpec {
                key: "EdgeSharpness",
                label: "边缘锐度",
                def: 2.0,
                min: 0.0,
                max: 10.0,
            },
            ParamSpec {
                key: "EdgeThreshold",
                label: "边缘阈值",
                def: 8.0,
                min: 0.0,
                max: 16.0,
            },
        ],
        KIND_BICUBIC => &[
            ParamSpec {
                key: "paramB",
                label: "B",
                def: 0.33,
                min: 0.0,
                max: 1.0,
            },
            ParamSpec {
                key: "paramC",
                label: "C",
                def: 0.33,
                min: 0.0,
                max: 1.0,
            },
        ],
        KIND_LANCZOS => &[ParamSpec {
            key: "ARStrength",
            label: "抗振铃",
            def: 0.5,
            min: 0.0,
            max: 1.0,
        }],
        KIND_JINC => &[
            ParamSpec {
                key: "windowSinc",
                label: "窗函数",
                def: 0.5,
                min: 0.0,
                max: 1.0,
            },
            ParamSpec {
                key: "sinc",
                label: "Sinc 参数",
                def: 0.825,
                min: 0.0,
                max: 1.0,
            },
            ParamSpec {
                key: "ARStrength",
                label: "抗振铃",
                def: 0.5,
                min: 0.0,
                max: 1.0,
            },
        ],
        KIND_SSIM_DOWNSCALER => &[ParamSpec {
            key: "oversharp",
            label: "过锐化补偿",
            def: 1.0,
            min: 1.0,
            max: 3.0,
        }],
        KIND_ADAPTIVE_SHARPEN => &[ParamSpec {
            key: "curveHeight",
            label: "锐化强度",
            def: 0.8,
            min: 0.0,
            max: 2.0,
        }],
        KIND_FINE_SHARP => &[
            ParamSpec {
                key: "sstr",
                label: "锐化强度",
                def: 2.0,
                min: 0.0,
                max: 8.0,
            },
            ParamSpec {
                key: "cstr",
                label: "均衡系数",
                def: 0.9,
                min: 0.0,
                max: 2.0,
            },
            ParamSpec {
                key: "xstr",
                label: "细节增强",
                def: 0.19,
                min: 0.0,
                max: 1.0,
            },
            ParamSpec {
                key: "xrep",
                label: "伪影抑制",
                def: 0.25,
                min: 0.0,
                max: 1.0,
            },
        ],
        KIND_LUMA_SHARPEN => &[
            ParamSpec {
                key: "sharpStrength",
                label: "锐化强度",
                def: 0.65,
                min: 0.0,
                max: 3.0,
            },
            ParamSpec {
                key: "sharpClamp",
                label: "锐化钳位",
                def: 0.035,
                min: 0.0,
                max: 1.0,
            },
            ParamSpec {
                key: "offsetBias",
                label: "采样半径",
                def: 1.0,
                min: 0.0,
                max: 6.0,
            },
        ],
        KIND_DEBAND => &[
            ParamSpec {
                key: "threshold",
                label: "色带阈值",
                def: 64.0,
                min: 0.0,
                max: 512.0,
            },
            ParamSpec {
                key: "range",
                label: "采样半径",
                def: 8.0,
                min: 0.0,
                max: 16.0,
            },
            ParamSpec {
                key: "iterations",
                label: "迭代次数",
                def: 4.0,
                min: 1.0,
                max: 10.0,
            },
            ParamSpec {
                key: "grain",
                label: "颗粒抖动",
                def: 48.0,
                min: 0.0,
                max: 256.0,
            },
        ],
        KIND_A4K_THIN_HQ => &[ParamSpec {
            key: "strength",
            label: "细化强度",
            def: 0.6,
            min: 0.1,
            max: 10.0,
        }],
        KIND_A4K_BILATERAL => &[ParamSpec {
            key: "intensitySigma",
            label: "降噪平滑度",
            def: 0.1,
            min: 0.01,
            max: 5.0,
        }],
        KIND_CRT_GEOM => &[
            ParamSpec {
                key: "curvature",
                label: "曲面开关",
                def: 1.0,
                min: 0.0,
                max: 1.0,
            },
            ParamSpec {
                key: "scanlineWeight",
                label: "扫描线强度",
                def: 0.3,
                min: 0.1,
                max: 0.5,
            },
            ParamSpec {
                key: "dotMask",
                label: "荫罩强度",
                def: 0.3,
                min: 0.0,
                max: 0.3,
            },
            ParamSpec {
                key: "CRTGamma",
                label: "CRT 伽马",
                def: 2.4,
                min: 0.1,
                max: 5.0,
            },
            ParamSpec {
                key: "monitorGamma",
                label: "屏幕伽马",
                def: 2.2,
                min: 0.1,
                max: 5.0,
            },
        ],
        KIND_ADJUST => &[
            ParamSpec {
                key: "saturation",
                label: "饱和度",
                def: 1.0,
                min: 0.0,
                max: 5.0,
            },
            ParamSpec {
                key: "luminance",
                label: "明度",
                def: 1.0,
                min: 0.0,
                max: 2.0,
            },
            ParamSpec {
                key: "contrast",
                label: "对比度",
                def: 1.0,
                min: 0.0,
                max: 10.0,
            },
            ParamSpec {
                key: "brightBoost",
                label: "亮度增益",
                def: 0.0,
                min: -1.0,
                max: 1.0,
            },
            ParamSpec {
                key: "blackLevel",
                label: "黑位",
                def: 0.0,
                min: -1.0,
                max: 1.0,
            },
            ParamSpec {
                key: "targetGamma",
                label: "目标伽马",
                def: 2.2,
                min: 0.01,
                max: 5.0,
            },
            ParamSpec {
                key: "monitorGamma",
                label: "屏幕伽马",
                def: 2.2,
                min: 0.01,
                max: 5.0,
            },
            ParamSpec {
                key: "r",
                label: "红",
                def: 1.0,
                min: 0.0,
                max: 2.0,
            },
            ParamSpec {
                key: "g",
                label: "绿",
                def: 1.0,
                min: 0.0,
                max: 2.0,
            },
            ParamSpec {
                key: "b",
                label: "蓝",
                def: 1.0,
                min: 0.0,
                max: 2.0,
            },
        ],
        _ => &[],
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub steps: Vec<Step>,
}

impl Profile {
    pub fn to_magpie_json(&self) -> Value {
        let effects: Vec<Value> = self.steps.iter().map(Step::to_magpie_json).collect();
        json!({
            "name": self.name,
            "effects": effects,
        })
    }
}

pub fn default_profiles() -> Vec<Profile> {
    let mut cas_soft = Step::new(KIND_CAS);
    cas_soft.params.insert("sharpness".into(), 0.2);

    let mut cas_light = Step::new(KIND_CAS);
    cas_light.params.insert("sharpness".into(), 0.15);

    let mut rcas_mild = Step::new(KIND_FSR_RCAS);
    rcas_mild.params.insert("sharpness".into(), 0.55);

    let mut rcas_std = Step::new(KIND_FSR_RCAS);
    rcas_std.params.insert("sharpness".into(), 0.87);

    let mut cat = Step::new(KIND_BICUBIC);
    cat.params.insert("paramB".into(), 0.0);
    cat.params.insert("paramC".into(), 0.5);

    vec![
        Profile {
            name: "视觉小说 · ArtCNN 4K".into(),
            steps: vec![Step::new(KIND_ARTCNN), rcas_mild],
        },
        Profile {
            name: "视觉小说 · CuNNy2 RGB".into(),
            steps: vec![Step::new(KIND_CUNNY_4X12), cas_light.clone()],
        },
        Profile {
            name: "现代 1080p → 4K · k7 ESRNet".into(),
            steps: vec![Step::new(KIND_K7_MODERN_ANIME)],
        },
        Profile {
            name: "去色带 + 抑过锐 · ArtCNN DS".into(),
            steps: vec![
                Step::new(KIND_DEBAND),
                Step::new(KIND_ARTCNN_DS),
                Step::new(KIND_SSIM_DOWNSCALER),
            ],
        },
        Profile {
            name: "压缩 CG 降噪 · ArtCNN DN".into(),
            steps: vec![Step::new(KIND_ARTCNN_DN), cas_light],
        },
        Profile {
            name: "视觉小说 · Anime4K 清晰".into(),
            steps: vec![Step::new(KIND_UPSCALE), cas_soft],
        },
        Profile {
            name: "线条重建 · FSRCNNX LineArt".into(),
            steps: vec![Step::new(KIND_FSRCNNX_LINEART), Step::new(KIND_LANCZOS)],
        },
        Profile {
            name: "AMD FSR 1.0 (EASU + RCAS)".into(),
            steps: vec![Step::new(KIND_FSR_EASU), rcas_std],
        },
        Profile {
            name: "轻量高速 · CuNNy2 Fast".into(),
            steps: vec![Step::new(KIND_CUNNY_FAST)],
        },
        Profile {
            name: "复古像素 · xBRZ ×2".into(),
            steps: vec![Step::new(KIND_XBRZ_2X), Step::new(KIND_SHARP_BILINEAR)],
        },
        Profile {
            name: "双三次 · Catmull-Rom".into(),
            steps: vec![cat],
        },
        Profile {
            name: "像素 · 整数倍".into(),
            steps: vec![Step::new(KIND_NEAREST)],
        },
    ]
}

pub fn serialize_magpie(profiles: &[Profile]) -> String {
    let modes: Vec<Value> = profiles.iter().map(Profile::to_magpie_json).collect();
    serde_json::to_string_pretty(&json!({ "scalingModes": modes })).unwrap_or_default()
}

pub fn parse_magpie_profiles(input: &str) -> (Vec<Profile>, Vec<String>) {
    let mut errors = Vec::new();
    let doc: Value = match serde_json::from_str(input) {
        Ok(v) => v,
        Err(_) => {
            errors.push("JSON 格式无效".into());
            return (Vec::new(), errors);
        }
    };

    let Some(obj) = doc.as_object() else {
        errors.push("未找到 scalingModes 或 effects".into());
        return (Vec::new(), errors);
    };

    let items: Vec<&Value> = if obj.contains_key("effects") {
        vec![&doc]
    } else if let Some(arr) = obj.get("scalingModes").and_then(|v| v.as_array()) {
        arr.iter().collect()
    } else {
        Vec::new()
    };

    if items.is_empty() {
        errors.push("未找到 scalingModes 或 effects".into());
        return (Vec::new(), errors);
    }

    let mut parsed = Vec::new();
    for item in items {
        let Some(o) = item.as_object() else {
            errors.push("无效方案项".into());
            continue;
        };
        let name = o
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let mut bad: Option<String> = None;

        let effects_val = o.get("effects");
        if name.is_empty() || (effects_val.is_some() && !effects_val.unwrap().is_array()) {
            bad = Some("缺少名称或列表格式不正确".into());
        }

        let mut steps = Vec::new();
        if bad.is_none() {
            if let Some(arr) = effects_val.and_then(|v| v.as_array()) {
                for e in arr {
                    let Some(v) = e.as_object() else {
                        bad = Some("效果格式无效".into());
                        break;
                    };
                    let mut id = v
                        .get("name")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .replace('/', "\\");
                    if id == "CAS" {
                        id = "CAS\\CAS".into();
                    }
                    let Some(k) = EFFECT_IDS.iter().position(|&eid| eid == id) else {
                        bad = Some(format!("不支持 {id}"));
                        break;
                    };
                    let mut s = Step::new(k);
                    s.enabled = v.get("enabled").and_then(|b| b.as_bool()).unwrap_or(true);
                    if s.scalable() {
                        let st = v.get("scalingType").and_then(|n| n.as_i64()).unwrap_or(0);
                        let scale = v.get("scale").and_then(|sc| sc.as_object());
                        s.x = scale
                            .and_then(|sc| sc.get("x"))
                            .and_then(|n| n.as_f64())
                            .unwrap_or(1.0);
                        s.y = scale
                            .and_then(|sc| sc.get("y"))
                            .and_then(|n| n.as_f64())
                            .unwrap_or(1.0);
                        let low = if st == 2 { 1.0 } else { 0.01 };
                        let high = if st == 2 { 16384.0 } else { 32.0 };
                        if !(0..=4).contains(&st)
                            || s.x < low
                            || s.y < low
                            || s.x > high
                            || s.y > high
                            || !s.x.is_finite()
                            || !s.y.is_finite()
                        {
                            bad = Some("尺寸超出范围".into());
                            break;
                        }
                        s.scaling_type = st as usize;
                    }
                    let mut params_map = v
                        .get("parameters")
                        .and_then(|p| p.as_object())
                        .cloned()
                        .unwrap_or_default();
                    for spec in s.specs() {
                        let value = params_map
                            .remove(spec.key)
                            .and_then(|val| val.as_f64())
                            .unwrap_or(spec.def);
                        if !value.is_finite() || value < spec.min || value > spec.max {
                            bad = Some(format!("参数超出范围 {}", spec.key));
                        }
                        s.params.insert(spec.key.into(), value);
                    }
                    if !params_map.is_empty() && bad.is_none() {
                        let unknown: Vec<String> = params_map.keys().cloned().collect();
                        bad = Some(format!("未知参数 {}", unknown.join(", ")));
                    }
                    if bad.is_some() {
                        break;
                    }
                    steps.push(s);
                }
            }
        }

        if let Some(err) = bad {
            errors.push(format!("{name} · {err}"));
        } else {
            parsed.push(Profile { name, steps });
        }
    }

    (parsed, errors)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainEstimate {
    pub sizes: Vec<Size2D>,
    pub overflow: bool,
    pub estimated_vram_mb: f64,
}

pub fn estimate_chain(steps: &[Step], input: Size2D, target: Size2D) -> ChainEstimate {
    let mut cur = input;
    let mut sizes = vec![input];
    let mut overflow = false;
    let mut total_bytes: u64 = (input.width as u64) * (input.height as u64) * 4;
    let mut peak_temp_bytes: u64 = 0;

    for s in steps {
        if !s.enabled {
            continue;
        }
        let next = s.output(cur, target);
        if next.width > 16384
            || next.height > 16384
            || (next.width as u64) * (next.height as u64) > 33_554_432
        {
            overflow = true;
            break;
        }
        let temps = effect_peak_temps(s.kind) as u64;
        if temps > 0 {
            let step_temp_bytes = (cur.width as u64) * (cur.height as u64) * 8 * temps;
            peak_temp_bytes = peak_temp_bytes.max(step_temp_bytes);
        }
        total_bytes += (next.width as u64) * (next.height as u64) * 4;
        cur = next;
        sizes.push(cur);
    }

    total_bytes += peak_temp_bytes;

    ChainEstimate {
        sizes,
        overflow,
        estimated_vram_mb: (total_bytes as f64) / (1024.0 * 1024.0),
    }
}

/// Split a command string following Qt's QProcess::splitCommand double-quote rules.
pub fn split_command(cmd: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut has_token = false;
    let mut chars = cmd.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                current.push('"');
                chars.next();
            } else {
                in_quotes = !in_quotes;
                has_token = true;
            }
        } else if c.is_whitespace() && !in_quotes {
            if has_token {
                args.push(std::mem::take(&mut current));
                has_token = false;
            }
        } else {
            current.push(c);
            has_token = true;
        }
    }
    if has_token {
        args.push(current);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_defaults_and_reject_unknown() {
        let defs = default_profiles();
        let json = serialize_magpie(&defs);
        let (parsed, errors) = parse_magpie_profiles(&json);
        assert!(errors.is_empty(), "errors: {:?}", errors);
        assert_eq!(serialize_magpie(&parsed), json);

        let (bad, errs) =
            parse_magpie_profiles(r#"{"name":"missing","effects":[{"name":"unknown"}]}"#);
        assert!(bad.is_empty());
        assert!(!errs.is_empty());
    }

    #[test]
    fn step_output_dimensions() {
        let mut s = Step::new(KIND_BICUBIC);
        s.scaling_type = 2;
        s.x = 1920.0;
        s.y = 1080.0;
        assert_eq!(
            s.output(Size2D::new(640, 480), Size2D::new(1280, 720)),
            Size2D::new(1920, 1080)
        );

        let nearest = Step::new(KIND_NEAREST);
        assert_eq!(
            nearest.output(Size2D::new(640, 480), Size2D::new(1920, 1080)),
            Size2D::new(1280, 960)
        );

        let up = Step::new(KIND_ARTCNN);
        assert_eq!(
            up.output(Size2D::new(1280, 720), Size2D::new(1920, 1080)),
            Size2D::new(2560, 1440)
        );

        let easu = Step::new(KIND_FSR_EASU);
        assert_eq!(
            easu.output(Size2D::new(1280, 720), Size2D::new(2560, 1440)),
            Size2D::new(2560, 1440)
        );
    }

    #[test]
    fn split_command_quotes() {
        assert_eq!(
            split_command(r#"wine "/path/with spaces/Game.exe" --flag "a""b""#),
            vec!["wine", "/path/with spaces/Game.exe", "--flag", r#"a"b"#]
        );
    }
}
