use crate::capture::{CpuFrame, GrabResult, Source, WindowRole};
use crate::chain::{Profile, Size2D};
use crate::config::{load_config, save_config};
use crate::gpu::SharedFrame;
use crate::osd::PerfHudData;
use crate::render::{HudCorner, Renderer};
use crate::x11_ffi::{Window, XKeysymToKeycode};
use frame_stats::{compute_frametime_stats, FrameStats};
use glutin::config::{Api, ConfigTemplateBuilder};
use glutin::context::{
    ContextApi, ContextAttributesBuilder, GlProfile, PossiblyCurrentContext, Version,
};
use glutin::display::GetGlDisplay;
use glutin::prelude::*;
use glutin::surface::{Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use glutin_winit::{ApiPreference, DisplayBuilder};
use glow::HasContext;
use raw_window_handle::HasWindowHandle;
use serde::{Deserialize, Serialize};
use std::ffi::CString;
use std::io::{BufRead, Write};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::platform::scancode::PhysicalKeyExtScancode;
use winit::window::{Fullscreen, Window as WinitWindow, WindowAttributes, WindowId};

mod frame_stats;
mod pacing;
mod screenshot;
use pacing::Pacer;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ViewerSource {
    Image { path: String },
    Window { window_id: u64 },
    Virtual {
        args: Vec<String>,
        resolution: String,
        use_gamescope: bool,
        wrapped: bool,
        #[serde(default)]
        wine_prefix: Option<String>,
        #[serde(default)]
        proton_path: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViewerLaunchSpec {
    pub source: ViewerSource,
    pub profiles: Vec<Profile>,
    pub selected: usize,
    pub strength: i32,
    pub fps: u32,
    #[serde(default = "default_min_fps")]
    pub min_fps: u32,
    #[serde(default)]
    pub screenshots_dir: String,
    #[serde(default)]
    pub screenshot_template: String,
    pub fullscreen: bool,
    #[serde(default = "default_true")]
    pub auto_skip_launcher: bool,
    #[serde(default = "default_ratio")]
    pub launcher_size_ratio: u32,
    #[serde(default = "default_true")]
    pub show_fps_overlay: bool,
    #[serde(default = "default_hud_pos")]
    pub fps_overlay_position: String,
    pub ipc: bool,
}

fn default_min_fps() -> u32 { 10 }

fn default_hud_pos() -> String {
    "top-right".into()
}

fn default_true() -> bool {
    true
}

fn default_ratio() -> u32 {
    80
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StageOverride {
    Auto,
    ForceGame,
    ForceLauncher,
}

fn parse_resolution_size(res: &str) -> Size2D {
    let mut parts = res.trim().split('x');
    if let (Some(w), Some(h)) = (parts.next(), parts.next()) {
        if let (Ok(wn), Ok(hn)) = (w.parse::<u32>(), h.parse::<u32>()) {
            return Size2D::new(wn, hn);
        }
    }
    Size2D::new(0, 0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum ViewerCommand {
    ApplyProfile { index: usize, profile: Profile },
    SetStrength { strength: i32 },
    SelectProfile { index: usize },
    Resume,
    Close,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum ViewerEvent {
    Started,
    OpenEditor {
        profile_index: usize,
        profile: Profile,
        source_size: Size2D,
        viewport_size: Size2D,
    },
    Stats {
        backend: String,
        src_w: u32,
        src_h: u32,
        dst_w: u32,
        dst_h: u32,
        capture_fps: u32,
        render_fps: u32,
        swap_fps: u32,
    },
    Error {
        message: String,
    },
    Closed {
        selected: usize,
        strength: i32,
    },
}

fn emit_ipc(enabled: bool, event: &ViewerEvent) {
    if !enabled {
        return;
    }
    if let Ok(line) = serde_json::to_string(event) {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    }
}

struct GlState {
    renderer: Renderer,
    context: PossiblyCurrentContext,
    surface: Surface<WindowSurface>,
    // Fields drop in declaration order. The native window must outlive the GL surface.
    window: WinitWindow,
}

struct ViewerApp {
    spec: ViewerLaunchSpec,
    ipc_rx: Option<Receiver<ViewerCommand>>,
    gl_state: Option<GlState>,

    src: Option<Source>,
    frame: CpuFrame,
    shared: Option<SharedFrame>,

    profiles: Vec<Profile>,
    selected: usize,
    strength: i32,
    compare: bool,
    paused_for_editor: bool,
    show_hud: bool,
    hud_corner: HudCorner,
    shift_down: bool,
    alt_down: bool,
    screenshot_key_down: bool,
    screenshots: screenshot::Screenshots,

    virtual_target: Size2D,
    stage_override: StageOverride,
    in_launcher_mode: bool,
    last_client_role: Option<WindowRole>,
    last_client_window: Window,

    last_mapped: (i32, i32),
    wheel_accum: f32,

    pacing: Pacer,
    next_housekeeping: Instant,
    next_scan: Instant,
    stats_at: Instant,
    hud_at: Instant,
    toast_redraw_at: Instant,
    stats: FrameStats,
    empty_since: Option<Instant>,
    had_image: bool,
    trace: bool,

    toast_until: Option<Instant>,
    toast_set_at: Option<Instant>,
    closing_at: Option<Instant>,
    pending_toast: Option<String>,
    startup_error: Option<String>,
}

impl ViewerApp {
    fn new(spec: ViewerLaunchSpec, ipc_rx: Option<Receiver<ViewerCommand>>) -> Result<Self, String> {
        let mut src = None;
        let mut frame = CpuFrame::default();

        match &spec.source {
            ViewerSource::Image { path } => {
                frame = CpuFrame::from_image_path(&PathBuf::from(path))?;
            }
            ViewerSource::Window { window_id } => {
                let mut s = Source::default();
                if !s.open(None) || !s.attach(*window_id as Window) {
                    return Err(if s.error.is_empty() {
                        "无法接入目标窗口".into()
                    } else {
                        s.error.clone()
                    });
                }
                src = Some(s);
            }
            ViewerSource::Virtual {
                args,
                resolution,
                use_gamescope,
                wrapped,
                wine_prefix,
                proton_path,
            } => {
                let mut s = Source::default();
                if !s.launch(
                    args.clone(),
                    resolution,
                    *use_gamescope,
                    spec.fps,
                    *wrapped,
                    wine_prefix.as_deref(),
                    proton_path.as_deref(),
                ) {
                    return Err(if s.error.is_empty() {
                        "无法启动虚拟显示器".into()
                    } else {
                        s.error.clone()
                    });
                }
                src = Some(s);
            }
        }

        let virtual_target = match &spec.source {
            ViewerSource::Virtual { resolution, .. } => parse_resolution_size(resolution),
            _ => Size2D::new(0, 0),
        };
        let start_in_launcher = spec.auto_skip_launcher && !virtual_target.is_empty();

        let now = Instant::now();
        let pacing = Pacer::new(now, spec.fps, spec.min_fps);
        let selected = spec.selected.min(spec.profiles.len().saturating_sub(1));
        let show_hud = spec.show_fps_overlay;
        let hud_corner = HudCorner::from_str(&spec.fps_overlay_position);

        Ok(Self {
            profiles: spec.profiles.clone(),
            selected,
            strength: spec.strength.clamp(0, 100),
            spec,
            ipc_rx,
            gl_state: None,
            src,
            frame,
            shared: None,
            compare: false,
            paused_for_editor: false,
            show_hud,
            hud_corner,
            shift_down: false,
            alt_down: false,
            screenshot_key_down: false,
            screenshots: screenshot::Screenshots::default(),
            virtual_target,
            stage_override: StageOverride::Auto,
            in_launcher_mode: start_in_launcher,
            last_client_role: None,
            last_client_window: 0,
            last_mapped: (0, 0),
            wheel_accum: 0.0,
            pacing,
            next_housekeeping: now,
            next_scan: now,
            stats_at: now,
            hud_at: now,
            toast_redraw_at: now,
            stats: FrameStats::new(now),
            empty_since: None,
            had_image: false,
            trace: std::env::var_os("SUMI_STATS").is_some(),
            toast_until: None,
            toast_set_at: None,
            closing_at: None,
            pending_toast: None,
            startup_error: None,
        })
    }

    fn source_size(&self) -> Size2D {
        self.shared
            .as_ref()
            .map(|g| g.size)
            .unwrap_or_else(|| self.frame.size())
    }

    fn show_toast(&mut self, text: impl Into<String>) {
        let msg = text.into();
        let now = Instant::now();
        self.toast_set_at = Some(now);
        self.toast_until = Some(now + Duration::from_millis(2600));
        if let Some(ref mut gl) = self.gl_state {
            gl.renderer.set_toast_text(Some(&msg));
            gl.window.request_redraw();
        } else {
            self.pending_toast = Some(msg);
        }
    }

    fn toast_alpha(&self) -> f32 {
        let (Some(set_at), Some(until)) = (self.toast_set_at, self.toast_until) else {
            return 0.0;
        };
        let now = Instant::now();
        if now >= until {
            return 0.0;
        }
        let fade_in = (now.duration_since(set_at).as_secs_f32() / 0.16).clamp(0.0, 1.0);
        let remain = until.saturating_duration_since(now).as_secs_f32();
        let fade_out = (remain / 0.35).clamp(0.0, 1.0);
        fade_in.min(fade_out)
    }

    fn use_profile(&mut self, index: usize) {
        if self.profiles.is_empty() {
            return;
        }
        self.selected = index % self.profiles.len();
        let name = self.profiles[self.selected].name.clone();
        let steps = self.profiles[self.selected].steps.clone();
        if let Some(ref mut gl) = self.gl_state {
            gl.renderer.chain = steps;
            gl.renderer.reset_chain();
        }
        self.show_toast(name);
    }

    fn persist_selection(&self) {
        let mut cfg = load_config();
        cfg.profiles = self.profiles.clone();
        cfg.selected = self.selected;
        cfg.amount = self.strength;
        let _ = save_config(&cfg);
    }

    fn map_point(&mut self, px: f64, py: f64) -> bool {
        let src_sz = self.source_size();
        if src_sz.is_empty() {
            return false;
        }
        let Some(ref gl) = self.gl_state else {
            return false;
        };
        let win_sz = gl.window.inner_size();
        let canvas = Size2D::new(win_sz.width, win_sz.height);
        let r = gl.renderer.physical_area(canvas, src_sz);
        let ix = px.round() as i32;
        let iy = py.round() as i32;
        if !r.contains(ix, iy) || r.width <= 0 || r.height <= 0 {
            return false;
        }
        self.last_mapped = (
            ((ix - r.x) as i64 * src_sz.width as i64 / r.width as i64) as i32,
            ((iy - r.y) as i64 * src_sz.height as i64 / r.height as i64) as i32,
        );
        true
    }

    fn process_ipc(&mut self, event_loop: &ActiveEventLoop) {
        let mut cmds = Vec::new();
        if let Some(ref rx) = self.ipc_rx {
            while let Ok(cmd) = rx.try_recv() {
                cmds.push(cmd);
            }
        }
        for cmd in cmds {
            match cmd {
                ViewerCommand::ApplyProfile { index, profile } => {
                    if index < self.profiles.len() {
                        self.profiles[index] = profile;
                    } else {
                        self.profiles.push(profile);
                    }
                    self.paused_for_editor = false;
                    self.use_profile(index.min(self.profiles.len() - 1));
                    self.persist_selection();
                }
                ViewerCommand::SetStrength { strength } => {
                    self.strength = strength.clamp(0, 100);
                    if let Some(ref mut gl) = self.gl_state {
                        gl.renderer.set_strength(self.strength);
                        gl.window.request_redraw();
                    }
                    self.show_toast(format!("滤镜强度    {}%", self.strength));
                }
                ViewerCommand::SelectProfile { index } => {
                    self.use_profile(index);
                }
                ViewerCommand::Resume => {
                    self.paused_for_editor = false;
                }
                ViewerCommand::Close => {
                    self.finish(event_loop);
                    return;
                }
            }
        }
    }

    fn tick(&mut self, event_loop: &ActiveEventLoop) {
        self.process_ipc(event_loop);
        if let Some(gl) = &self.gl_state {
            if let Some(result) = self.screenshots.poll(&gl.renderer, false) {
                self.show_toast(match result {
                    Ok(name) => format!("截图已保存  {name}"),
                    Err(err) => format!("截图失败  {err}"),
                });
            }
        }

        let now = Instant::now();
        if let Some(close_at) = self.closing_at {
            if now >= close_at {
                self.finish(event_loop);
                return;
            }
        }

        // Prune sliding 1s FPS windows and 2s frametime window, update IPC (1 Hz) & HUD (4 Hz)
        let dt = now.duration_since(self.stats_at).as_secs_f64();
        let hud_due = self.show_hud && now.duration_since(self.hud_at) >= Duration::from_millis(250);
        if dt >= 1.0 || hud_due {
            let sample = self.stats.sample(now);
            let cap_fps = sample.capture_fps;
            let ren_fps = sample.render_fps;
            let swp_fps = sample.swap_fps;

            let src_sz = self.source_size();
            let (dst_sz, using_gpu) = if let Some(ref gl) = self.gl_state {
                let win_sz = gl.window.inner_size();
                let area = gl
                    .renderer
                    .physical_area(Size2D::new(win_sz.width, win_sz.height), src_sz);
                (
                    Size2D::new(area.width.max(0) as u32, area.height.max(0) as u32),
                    gl.renderer.using_gpu_capture(&self.shared),
                )
            } else {
                (Size2D::new(0, 0), false)
            };

            let backend = if let Some(ref s) = self.src {
                s.backend_label(using_gpu)
            } else {
                "图片"
            };

            if dt >= 1.0 {
                if let Some(gl) = &self.gl_state {
                    self.pacing.monitor_changed(
                        gl.window.current_monitor().and_then(|m| m.refresh_rate_millihertz()),
                    );
                }
                if self.trace {
                    let line = format!(
                        "{backend}  ·  {}×{} → {}×{}  ·  采集 {cap_fps}  渲染 {ren_fps}  提交 {swp_fps} FPS  (绘制及交换 {:.1} ms)",
                        src_sz.width,
                        src_sz.height,
                        dst_sz.width,
                        dst_sz.height,
                        sample.draw_ms,
                    );
                    eprintln!("Sumi: {line}");
                }
                emit_ipc(
                    self.spec.ipc,
                    &ViewerEvent::Stats {
                        backend: backend.into(),
                        src_w: src_sz.width,
                        src_h: src_sz.height,
                        dst_w: dst_sz.width,
                        dst_h: dst_sz.height,
                        capture_fps: cap_fps,
                        render_fps: ren_fps,
                        swap_fps: swp_fps,
                    },
                );
                self.stats_at = now;
            }

            if self.show_hud && (hud_due || dt >= 1.0) {
                let (avg_ms, low_fps) = compute_frametime_stats(&sample.intervals);
                let stage_label = if self.in_launcher_mode {
                    "启动器直通"
                } else if self.compare {
                    "分屏对比"
                } else {
                    "滤镜缩放"
                };
                let profile_name = self
                    .profiles
                    .get(self.selected)
                    .map(|p| p.name.as_str())
                    .unwrap_or("原图");
                let hud_data = PerfHudData {
                    render_fps: ren_fps,
                    capture_fps: cap_fps,
                    swap_fps: swp_fps,
                    one_pct_low_fps: low_fps,
                    frametime_ms: avg_ms,
                    draw_ms: sample.draw_ms,
                    backend,
                    stage_label,
                    src_w: src_sz.width,
                    src_h: src_sz.height,
                    dst_w: dst_sz.width,
                    dst_h: dst_sz.height,
                    profile_name,
                    frametimes_ms: &sample.intervals,
                };
                if let Some(ref mut gl) = self.gl_state {
                    gl.renderer.set_perf_hud(Some(&hud_data));
                    gl.window.request_redraw();
                }
                self.hud_at = now;
            }
        }

        // Only animate redraws during toast fade-in (160ms) and fade-out (350ms), throttled to 60 Hz
        if let (Some(set_at), Some(until)) = (self.toast_set_at, self.toast_until) {
            let in_fade_in = now < set_at + Duration::from_millis(180);
            let in_fade_out = now + Duration::from_millis(370) >= until && now <= until + Duration::from_millis(40);
            if (in_fade_in || in_fade_out)
                && now.duration_since(self.toast_redraw_at) >= Duration::from_millis(16)
            {
                self.toast_redraw_at = now;
                if let Some(ref gl) = self.gl_state {
                    gl.window.request_redraw();
                }
            }
        }

        if self.paused_for_editor || self.closing_at.is_some() || now < self.pacing.next() {
            return;
        }

        let mut fallback_toast = false;
        let mut fatal_err: Option<String> = None;
        let mut had_gpu_fail = false;

        if let Some(ref mut gl) = self.gl_state {
            if let Some(err) = gl.renderer.error.take() {
                if !gl.renderer.chain.is_empty() {
                    gl.renderer.chain.clear();
                    gl.renderer.reset_chain();
                    emit_ipc(
                        self.spec.ipc,
                        &ViewerEvent::Error {
                            message: format!("滤镜已暂停：{err}\n已回退到原图，按 F7 修改方案。"),
                        },
                    );
                    fallback_toast = true;
                } else {
                    fatal_err = Some(err);
                }
            }
            if gl.renderer.gpu_failed {
                gl.renderer.gpu_failed = false;
                had_gpu_fail = true;
            }
        }

        if let Some(err) = fatal_err {
            eprintln!("Sumi: fatal renderer error: {err}");
            emit_ipc(self.spec.ipc, &ViewerEvent::Error { message: err });
            self.finish(event_loop);
            return;
        }
        if fallback_toast {
            self.show_toast("滤镜已暂停并回退到原图 · 按 F7 修改");
        }
        if had_gpu_fail {
            if let Some(ref mut s) = self.src {
                s.dma_possible = false;
            }
            self.frame.clear();
        }

        let mut close_reason: Option<String> = None;
        let mut need_redraw = false;
        let mut waiting_toast = false;
        let mut exited_empty = false;
        let mut stage_transition: Option<(WindowRole, u32, u32)> = None;

        if let Some(ref mut s) = self.src {
            let mut force = had_gpu_fail || now >= self.next_housekeeping;
            if force {
                self.next_housekeeping = now + Duration::from_secs(1);
            }
            if s.nested && now >= self.next_scan {
                let scan_interval = if s.win != 0 && self.last_client_role == Some(WindowRole::Game)
                {
                    Duration::from_millis(1000)
                } else {
                    Duration::from_millis(150)
                };
                self.next_scan = now + scan_interval;
                if s.headless
                    && s.select_client_with_target(
                        self.virtual_target,
                        self.spec.launcher_size_ratio,
                    )
                {
                    force = true;
                    self.frame.clear();
                    self.shared = None;
                    need_redraw = true;
                }
                if self.spec.auto_skip_launcher && !self.virtual_target.is_empty() {
                    if let Some(meta) = s.inspect_active_client(
                        self.virtual_target,
                        self.spec.launcher_size_ratio,
                    ) {
                        let effective_role = match self.stage_override {
                            StageOverride::ForceGame => WindowRole::Game,
                            StageOverride::ForceLauncher => WindowRole::Launcher,
                            StageOverride::Auto => meta.role,
                        };
                        if self.last_client_role != Some(effective_role)
                            || (effective_role == WindowRole::Launcher
                                && self.last_client_window != meta.window)
                        {
                            self.last_client_role = Some(effective_role);
                            self.last_client_window = meta.window;
                            stage_transition = Some((effective_role, meta.width, meta.height));
                        }
                    }
                }
            }
            if s.nested && force {
                let mapped = if s.headless {
                    s.win != 0
                } else {
                    s.has_mapped_client()
                };
                if mapped {
                    self.empty_since = None;
                } else {
                    let start = *self.empty_since.get_or_insert(now);
                    let elapsed = now.duration_since(start);
                    let grace = if self.had_image {
                        Duration::from_secs(3)
                    } else {
                        Duration::from_secs(5)
                    };
                    if elapsed > grace && !s.is_game_running() {
                        exited_empty = true;
                    } else if elapsed > Duration::from_secs(4) {
                        waiting_toast = true;
                    }
                }
            }

            if !exited_empty {
                let result = s.grab(&mut self.frame, force, &mut self.shared);
                let read = matches!(result, GrabResult::Updated | GrabResult::Unchanged);
                let updated = matches!(result, GrabResult::Updated)
                    && !match (&mut self.gl_state, &self.shared) {
                        (Some(gl), Some(gpu)) => {
                            let size = gl.window.inner_size();
                            unsafe { gl.renderer.duplicate_dma(gpu, Size2D::new(size.width, size.height)) }
                        }
                        _ => false,
                    };
                if let GrabResult::Closed(reason) = result {
                    close_reason = Some(reason);
                }
                let ready = s.win != 0 && !s.size.is_empty()
                    && (self.shared.is_some() || !self.frame.size().is_empty());
                if !ready || close_reason.is_some() {
                    self.pacing.clear_source();
                }
                let refresh = self.pacing.refresh_due(now);
                self.pacing.observed(now, read, updated, updated || refresh);
                if updated {
                    self.stats.captured(Instant::now());
                    self.had_image = true;
                } else if refresh {
                    self.stats.forced_refresh();
                }
                if updated || refresh {
                    if let Some(ref mut gl) = self.gl_state {
                        gl.renderer.mark_dirty();
                    }
                    need_redraw = true;
                }
            }
        }

        if let Some((role, cw, ch)) = stage_transition {
            self.apply_stage_role(role, cw, ch);
            need_redraw = true;
        }
        if exited_empty {
            let code = self.src.as_ref().and_then(|s| s.last_exit_code).unwrap_or(0);
            eprintln!(
                "Sumi: virtual display closing (had_image={}, exit_code={code})",
                self.had_image
            );
            if !self.had_image {
                emit_ipc(
                    self.spec.ipc,
                    &ViewerEvent::Error {
                        message: format!(
                            "游戏进程已退出（返回 {code}），虚拟显示器上没有可见窗口。"
                        ),
                    },
                );
            }
            self.finish(event_loop);
            return;
        }
        if waiting_toast {
            self.show_toast("等待虚拟显示器中的游戏窗口  ·  F12 返回");
        }
        if let Some(reason) = close_reason {
            eprintln!("Sumi: capture closed: {reason}");
            self.show_toast(reason);
            self.closing_at = Some(now + Duration::from_millis(700));
        }
        if need_redraw {
            if let Some(ref gl) = self.gl_state {
                gl.window.request_redraw();
            }
        }
    }

    fn apply_stage_role(&mut self, role: WindowRole, cw: u32, ch: u32) {
        eprintln!("Sumi: stage -> {:?} ({cw}×{ch})", role);
        let is_launcher = role == WindowRole::Launcher;
        self.in_launcher_mode = is_launcher;
        if let Some(ref mut gl) = self.gl_state {
            gl.renderer.bypass_chain = is_launcher;
            gl.renderer.reset_chain();
            if is_launcher {
                gl.window.set_fullscreen(None);
                let target_w = (cw as f64).clamp(720.0, 1120.0);
                let target_h = (ch as f64).clamp(460.0, 720.0);
                let _ = gl.window.request_inner_size(LogicalSize::new(target_w, target_h));
                gl.window.set_title("Sumi - Launcher");
            } else {
                gl.window.set_title(
                    if self.src.as_ref().map(|s| s.headless).unwrap_or(false) {
                        "Sumi - Virtual Display"
                    } else {
                        "Sumi"
                    },
                );
                if self.spec.fullscreen {
                    gl.window
                        .set_fullscreen(Some(Fullscreen::Borderless(None)));
                }
            }
            gl.window.request_redraw();
        }
        if is_launcher {
            self.show_toast(format!(
                "启动器直通（{cw}×{ch}）  ·  进入游戏后自动全屏缩放  ·  F9 强制切换"
            ));
        } else {
            let pname = self
                .profiles
                .get(self.selected)
                .map(|p| p.name.as_str())
                .unwrap_or("默认方案");
            self.show_toast(format!("已识别游戏本体（{cw}×{ch}）  ·  已启用「{pname}」"));
        }
    }

    fn handle_hotkey(&mut self, code: KeyCode, event_loop: &ActiveEventLoop) -> bool {
        if code != KeyCode::F1 {
            if let Some(gl) = &mut self.gl_state {
                gl.renderer.close_help();
            }
        }
        match code {
            KeyCode::F1 => {
                self.toast_until = None;
                if let Some(gl) = &mut self.gl_state {
                    gl.renderer.toggle_help();
                    gl.window.request_redraw();
                }
                true
            }
            KeyCode::F2 => {
                self.compare = !self.compare;
                if let Some(ref mut gl) = self.gl_state {
                    gl.renderer.split = if self.compare { 0.5 } else { 0.0 };
                    gl.window.request_redraw();
                }
                self.show_toast(if self.compare {
                    "左侧原图    |    右侧滤镜    ·    F2 恢复点击"
                } else {
                    "已恢复游戏操作"
                });
                true
            }
            KeyCode::F3 => {
                let next = (self.selected + 1) % self.profiles.len().max(1);
                self.use_profile(next);
                true
            }
            KeyCode::F4 | KeyCode::F5 => {
                let delta = if code == KeyCode::F4 { -5 } else { 5 };
                self.strength = (self.strength + delta).clamp(0, 100);
                if let Some(ref mut gl) = self.gl_state {
                    gl.renderer.set_strength(self.strength);
                    gl.window.request_redraw();
                }
                self.show_toast(format!("滤镜强度    {}%", self.strength));
                true
            }
            KeyCode::F6 => {
                if let Err(err) = self.save_screenshot() {
                    self.show_toast(format!("截图失败  {err}"));
                }
                true
            }
            KeyCode::F7 => {
                if self.spec.ipc {
                    self.paused_for_editor = true;
                    if let Some(ref mut s) = self.src {
                        s.release();
                    }
                    let src_sz = self.source_size();
                    let src_sz = if src_sz.is_empty() {
                        Size2D::new(1280, 720)
                    } else {
                        src_sz
                    };
                    let vp = self
                        .gl_state
                        .as_ref()
                        .map(|g| {
                            let sz = g.window.inner_size();
                            Size2D::new(sz.width, sz.height)
                        })
                        .unwrap_or(Size2D::new(1920, 1080));
                    if let Some(profile) = self.profiles.get(self.selected).cloned() {
                        emit_ipc(
                            true,
                            &ViewerEvent::OpenEditor {
                                profile_index: self.selected,
                                profile,
                                source_size: src_sz,
                                viewport_size: vp,
                            },
                        );
                    }
                    self.show_toast("已在主窗口打开滤镜编排器 · 保存后即时生效");
                } else {
                    self.show_toast("独立 CLI 模式请在 Sumi 主界面编辑方案");
                }
                true
            }
            KeyCode::F8 => {
                if self.shift_down && self.show_hud {
                    self.hud_corner = match self.hud_corner {
                        HudCorner::TopRight => HudCorner::TopLeft,
                        HudCorner::TopLeft => HudCorner::BottomLeft,
                        HudCorner::BottomLeft => HudCorner::BottomRight,
                        HudCorner::BottomRight => HudCorner::TopRight,
                    };
                    if let Some(ref gl) = self.gl_state {
                        gl.window.request_redraw();
                    }
                    self.show_toast("已切换帧率监控位置（Shift+F8）");
                } else {
                    self.show_hud = !self.show_hud;
                    self.hud_at = Instant::now() - Duration::from_secs(1);
                    if let Some(ref gl) = self.gl_state {
                        gl.window.request_redraw();
                    }
                }
                true
            }
            KeyCode::F9 => {
                let next_role = if self.in_launcher_mode {
                    self.stage_override = StageOverride::ForceGame;
                    WindowRole::Game
                } else {
                    self.stage_override = StageOverride::ForceLauncher;
                    WindowRole::Launcher
                };
                self.last_client_role = Some(next_role);
                let sz = self.source_size();
                self.apply_stage_role(next_role, sz.width.max(1), sz.height.max(1));
                true
            }
            KeyCode::F11 => {
                if let Some(ref gl) = self.gl_state {
                    if gl.window.fullscreen().is_some() {
                        gl.window.set_fullscreen(None);
                    } else {
                        gl.window
                            .set_fullscreen(Some(Fullscreen::Borderless(None)));
                    }
                }
                true
            }
            KeyCode::F12 => {
                self.finish(event_loop);
                true
            }
            _ => false,
        }
    }

    fn save_screenshot(&mut self) -> Result<(), String> {
        let gl = self.gl_state.as_ref().ok_or("渲染窗口尚未就绪")?;
        if self.source_size().is_empty()
            || self.src.as_ref().is_some_and(|s| s.win == 0 || s.size.is_empty())
        {
            return Err("暂无游戏画面".into());
        }
        let template = &self.spec.screenshot_template;
        let (mut process, mut title) = self.src.as_ref().map(|s| {
            let w = if s.nested && self.last_client_window != 0 {
                self.last_client_window
            } else {
                s.win
            };
            s.screenshot_names(w, template.contains("%WT"))
        }).unwrap_or_default();
        let path = match &self.spec.source {
            ViewerSource::Image { path } => Some(path),
            ViewerSource::Virtual { args, .. } => args.iter()
                .find(|arg| arg.to_ascii_lowercase().ends_with(".exe")).or(args.first()),
            ViewerSource::Window { .. } => None,
        };
        if process.is_empty() {
            if let Some(path) = path {
                process = path.rsplit(['/', '\\']).next().unwrap_or_default().to_owned();
            }
        }
        if title.is_empty() {
            title.clone_from(&process);
        }
        self.screenshots.take(&gl.renderer, &self.spec.screenshots_dir, template, &process, &title)
    }

    fn finish(&mut self, event_loop: &ActiveEventLoop) {
        self.persist_selection();
        if let Some(mut gl) = self.gl_state.take() {
            unsafe {
                let _ = gl.context.make_current(&gl.surface);
                while let Some(result) = self.screenshots.poll(&gl.renderer, true) {
                    if let Err(err) = result {
                        eprintln!("Sumi: 截图失败  {err}");
                    }
                }
                gl.renderer.cleanup();
                let _ = gl.context.make_not_current_in_place();
            }
        }
        self.src = None;
        emit_ipc(
            self.spec.ipc,
            &ViewerEvent::Closed {
                selected: self.selected,
                strength: self.strength,
            },
        );
        event_loop.exit();
    }
}

fn keycode_to_x11_keysym(code: KeyCode) -> Option<u64> {
    use KeyCode::*;
    let sym = match code {
        KeyA => 0x0061,
        KeyB => 0x0062,
        KeyC => 0x0063,
        KeyD => 0x0064,
        KeyE => 0x0065,
        KeyF => 0x0066,
        KeyG => 0x0067,
        KeyH => 0x0068,
        KeyI => 0x0069,
        KeyJ => 0x006a,
        KeyK => 0x006b,
        KeyL => 0x006c,
        KeyM => 0x006d,
        KeyN => 0x006e,
        KeyO => 0x006f,
        KeyP => 0x0070,
        KeyQ => 0x0071,
        KeyR => 0x0072,
        KeyS => 0x0073,
        KeyT => 0x0074,
        KeyU => 0x0075,
        KeyV => 0x0076,
        KeyW => 0x0077,
        KeyX => 0x0078,
        KeyY => 0x0079,
        KeyZ => 0x007a,
        Digit0 => 0x0030,
        Digit1 => 0x0031,
        Digit2 => 0x0032,
        Digit3 => 0x0033,
        Digit4 => 0x0034,
        Digit5 => 0x0035,
        Digit6 => 0x0036,
        Digit7 => 0x0037,
        Digit8 => 0x0038,
        Digit9 => 0x0039,
        Enter => 0xff0d,
        Escape => 0xff1b,
        Backspace => 0xff08,
        Tab => 0xff09,
        Space => 0x0020,
        ShiftLeft => 0xffe1,
        ShiftRight => 0xffe2,
        ControlLeft => 0xffe3,
        ControlRight => 0xffe4,
        AltLeft => 0xffe9,
        AltRight => 0xffea,
        ArrowLeft => 0xff51,
        ArrowUp => 0xff52,
        ArrowRight => 0xff53,
        ArrowDown => 0xff54,
        PageUp => 0xff55,
        PageDown => 0xff56,
        Home => 0xff50,
        End => 0xff57,
        Insert => 0xff63,
        Delete => 0xffff,
        _ => return None,
    };
    Some(sym)
}

impl ApplicationHandler for ViewerApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gl_state.is_some() {
            return;
        }
        let title = if self.src.as_ref().map(|s| s.headless).unwrap_or(false) {
            "Sumi - Virtual Display"
        } else {
            "Sumi"
        };
        let mut attrs = WindowAttributes::default()
            .with_title(if self.in_launcher_mode {
                "Sumi - Launcher"
            } else {
                title
            })
            .with_inner_size(LogicalSize::new(
                if self.in_launcher_mode { 960.0 } else { 1100.0 },
                if self.in_launcher_mode { 620.0 } else { 680.0 },
            ));
        if self.spec.fullscreen && !self.in_launcher_mode {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }

        let template = ConfigTemplateBuilder::new().with_api(Api::OPENGL);
        // DMA-BUF import requires a current EGL display. On X11 glutin otherwise
        // picks GLX first and forces every frame through the CPU fallback.
        let mut display_builder = DisplayBuilder::new().with_window_attributes(Some(attrs));
        if self.src.as_ref().is_some_and(|source| source.dma_possible) {
            display_builder = display_builder.with_preference(ApiPreference::PreferEgl);
        }
        let built = display_builder.build(event_loop, template, |configs| {
            configs
                .reduce(|accum, config| {
                    let accum_gl = accum.api().contains(Api::OPENGL);
                    let cfg_gl = config.api().contains(Api::OPENGL);
                    if cfg_gl && !accum_gl {
                        return config;
                    }
                    if accum_gl && !cfg_gl {
                        return accum;
                    }
                    if config.num_samples() < accum.num_samples() {
                        config
                    } else {
                        accum
                    }
                })
                .expect("no OpenGL config available")
        });

        let (window, gl_config) = match built {
            Ok((Some(w), c)) => (w, c),
            Ok((None, _)) => {
                self.startup_error = Some("无法创建 OpenGL 窗口".into());
                eprintln!("Sumi: failed to create OpenGL window (None)");
                event_loop.exit();
                return;
            }
            Err(e) => {
                self.startup_error = Some(format!("无法创建 OpenGL 窗口: {e}"));
                eprintln!("Sumi: failed to create OpenGL window: {e}");
                event_loop.exit();
                return;
            }
        };

        // Re-install our X11 non-fatal error handler in case winit/glutin replaced it
        if let Some(ref s) = self.src {
            s.ensure_error_handler();
        }

        let raw_window_handle = window.window_handle().ok().map(|h| h.as_raw());
        let gl_display = gl_config.display();
        let context_attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
            .with_profile(GlProfile::Core)
            .build(raw_window_handle);
        let fallback_attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::OpenGl(None))
            .build(raw_window_handle);

        let not_current = match unsafe { gl_display.create_context(&gl_config, &context_attrs) }
            .or_else(|_| unsafe { gl_display.create_context(&gl_config, &fallback_attrs) })
        {
            Ok(c) => c,
            Err(e) => {
                self.startup_error = Some(format!("无法创建桌面 OpenGL 3.3 上下文: {e}"));
                eprintln!("Sumi: failed to create OpenGL 3.3 context: {e}");
                event_loop.exit();
                return;
            }
        };

        let size = window.inner_size();
        let sw = NonZeroU32::new(size.width.max(1)).unwrap();
        let sh = NonZeroU32::new(size.height.max(1)).unwrap();
        let Some(rwh) = raw_window_handle else {
            self.startup_error = Some("无法获取原生窗口句柄".into());
            eprintln!("Sumi: missing raw window handle");
            event_loop.exit();
            return;
        };
        let surface_attrs =
            SurfaceAttributesBuilder::<WindowSurface>::new().build(rwh, sw, sh);
        let surface = match unsafe { gl_display.create_window_surface(&gl_config, &surface_attrs) }
        {
            Ok(s) => s,
            Err(e) => {
                self.startup_error = Some(format!("无法创建 OpenGL Surface: {e}"));
                eprintln!("Sumi: failed to create OpenGL surface: {e}");
                event_loop.exit();
                return;
            }
        };
        let context = match not_current.make_current(&surface) {
            Ok(c) => c,
            Err(e) => {
                self.startup_error = Some(format!("无法激活 OpenGL 上下文: {e}"));
                eprintln!("Sumi: failed to make OpenGL context current: {e}");
                event_loop.exit();
                return;
            }
        };
        let _ = surface.set_swap_interval(&context, SwapInterval::DontWait);

        let gl = unsafe {
            glow::Context::from_loader_function(|sym| {
                if let Ok(cstr) = CString::new(sym) {
                    gl_display.get_proc_address(cstr.as_c_str())
                } else {
                    std::ptr::null()
                }
            })
        };
        unsafe {
            eprintln!(
                "Sumi: OpenGL {} · {}",
                gl.get_parameter_string(glow::VERSION),
                gl.get_parameter_string(glow::RENDERER)
            );
        }

        let mut renderer = match unsafe { Renderer::new(gl) } {
            Ok(r) => r,
            Err(e) => {
                self.startup_error = Some(e);
                event_loop.exit();
                return;
            }
        };
        if let Some(p) = self.profiles.get(self.selected) {
            renderer.chain = p.steps.clone();
        }
        renderer.set_strength(self.strength);
        renderer.bypass_chain = self.in_launcher_mode;
        renderer.reset_chain();

        if size.width > 0 && size.height > 0 {
            surface.resize(
                &context,
                NonZeroU32::new(size.width).unwrap(),
                NonZeroU32::new(size.height).unwrap(),
            );
        }

        self.pacing.monitor_changed(
            window.current_monitor().and_then(|m| m.refresh_rate_millihertz()),
        );
        self.gl_state = Some(GlState {
            window,
            surface,
            context,
            renderer,
        });

        emit_ipc(self.spec.ipc, &ViewerEvent::Started);

        let welcome = if self.in_launcher_mode {
            "等待启动器或游戏窗口  ·  启动器自动原样直通  ·  F9 手动切换缩放".into()
        } else if let Some(p) = self.profiles.get(self.selected) {
            format!("{}  ·  F1 查看快捷键", p.name)
        } else {
            "F1 查看快捷键".into()
        };
        self.show_toast(welcome);
        if let Some(pending) = self.pending_toast.take() {
            self.show_toast(pending);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.tick(event_loop);
        let now = Instant::now();
        let wake_at = if self.src.is_some() && !self.paused_for_editor && self.closing_at.is_none() {
            self.pacing.next().min(now + Duration::from_millis(16))
        } else {
            now + Duration::from_millis(33)
        };
        event_loop.set_control_flow(ControlFlow::WaitUntil(wake_at));
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if matches!(&event, WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. }
            | WindowEvent::CursorMoved { .. } | WindowEvent::MouseWheel { .. }) {
            self.pacing.input(Instant::now());
        }
        match event {
            WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(gl) = &self.gl_state {
                    self.pacing.monitor_changed(
                        gl.window.current_monitor().and_then(|m| m.refresh_rate_millihertz()),
                    );
                }
            }
            WindowEvent::CloseRequested => {
                self.finish(event_loop);
            }
            WindowEvent::Resized(new_size) => {
                if let Some(ref mut gl) = self.gl_state {
                    if let (Some(w), Some(h)) =
                        (NonZeroU32::new(new_size.width), NonZeroU32::new(new_size.height))
                    {
                        gl.surface.resize(&gl.context, w, h);
                        gl.window.request_redraw();
                    }
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.shift_down = modifiers.state().shift_key();
                self.alt_down = modifiers.state().alt_key();
            }
            WindowEvent::Focused(false) => {
                self.shift_down = false;
                self.alt_down = false;
                self.screenshot_key_down = false;
                if let Some(ref mut s) = self.src {
                    s.release();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if !self.map_point(position.x, position.y) {
                    return;
                }
                if self.compare {
                    let src_w = self.source_size().width.max(1) as f32;
                    let split = (self.last_mapped.0 as f32 / src_w).clamp(0.001, 0.999);
                    if let Some(ref mut gl) = self.gl_state {
                        gl.renderer.split = split;
                        gl.window.request_redraw();
                    }
                } else if let Some(ref mut s) = self.src {
                    s.mouse(self.last_mapped, 0, false);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let b = match button {
                    MouseButton::Left => 1,
                    MouseButton::Middle => 2,
                    MouseButton::Right => 3,
                    _ => 0,
                };
                if b == 0 {
                    return;
                }
                let down = state == ElementState::Pressed;
                if let Some(ref mut s) = self.src {
                    let allow = if down {
                        !self.compare
                    } else {
                        s.buttons.contains(&b)
                    };
                    if allow {
                        s.mouse(self.last_mapped, b, down);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if self.compare || self.src.is_none() {
                    return;
                }
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 120.0,
                    MouseScrollDelta::PixelDelta(pos) => pos.y as f32,
                };
                self.wheel_accum += dy;
                while self.wheel_accum.abs() >= 120.0 {
                    let b = if self.wheel_accum > 0.0 { 4 } else { 5 };
                    if let Some(ref mut s) = self.src {
                        s.mouse(self.last_mapped, b, true);
                        s.mouse(self.last_mapped, b, false);
                    }
                    self.wheel_accum += if self.wheel_accum > 0.0 { -120.0 } else { 120.0 };
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let down = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = event.physical_key {
                    // XWayland can deliver physical modifier keys without a
                    // ModifiersChanged event (e.g. input forwarded via XTest).
                    match code {
                        KeyCode::ShiftLeft | KeyCode::ShiftRight => self.shift_down = down,
                        KeyCode::AltLeft | KeyCode::AltRight => self.alt_down = down,
                        _ => {}
                    }
                    if code == KeyCode::KeyS {
                        if down && !event.repeat && self.alt_down && self.shift_down {
                            self.screenshot_key_down = true;
                            self.handle_hotkey(KeyCode::F6, event_loop);
                            return;
                        }
                        if self.screenshot_key_down {
                            self.screenshot_key_down = down;
                            return;
                        }
                    }
                    let is_hotkey = matches!(
                        code,
                        KeyCode::F1
                            | KeyCode::F2
                            | KeyCode::F3
                            | KeyCode::F4
                            | KeyCode::F5
                            | KeyCode::F6
                            | KeyCode::F7
                            | KeyCode::F8
                            | KeyCode::F9
                            | KeyCode::F11
                            | KeyCode::F12
                    );
                    if is_hotkey {
                        if down && !event.repeat {
                            self.handle_hotkey(code, event_loop);
                        }
                        return;
                    }
                    if !event.repeat {
                        if let Some(ref mut s) = self.src {
                            let mut x11_code = 0u32;
                            if let Some(sym) = keycode_to_x11_keysym(code) {
                                unsafe {
                                    x11_code = XKeysymToKeycode(s.display, sym) as u32;
                                }
                            }
                            if x11_code == 0 {
                                if let Some(sc) = event.physical_key.to_scancode() {
                                    x11_code = sc + 8;
                                }
                            }
                            if x11_code != 0 {
                                s.key(x11_code, down);
                            }
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let alpha = self.toast_alpha();
                let show_hud = self.show_hud;
                let hud_corner = self.hud_corner;
                if let Some(ref mut gl) = self.gl_state {
                    let sz = gl.window.inner_size();
                    let canvas = Size2D::new(sz.width, sz.height);
                    gl.renderer.osd_scale = (gl.window.scale_factor() as f32).clamp(1.0, 3.0);
                    let prev_rendered = gl.renderer.rendered;
                    let t0 = Instant::now();
                    unsafe {
                        // Context is already current on this thread from resumed() —
                        // avoiding redundant eglMakeCurrent prevents per-frame NVIDIA flushes.
                        gl.renderer.paint(
                            canvas,
                            &self.frame,
                            &mut self.shared,
                            alpha,
                            show_hud,
                            hud_corner,
                        );
                    }
                    if gl.renderer.error.is_some() || gl.renderer.gpu_failed {
                        return;
                    }
                    if let Err(err) = gl.surface.swap_buffers(&gl.context) {
                        let message = format!("无法提交渲染画面：{err}");
                        eprintln!("Sumi: {message}");
                        emit_ipc(self.spec.ipc, &ViewerEvent::Error { message });
                        self.finish(event_loop);
                        return;
                    }
                    let done = Instant::now();
                    self.stats
                        .swapped(done, gl.renderer.rendered != prev_rendered, done - t0);
                }
            }
            _ => {}
        }
    }
}

pub fn run_viewer(spec: ViewerLaunchSpec) -> Result<(), String> {
    let ipc_rx = if spec.ipc {
        let (tx, rx) = mpsc::channel::<ViewerCommand>();
        std::thread::spawn(move || {
            let stdin = std::io::stdin();
            for line in stdin.lock().lines().map_while(Result::ok) {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(cmd) = serde_json::from_str::<ViewerCommand>(trimmed) {
                    if tx.send(cmd).is_err() {
                        break;
                    }
                }
            }
        });
        Some(rx)
    } else {
        None
    };

    let mut app = ViewerApp::new(spec, ipc_rx)?;
    let event_loop = EventLoop::new().map_err(|e| format!("无法初始化事件循环: {e}"))?;
    event_loop
        .run_app(&mut app)
        .map_err(|e| format!("渲染窗口错误: {e}"))?;

    if let Some(err) = app.startup_error {
        emit_ipc(app.spec.ipc, &ViewerEvent::Error { message: err.clone() });
        return Err(err);
    }
    Ok(())
}
