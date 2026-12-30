#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::BufRead;
use sumi_lib::config::load_config;
use sumi_lib::viewer::{run_viewer, ViewerLaunchSpec, ViewerSource};
use sumi_lib::FPS_OPTIONS;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.first().map(|s| s.as_str()) == Some("--internal-viewer") {
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line).is_err() {
            eprintln!("Sumi: failed to read viewer spec from stdin");
            std::process::exit(1);
        }
        let spec: ViewerLaunchSpec = match serde_json::from_str(line.trim()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("Sumi: invalid viewer spec: {e}");
                std::process::exit(1);
            }
        };
        if let Err(e) = run_viewer(spec) {
            eprintln!("Sumi viewer error: {e}");
            std::process::exit(1);
        }
        return;
    }

    if args.first().map(|s| s.as_str()) == Some("--virtual") {
        if args.get(2).map(|s| s.as_str()) != Some("--") || args.len() < 4 {
            eprintln!("usage: sumi --virtual 1920x1080 -- program [args...]");
            std::process::exit(2);
        }
        let cfg = load_config();
        let fps = *FPS_OPTIONS.get(cfg.fps_index).unwrap_or(&0);
        let resolution = if args[1].eq_ignore_ascii_case("auto") {
            cfg.virtual_size.clone()
        } else {
            args[1].clone()
        };
        let use_gamescope = match std::env::var("SUMI_GAMESCOPE").ok().as_deref() {
            Some("0") | Some("false") => false,
            Some("1") | Some("true") => true,
            _ => cfg.virtual_gpu,
        };
        let spec = ViewerLaunchSpec {
            source: ViewerSource::Virtual {
                args: args[3..].to_vec(),
                resolution,
                use_gamescope,
                wrapped: true,
                wine_prefix: None,
                proton_path: None,
            },
            profiles: cfg.profiles,
            selected: cfg.selected,
            strength: cfg.amount,
            fps,
            min_fps: cfg.min_fps,
            screenshots_dir: cfg.screenshots_dir,
            screenshot_template: cfg.screenshot_template,
            fullscreen: cfg.full,
            auto_skip_launcher: cfg.auto_skip_launcher,
            launcher_size_ratio: cfg.launcher_size_ratio,
            show_fps_overlay: cfg.show_fps_overlay,
            fps_overlay_position: cfg.fps_overlay_position,
            ipc: false,
        };
        if let Err(e) = run_viewer(spec) {
            eprintln!("Sumi: {e}");
            std::process::exit(1);
        }
        return;
    }

    if args.first().map(|s| s.as_str()) == Some("--image") {
        let Some(path) = args.get(1) else {
            eprintln!("usage: sumi --image /path/to/screenshot.png");
            std::process::exit(2);
        };
        let cfg = load_config();
        let fps = *FPS_OPTIONS.get(cfg.fps_index).unwrap_or(&0);
        let spec = ViewerLaunchSpec {
            source: ViewerSource::Image { path: path.clone() },
            profiles: cfg.profiles,
            selected: cfg.selected,
            strength: cfg.amount,
            fps,
            min_fps: cfg.min_fps,
            screenshots_dir: cfg.screenshots_dir,
            screenshot_template: cfg.screenshot_template,
            fullscreen: cfg.full,
            auto_skip_launcher: false,
            launcher_size_ratio: cfg.launcher_size_ratio,
            show_fps_overlay: cfg.show_fps_overlay,
            fps_overlay_position: cfg.fps_overlay_position,
            ipc: false,
        };
        if let Err(e) = run_viewer(spec) {
            eprintln!("Sumi: {e}");
            std::process::exit(1);
        }
        return;
    }

    if args.first().map(|s| s.as_str()) == Some("--") {
        if args.len() < 2 {
            eprintln!("usage: sumi -- program [args...]");
            std::process::exit(2);
        }
        let cfg = load_config();
        let fps = *FPS_OPTIONS.get(cfg.fps_index).unwrap_or(&0);
        let spec = ViewerLaunchSpec {
            source: ViewerSource::Virtual {
                args: args[1..].to_vec(),
                resolution: cfg.virtual_size,
                use_gamescope: cfg.virtual_gpu,
                wrapped: false,
                wine_prefix: if cfg.wine_prefix.trim().is_empty() {
                    None
                } else {
                    Some(cfg.wine_prefix)
                },
                proton_path: if cfg.proton_path.trim().is_empty() {
                    None
                } else {
                    Some(cfg.proton_path)
                },
            },
            profiles: cfg.profiles,
            selected: cfg.selected,
            strength: cfg.amount,
            fps,
            min_fps: cfg.min_fps,
            screenshots_dir: cfg.screenshots_dir,
            screenshot_template: cfg.screenshot_template,
            fullscreen: cfg.full,
            auto_skip_launcher: cfg.auto_skip_launcher,
            launcher_size_ratio: cfg.launcher_size_ratio,
            show_fps_overlay: cfg.show_fps_overlay,
            fps_overlay_position: cfg.fps_overlay_position,
            ipc: false,
        };
        if let Err(e) = run_viewer(spec) {
            eprintln!("Sumi: {e}");
            std::process::exit(1);
        }
        return;
    }

    if args.first().map(|s| s.as_str()) == Some("--steam") {
        let app_id = args.get(1).cloned().unwrap_or_else(|| "412830".into());
        sumi_lib::run_tauri_app(Some(app_id));
        return;
    }

    sumi_lib::run_tauri_app(None);
}
