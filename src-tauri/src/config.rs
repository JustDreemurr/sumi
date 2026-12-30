use crate::chain::{default_profiles, parse_magpie_profiles, Profile, Step, KIND_BILINEAR, KIND_UPSCALE};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub profiles: Vec<Profile>,
    pub selected: usize,
    pub amount: i32,
    pub fps_index: usize,
    pub min_fps: u32,
    pub screenshots_dir: String,
    pub screenshot_template: String,
    pub full: bool,
    pub virtual_size: String,
    pub virtual_gpu: bool,
    pub wine_prefix: String,
    pub proton_path: String,
    pub steam_id: String,
    pub auto_skip_launcher: bool,
    pub launcher_size_ratio: u32,
    pub show_fps_overlay: bool,
    pub fps_overlay_position: String,
    pub display_migration: bool,
    pub presets_v2_migrated: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            profiles: default_profiles(),
            selected: 0,
            amount: 100,
            fps_index: 7, // Automatic display refresh ceiling
            min_fps: 10,
            screenshots_dir: String::new(),
            screenshot_template: "%PN:20%".into(),
            full: true,
            virtual_size: "1920x1080".into(),
            virtual_gpu: which_exists("gamescope"),
            wine_prefix: String::new(),
            proton_path: String::new(),
            steam_id: "412830".into(),
            auto_skip_launcher: true,
            launcher_size_ratio: 80,
            show_fps_overlay: true,
            fps_overlay_position: "top-right".into(),
            display_migration: true,
            presets_v2_migrated: true,
        }
    }
}

impl AppConfig {
    pub(crate) fn normalize_frame_rates(&mut self) {
        if self.fps_index >= crate::FPS_OPTIONS.len() {
            self.fps_index = 7;
        }
        if !matches!(self.min_fps, 0 | 1 | 5 | 10 | 15) {
            self.min_fps = 10;
        }
    }
}

pub fn which_exists(bin: &str) -> bool {
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join(bin);
            if candidate.is_file() {
                return true;
            }
        }
    }
    false
}

pub fn config_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("Sumi").join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    let mut cfg: AppConfig = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| {
            // Try importing profiles from legacy Qt ~/.config/Sumi/Sumi.conf if present
            let mut c = AppConfig::default();
            if let Some(legacy_profiles) = try_read_legacy_qt_profiles() {
                if !legacy_profiles.is_empty() {
                    c.profiles = legacy_profiles;
                }
            }
            c
        });

    if cfg.profiles.is_empty() {
        cfg.profiles = default_profiles();
    }
    if cfg.selected >= cfg.profiles.len() {
        cfg.selected = 0;
    }
    cfg.amount = cfg.amount.clamp(0, 100);
    cfg.launcher_size_ratio = cfg.launcher_size_ratio.clamp(30, 100);
    cfg.normalize_frame_rates();

    // Legacy 4K Steins;Gate profile auto-migration parity
    if !cfg.display_migration {
        let mut legacy = Step::new(KIND_BILINEAR);
        legacy.scaling_type = 2;
        legacy.x = 1920.0;
        legacy.y = 1080.0;
        let old = Profile {
            name: "Steins;Gate · 4K 输入 · 还原尺寸后放大".into(),
            steps: vec![legacy, Step::new(KIND_UPSCALE)],
        };
        if cfg.profiles.get(cfg.selected).map(Profile::to_magpie_json)
            == Some(old.to_magpie_json())
        {
            let normal = default_profiles().remove(0);
            if let Some(idx) = cfg
                .profiles
                .iter()
                .position(|p| p.to_magpie_json() == normal.to_magpie_json())
            {
                cfg.selected = idx;
            } else {
                cfg.profiles.push(normal);
                cfg.selected = cfg.profiles.len() - 1;
            }
        }
        cfg.display_migration = true;
    }

    // Non-destructively append new v2 Magpie + emerging VN neural presets for existing users
    if !cfg.presets_v2_migrated {
        let mut appended = false;
        for preset in default_profiles() {
            let exists = cfg.profiles.iter().any(|p| {
                p.name == preset.name || p.to_magpie_json() == preset.to_magpie_json()
            });
            if !exists {
                cfg.profiles.push(preset);
                appended = true;
            }
        }
        cfg.presets_v2_migrated = true;
        if appended {
            let _ = save_config(&cfg);
        }
    }

    cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let data = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, data).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

fn try_read_legacy_qt_profiles() -> Option<Vec<Profile>> {
    let qt_path = dirs::config_dir()?.join("Sumi").join("Sumi.conf");
    let content = fs::read_to_string(qt_path).ok()?;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("profiles=") {
            // Qt QSettings may store @ByteArray(...) or raw escaped JSON
            let cleaned = rest
                .trim()
                .trim_start_matches("@ByteArray(")
                .trim_end_matches(')')
                .replace("\\n", "\n")
                .replace("\\\"", "\"")
                .replace("\\\\", "\\");
            let (ps, _) = parse_magpie_profiles(&cleaned);
            if !ps.is_empty() {
                return Some(ps);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_indices_keep_their_ceiling_and_gain_dynamic_defaults() {
        for (index, rate) in [30, 60, 15, 90, 120, 144, 160].into_iter().enumerate() {
            let cfg: AppConfig = serde_json::from_value(serde_json::json!({
                "fps_index": index
            })).unwrap();
            assert_eq!(crate::FPS_OPTIONS[cfg.fps_index], rate);
            assert_eq!(cfg.min_fps, 10);
            assert_eq!(cfg.screenshot_template, "%PN:20%");
            assert!(cfg.screenshots_dir.is_empty());
        }
        let mut cfg = AppConfig::default();
        assert_eq!(crate::FPS_OPTIONS[cfg.fps_index], 0);
        cfg.fps_index = 99;
        cfg.min_fps = 0;
        cfg.normalize_frame_rates();
        assert_eq!((cfg.fps_index, cfg.min_fps), (7, 0));
    }
}
