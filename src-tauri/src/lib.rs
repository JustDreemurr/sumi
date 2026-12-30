pub mod capture;
pub mod chain;
pub mod config;
pub mod gpu;
pub mod models;
pub mod neural_graphs;
pub mod osd;
pub mod render;
pub mod shaders;
pub mod viewer;
pub mod x11_ffi;

use base64::Engine;
use capture::{list_x11_windows, WindowInfo};
use chain::{
    default_profiles, estimate_chain, parse_magpie_profiles, serialize_magpie, split_command,
    ChainEstimate, Profile, Size2D, Step,
};
use config::{load_config, save_config, which_exists, AppConfig};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use viewer::{ViewerCommand, ViewerEvent, ViewerLaunchSpec, ViewerSource};

pub const FPS_OPTIONS: [u32; 8] = [30, 60, 15, 90, 120, 144, 160, 0];

struct ActiveViewer {
    child: Child,
    stdin: ChildStdin,
}

pub struct AppState {
    config: Mutex<AppConfig>,
    viewer: Mutex<Option<ActiveViewer>>,
    initial_steam_id: Mutex<Option<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemCapabilities {
    pub has_x11: bool,
    pub has_wayland: bool,
    pub has_gamescope: bool,
    pub has_xvfb: bool,
    pub has_wine: bool,
    pub has_steam: bool,
    pub sumi_steam_path: String,
    pub steam_launch_option: String,
    pub config_path: String,
    pub initial_steam_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonitorInfo {
    pub index: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImagePreviewData {
    pub data_url: String,
    pub width: u32,
    pub height: u32,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportResult {
    pub added: usize,
    pub errors: Vec<String>,
    pub config: AppConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "tab", rename_all = "snake_case")]
pub enum LaunchRequest {
    Window {
        window_id: u64,
    },
    Virtual {
        command: String,
        resolution: String,
        use_gamescope: bool,
        #[serde(default)]
        wine_prefix: String,
        #[serde(default)]
        proton_path: String,
    },
    Image {
        path: String,
    },
    Steam {
        app_id: String,
    },
}

fn resolve_sumi_steam_path() -> String {
    if Path::new("/usr/bin/sumi-steam").exists() {
        return "/usr/bin/sumi-steam".into();
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let direct = dir.join("sumi-steam");
            if direct.exists() {
                return std::fs::canonicalize(&direct)
                    .unwrap_or(direct)
                    .display()
                    .to_string();
            }
            // When running from src-tauri/target/{release,debug}/sumi inside the repo
            let repo_root = dir.join("../../../sumi-steam");
            if repo_root.exists() {
                return std::fs::canonicalize(&repo_root)
                    .unwrap_or(repo_root)
                    .display()
                    .to_string();
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let local = cwd.join("sumi-steam");
        if local.exists() {
            return std::fs::canonicalize(&local)
                .unwrap_or(local)
                .display()
                .to_string();
        }
    }
    "sumi-steam".into()
}

fn compute_steam_launch_option(sumi_steam_path: &str) -> String {
    if sumi_steam_path == "/usr/bin/sumi-steam" || sumi_steam_path == "sumi-steam" {
        "sumi-steam %command%".into()
    } else {
        format!("\"{sumi_steam_path}\" %command%")
    }
}

fn start_steam_appid(app_id: &str) -> Result<String, String> {
    let id = app_id.trim();
    if id.is_empty()
        || id.len() > 10
        || id.starts_with('0')
        || !id.chars().all(|c| c.is_ascii_digit())
    {
        return Err("请输入有效的数字 App ID".into());
    }
    if std::env::var("DISPLAY").unwrap_or_default().is_empty() {
        return Err("需要 X11 或 XWayland 显示连接".into());
    }
    Command::new("steam")
        .args(["-applaunch", id])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法启动 Steam 客户端，请确认已安装 steam。".to_string())?;
    Ok("已请求 Steam 启动游戏。虚拟显示器需在 Steam 启动选项中设置 sumi-steam %command%。".into())
}

#[tauri::command]
fn get_config(state: State<AppState>) -> AppConfig {
    state.config.lock().unwrap().clone()
}

#[tauri::command]
fn update_config(state: State<AppState>, mut config: AppConfig) -> Result<AppConfig, String> {
    if config.profiles.is_empty() {
        config.profiles = default_profiles();
    }
    if config.selected >= config.profiles.len() {
        config.selected = 0;
    }
    config.amount = config.amount.clamp(0, 100);
    config.normalize_frame_rates();
    save_config(&config)?;
    *state.config.lock().unwrap() = config.clone();
    Ok(config)
}

#[tauri::command]
fn get_system_capabilities(state: State<AppState>) -> SystemCapabilities {
    let has_x11 = !std::env::var("DISPLAY").unwrap_or_default().is_empty();
    let has_wayland = !std::env::var("WAYLAND_DISPLAY")
        .unwrap_or_default()
        .is_empty();
    let initial = state.initial_steam_id.lock().unwrap().take();
    let sumi_steam_path = resolve_sumi_steam_path();
    let steam_launch_option = compute_steam_launch_option(&sumi_steam_path);
    SystemCapabilities {
        has_x11,
        has_wayland,
        has_gamescope: which_exists("gamescope"),
        has_xvfb: which_exists("Xvfb"),
        has_wine: which_exists("wine"),
        has_steam: which_exists("steam"),
        sumi_steam_path,
        steam_launch_option,
        config_path: config::config_path().display().to_string(),
        initial_steam_id: initial,
    }
}

#[tauri::command]
fn list_proton_runners() -> Vec<String> {
    let mut found = Vec::new();
    let mut dirs_to_scan: Vec<std::path::PathBuf> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        dirs_to_scan.push(home.join(".steam/root/compatibilitytools.d"));
        dirs_to_scan.push(home.join(".local/share/Steam/compatibilitytools.d"));
        dirs_to_scan.push(home.join(".local/share/Steam/steamapps/common"));
    }
    dirs_to_scan.push(std::path::PathBuf::from("/usr/share/steam/compatibilitytools.d"));

    for dir in dirs_to_scan {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() && p.join("proton").is_file() {
                    let canonical = std::fs::canonicalize(&p).unwrap_or(p);
                    let s = canonical.display().to_string();
                    if !found.contains(&s) {
                        found.push(s);
                    }
                }
            }
        }
    }
    found.sort();
    found
}

#[tauri::command]
fn list_windows() -> Result<Vec<WindowInfo>, String> {
    list_x11_windows()
}

#[tauri::command]
fn list_monitors(app: AppHandle) -> Vec<MonitorInfo> {
    let mut out = Vec::new();
    if let Ok(monitors) = app.available_monitors() {
        for (index, m) in monitors.into_iter().enumerate() {
            let sz = m.size();
            let name = m
                .name()
                .cloned()
                .unwrap_or_else(|| format!("显示器 {}", index + 1));
            out.push(MonitorInfo {
                index,
                name,
                width: sz.width,
                height: sz.height,
                scale_factor: m.scale_factor(),
            });
        }
    }
    if out.is_empty() {
        out.push(MonitorInfo {
            index: 0,
            name: "主显示器".into(),
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        });
    }
    out
}

#[tauri::command]
fn estimate_chain_cmd(steps: Vec<Step>, input: Size2D, target: Size2D) -> ChainEstimate {
    estimate_chain(&steps, input, target)
}

#[tauri::command]
fn get_effect_graph(kind: usize) -> Vec<shaders::WireShaderPass> {
    shaders::wire_graph_for_kind(kind)
}

#[tauri::command]
fn import_profiles_from_file(
    state: State<AppState>,
    path: String,
) -> Result<ImportResult, String> {
    let meta = std::fs::metadata(&path).map_err(|_| "无法读取所选文件".to_string())?;
    if meta.len() > 4_194_304 {
        return Err("请选择小于 4 MiB 的 JSON 文件".into());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("读取失败: {e}"))?;
    let (added_profiles, errors) = parse_magpie_profiles(&text);
    let added = added_profiles.len();
    let mut cfg = state.config.lock().unwrap();
    if added > 0 {
        let start = cfg.profiles.len();
        cfg.profiles.extend(added_profiles);
        cfg.selected = start;
        save_config(&cfg)?;
    }
    Ok(ImportResult {
        added,
        errors,
        config: cfg.clone(),
    })
}

#[tauri::command]
fn export_profile_to_file(
    state: State<AppState>,
    index: usize,
    path: String,
) -> Result<(), String> {
    let cfg = state.config.lock().unwrap();
    let profile = cfg
        .profiles
        .get(index)
        .ok_or_else(|| "方案索引无效".to_string())?;
    let json = serialize_magpie(std::slice::from_ref(profile));
    std::fs::write(&path, json).map_err(|e| format!("导出失败: {e}"))?;
    Ok(())
}

#[tauri::command]
fn read_image_preview(path: String) -> Result<ImagePreviewData, String> {
    let p = Path::new(&path);
    let meta = std::fs::metadata(p).map_err(|_| "无法访问图片文件".to_string())?;
    if meta.len() > 40 * 1024 * 1024 {
        return Err("图片体积超过 40 MiB".into());
    }
    let img = image::open(p).map_err(|e| format!("无法解码图片: {e}"))?;
    let width = img.width();
    let height = img.height();
    let bytes = std::fs::read(p).map_err(|e| format!("读取图片失败: {e}"))?;
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => "image/png",
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(ImagePreviewData {
        data_url: format!("data:{mime};base64,{b64}"),
        width,
        height,
        path,
    })
}

#[tauri::command]
fn launch_viewer(
    app: AppHandle,
    state: State<AppState>,
    request: LaunchRequest,
) -> Result<String, String> {
    if let LaunchRequest::Steam { app_id } = &request {
        {
            let mut cfg = state.config.lock().unwrap();
            cfg.steam_id = app_id.trim().to_string();
            let _ = save_config(&cfg);
        }
        return start_steam_appid(app_id);
    }

    // Stop any previously active viewer
    {
        let mut guard = state.viewer.lock().unwrap();
        if let Some(mut active) = guard.take() {
            let _ = send_viewer_cmd(&mut active.stdin, &ViewerCommand::Close);
            let _ = active.child.kill();
            let _ = active.child.wait();
        }
    }

    let cfg = state.config.lock().unwrap().clone();
    let fps = *FPS_OPTIONS.get(cfg.fps_index).unwrap_or(&0);

    let source = match request {
        LaunchRequest::Window { window_id } => {
            if window_id == 0 {
                return Err("请先刷新并选择一个目标窗口".into());
            }
            ViewerSource::Window { window_id }
        }
        LaunchRequest::Virtual {
            command,
            resolution,
            use_gamescope,
            wine_prefix,
            proton_path,
        } => {
            let args = split_command(&command);
            if args.is_empty() {
                return Err("请输入要启动的游戏路径或命令".into());
            }
            validate_resolution(&resolution)?;
            ViewerSource::Virtual {
                args,
                resolution,
                use_gamescope,
                wrapped: false,
                wine_prefix: if wine_prefix.trim().is_empty() {
                    None
                } else {
                    Some(wine_prefix)
                },
                proton_path: if proton_path.trim().is_empty() {
                    None
                } else {
                    Some(proton_path)
                },
            }
        }
        LaunchRequest::Image { path } => {
            if path.trim().is_empty() || !Path::new(&path).is_file() {
                return Err("请选择有效的本地截图文件".into());
            }
            ViewerSource::Image { path }
        }
        LaunchRequest::Steam { .. } => unreachable!(),
    };

    let spec = ViewerLaunchSpec {
        source,
        profiles: cfg.profiles.clone(),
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
        fps_overlay_position: cfg.fps_overlay_position.clone(),
        ipc: true,
    };

    let exe = std::env::current_exe().map_err(|e| format!("无法定位可执行文件: {e}"))?;
    let mut child = Command::new(exe)
        .arg("--internal-viewer")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("无法启动渲染进程: {e}"))?;

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "无法建立渲染进程输入通道".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "无法建立渲染进程输出通道".to_string())?;

    let spec_line = serde_json::to_string(&spec).map_err(|e| e.to_string())?;
    writeln!(stdin, "{spec_line}").map_err(|e| format!("发送渲染配置失败: {e}"))?;
    stdin.flush().map_err(|e| e.to_string())?;

    *state.viewer.lock().unwrap() = Some(ActiveViewer { child, stdin });

    let app_handle = app.clone();
    std::thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(ev) = serde_json::from_str::<ViewerEvent>(trimmed) {
                match &ev {
                    ViewerEvent::Started => {
                        if let Some(win) = app_handle.get_webview_window("main") {
                            let _ = win.hide();
                        }
                        let _ = app_handle.emit("viewer-started", &ev);
                    }
                    ViewerEvent::OpenEditor { .. } => {
                        if let Some(win) = app_handle.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                        let _ = app_handle.emit("viewer-open-editor", &ev);
                    }
                    ViewerEvent::Stats { .. } => {
                        let _ = app_handle.emit("viewer-stats", &ev);
                    }
                    ViewerEvent::Error { .. } => {
                        if let Some(win) = app_handle.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                        let _ = app_handle.emit("viewer-error", &ev);
                    }
                    ViewerEvent::Closed { selected, strength } => {
                        if let Some(st) = app_handle.try_state::<AppState>() {
                            let mut cfg = st.config.lock().unwrap();
                            let fresh = load_config();
                            *cfg = fresh;
                            if *selected < cfg.profiles.len() {
                                cfg.selected = *selected;
                            }
                            cfg.amount = *strength;
                            let _ = save_config(&cfg);
                        }
                        let _ = app_handle.emit("viewer-closed", &ev);
                    }
                }
            }
        }
        // Process exited: restore main window and clear handle
        if let Some(st) = app_handle.try_state::<AppState>() {
            let mut guard = st.viewer.lock().unwrap();
            if let Some(mut active) = guard.take() {
                let _ = active.child.wait();
            }
        }
        if let Some(win) = app_handle.get_webview_window("main") {
            let _ = win.show();
            let _ = win.set_focus();
        }
        let _ = app_handle.emit("viewer-exited", ());
    });

    Ok("映窗渲染器已启动".into())
}

#[tauri::command]
fn apply_live_profile(
    app: AppHandle,
    state: State<AppState>,
    index: usize,
    profile: Profile,
) -> Result<(), String> {
    {
        let mut cfg = state.config.lock().unwrap();
        if index < cfg.profiles.len() {
            cfg.profiles[index] = profile.clone();
            cfg.selected = index;
        } else {
            cfg.profiles.push(profile.clone());
            cfg.selected = cfg.profiles.len() - 1;
        }
        save_config(&cfg)?;
    }
    let mut guard = state.viewer.lock().unwrap();
    if let Some(ref mut active) = *guard {
        send_viewer_cmd(&mut active.stdin, &ViewerCommand::ApplyProfile { index, profile })?;
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.hide();
        }
    }
    Ok(())
}

#[tauri::command]
fn resume_live_viewer(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let mut guard = state.viewer.lock().unwrap();
    if let Some(ref mut active) = *guard {
        send_viewer_cmd(&mut active.stdin, &ViewerCommand::Resume)?;
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.hide();
        }
    }
    Ok(())
}

#[tauri::command]
fn stop_live_viewer(state: State<AppState>) -> Result<(), String> {
    let mut guard = state.viewer.lock().unwrap();
    if let Some(ref mut active) = *guard {
        let _ = send_viewer_cmd(&mut active.stdin, &ViewerCommand::Close);
    }
    Ok(())
}

fn send_viewer_cmd(stdin: &mut ChildStdin, cmd: &ViewerCommand) -> Result<(), String> {
    let line = serde_json::to_string(cmd).map_err(|e| e.to_string())?;
    writeln!(stdin, "{line}").map_err(|e| e.to_string())?;
    stdin.flush().map_err(|e| e.to_string())
}

fn validate_resolution(res: &str) -> Result<(), String> {
    let parts: Vec<&str> = res.trim().split('x').collect();
    if parts.len() != 2 {
        return Err("分辨率格式应为 1280x720".into());
    }
    let (Ok(w), Ok(h)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) else {
        return Err("分辨率格式应为 1280x720".into());
    };
    if w < 100 || h < 100 {
        return Err("分辨率过小，格式应为 1280x720".into());
    }
    if w > 4096 || h > 4096 {
        return Err("独立屏幕单边上限为 4096 像素".into());
    }
    Ok(())
}

pub fn run_tauri_app(initial_steam_id: Option<String>) {
    let cfg = load_config();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(AppState {
            config: Mutex::new(cfg),
            viewer: Mutex::new(None),
            initial_steam_id: Mutex::new(initial_steam_id),
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            update_config,
            get_system_capabilities,
            list_proton_runners,
            list_windows,
            list_monitors,
            estimate_chain_cmd,
            get_effect_graph,
            import_profiles_from_file,
            export_profile_to_file,
            read_image_preview,
            launch_viewer,
            apply_live_profile,
            resume_live_viewer,
            stop_live_viewer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sumi Tauri application");
}
