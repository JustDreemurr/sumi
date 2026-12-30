use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

pub const EFFECT_IDS: [&str; 10] = [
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
];

pub const EFFECT_LABELS: [&str; 10] = [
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
        let scalable = (KIND_BICUBIC..=KIND_LANCZOS).contains(&kind);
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
        (KIND_BICUBIC..=KIND_LANCZOS).contains(&self.kind)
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
        if self.kind <= KIND_DENOISE {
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
        obj.insert("name".into(), json!(EFFECT_IDS[self.kind]));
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
        KIND_CAS => &[ParamSpec {
            key: "sharpness",
            label: "锐度",
            def: 0.4,
            min: 0.0,
            max: 1.0,
        }],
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
    let mut cas = Step::new(KIND_CAS);
    cas.params.insert("sharpness".into(), 0.2);

    let mut cat = Step::new(KIND_BICUBIC);
    cat.params.insert("paramB".into(), 0.0);
    cat.params.insert("paramC".into(), 0.5);

    vec![
        Profile {
            name: "视觉小说 · 清晰".into(),
            steps: vec![Step::new(KIND_UPSCALE), cas.clone()],
        },
        Profile {
            name: "压缩画面 · 降噪".into(),
            steps: vec![Step::new(KIND_DENOISE), cas],
        },
        Profile {
            name: "柔和修复".into(),
            steps: vec![
                Step::new(KIND_SOFT),
                Step::new(KIND_UPSCALE),
                Step::new(KIND_LANCZOS),
            ],
        },
        Profile {
            name: "双三次 · Catmull-Rom".into(),
            steps: vec![cat],
        },
        Profile {
            name: "像素 · 整数倍".into(),
            steps: vec![Step::new(KIND_NEAREST)],
        },
        Profile {
            name: "双线性".into(),
            steps: vec![Step::new(KIND_BILINEAR)],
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
        // Estimate peak pool usage (2 RGBA16F ping-pong buffers for CNN + RGBA8 outputs)
        if s.kind < 4 {
            total_bytes += (cur.width as u64) * (cur.height as u64) * 8 * 2;
        }
        total_bytes += (next.width as u64) * (next.height as u64) * 4;
        cur = next;
        sizes.push(cur);
    }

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

        let up = Step::new(KIND_UPSCALE);
        assert_eq!(
            up.output(Size2D::new(1280, 720), Size2D::new(1920, 1080)),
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
