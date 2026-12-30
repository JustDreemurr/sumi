use crate::chain::Size2D;
use crate::gpu::{GpuFrame, SharedFrame};
use crate::x11_ffi::*;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::{CStr, CString};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::FromRawFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicI32, AtomicPtr, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::TempDir;

static SOURCE_DISPLAY: AtomicPtr<Display> = AtomicPtr::new(std::ptr::null_mut());
static LAST_ERROR: AtomicI32 = AtomicI32::new(0);
static mut PREVIOUS_HANDLER: XErrorHandler = None;

unsafe extern "C" fn handle_error(d: *mut Display, e: *mut XErrorEvent) -> std::ffi::c_int {
    if d == SOURCE_DISPLAY.load(Ordering::SeqCst) {
        LAST_ERROR.store((*e).error_code as i32, Ordering::SeqCst);
        return 0;
    }
    if let Some(prev) = PREVIOUS_HANDLER {
        return prev(d, e);
    }
    0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRole {
    Launcher,
    Game,
}

#[derive(Debug, Clone)]
pub struct ActiveClientMeta {
    pub window: Window,
    pub width: u32,
    pub height: u32,
    pub is_dialog: bool,
    pub process_name: String,
    pub role: WindowRole,
}

pub fn classify_window_role(
    win_size: Size2D,
    target_size: Size2D,
    ratio_pct: u32,
    is_dialog: bool,
    process_name: &str,
) -> WindowRole {
    if win_size.is_empty() {
        return WindowRole::Launcher;
    }
    if is_dialog {
        return WindowRole::Launcher;
    }

    let lower = process_name.to_ascii_lowercase();
    let looks_like_launcher_proc = [
        "launcher",
        "config",
        "setting",
        "setup",
        "updater",
        "patcher",
        "crash",
        "envset",
    ]
    .iter()
    .any(|kw| lower.contains(kw));

    if !target_size.is_empty() {
        let pct = ratio_pct.clamp(30, 100) as u64;
        let min_w = ((target_size.width as u64) * pct / 100).max(1) as u32;
        let min_h = ((target_size.height as u64) * pct / 100).max(1) as u32;
        if win_size.width < min_w || win_size.height < min_h {
            return WindowRole::Launcher;
        }
        // If window completely fills target screen (e.g. 1920x1080), treat as Game even if launched via wrapper
        if win_size.width >= target_size.width.saturating_sub(8)
            && win_size.height >= target_size.height.saturating_sub(8)
        {
            return WindowRole::Game;
        }
    }

    if looks_like_launcher_proc {
        return WindowRole::Launcher;
    }

    WindowRole::Game
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: u64,
    pub title: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Default)]
pub struct CpuFrame {
    pub width: u32,
    pub height: u32,
    /// BGRA8 packed (4 bytes per pixel, matching X11 ZPixmap LSBFirst)
    pub bgra: Vec<u8>,
}

impl CpuFrame {
    pub fn size(&self) -> Size2D {
        Size2D::new(self.width, self.height)
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0 || self.bgra.is_empty()
    }

    pub fn clear(&mut self) {
        self.width = 0;
        self.height = 0;
        self.bgra.clear();
    }

    pub fn from_image_path(path: &Path) -> Result<Self, String> {
        let img = image::open(path).map_err(|e| format!("无法读取图片: {e}"))?;
        let rgba = img.to_rgba8();
        let (width, height) = rgba.dimensions();
        let mut bgra = Vec::with_capacity((width * height * 4) as usize);
        for px in rgba.pixels() {
            bgra.push(px[2]);
            bgra.push(px[1]);
            bgra.push(px[0]);
            bgra.push(255);
        }
        Ok(Self {
            width,
            height,
            bgra,
        })
    }
}

struct ShmCapture {
    img: *mut XImage,
    // XShmCreateImage retains this address in XImage::obdata until XDestroyImage.
    // Moving the capture into Source must not move the segment descriptor.
    info: Box<XShmSegmentInfo>,
    width: u32,
    height: u32,
    depth: u32,
}

impl ShmCapture {
    unsafe fn create(
        display: *mut Display,
        visual: *mut Visual,
        width: u32,
        height: u32,
        depth: u32,
    ) -> Option<Self> {
        let mut info = Box::new(XShmSegmentInfo {
            shmseg: 0,
            shmid: -1,
            shmaddr: std::ptr::null_mut(),
            read_only: False,
        });
        let img = XShmCreateImage(
            display,
            visual,
            depth,
            ZPixmap,
            std::ptr::null_mut(),
            info.as_mut(),
            width,
            height,
        );
        if img.is_null() {
            return None;
        }
        let bytes = ((*img).bytes_per_line as usize).saturating_mul((*img).height as usize);
        if bytes == 0 {
            destroy_ximage(img);
            return None;
        }
        let shmid = libc::shmget(libc::IPC_PRIVATE, bytes, libc::IPC_CREAT | 0o600);
        if shmid < 0 {
            destroy_ximage(img);
            return None;
        }
        let addr = libc::shmat(shmid, std::ptr::null(), 0);
        if addr == (-1isize) as *mut libc::c_void {
            libc::shmctl(shmid, libc::IPC_RMID, std::ptr::null_mut());
            destroy_ximage(img);
            return None;
        }
        info.shmid = shmid;
        info.shmaddr = addr as *mut std::ffi::c_char;
        (*img).data = info.shmaddr;

        LAST_ERROR.store(0, Ordering::SeqCst);
        let attached = XShmAttach(display, info.as_mut());
        XSync(display, False);
        // Mark segment for automatic deletion once detached or process exits
        libc::shmctl(shmid, libc::IPC_RMID, std::ptr::null_mut());

        if attached == 0 || LAST_ERROR.load(Ordering::SeqCst) != 0 {
            libc::shmdt(addr);
            (*img).data = std::ptr::null_mut();
            destroy_ximage(img);
            return None;
        }
        Some(Self {
            img,
            info,
            width,
            height,
            depth,
        })
    }

    unsafe fn destroy(mut self, display: *mut Display) {
        if !display.is_null() {
            XShmDetach(display, self.info.as_mut());
        }
        if !self.info.shmaddr.is_null() {
            libc::shmdt(self.info.shmaddr as *const libc::c_void);
            self.info.shmaddr = std::ptr::null_mut();
        }
        if !self.img.is_null() {
            (*self.img).data = std::ptr::null_mut();
            destroy_ximage(self.img);
            self.img = std::ptr::null_mut();
        }
    }
}

#[derive(Default)]
struct CachedAtoms {
    wm_transient_for: Atom,
    net_wm_window_type: Atom,
    net_wm_window_type_dialog: Atom,
    net_wm_window_type_utility: Atom,
    net_wm_window_type_splash: Atom,
    net_wm_pid: Atom,
}

pub enum GrabResult {
    /// Nothing to read yet. Keep polling for damage.
    Idle,
    /// A read completed, but the pixels are identical to the preceding frame.
    Unchanged,
    Updated,
    Closed(String),
}

pub struct Source {
    pub display: *mut Display,
    pub win: Window,
    pub root: Window,
    pub damage: Damage,
    pub pix: Pixmap,
    pub tmp: Option<TempDir>,
    pub server: Option<Child>,
    pub game: Option<Child>,
    pub nested: bool,
    pub headless: bool,
    pub redirected: bool,
    pub damage_event: i32,
    pub size: Size2D,
    pub origin: (i32, i32),
    pub state: u32,
    pub keys: HashSet<u32>,
    pub buttons: HashSet<u32>,
    pub dma_possible: bool,
    pub shm_possible: bool,
    shm: Option<ShmCapture>,
    attr_valid: bool,
    win_depth: i32,
    win_border: i32,
    win_visual: *mut Visual,
    atoms: CachedAtoms,
    logged_backend: bool,
    pub error: String,
    pub last_exit_code: Option<i32>,
}

impl Default for Source {
    fn default() -> Self {
        Self {
            display: std::ptr::null_mut(),
            win: 0,
            root: 0,
            damage: 0,
            pix: 0,
            tmp: None,
            server: None,
            game: None,
            nested: false,
            headless: false,
            redirected: false,
            damage_event: 0,
            size: Size2D::new(0, 0),
            origin: (0, 0),
            state: 0,
            keys: HashSet::new(),
            buttons: HashSet::new(),
            dma_possible: std::env::var_os("SUMI_CPU_CAPTURE").is_none(),
            shm_possible: true,
            shm: None,
            attr_valid: false,
            win_depth: 24,
            win_border: 0,
            win_visual: std::ptr::null_mut(),
            atoms: CachedAtoms::default(),
            logged_backend: false,
            error: String::new(),
            last_exit_code: None,
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        self.release();
        unsafe {
            if !self.display.is_null() {
                if let Some(shm) = self.shm.take() {
                    shm.destroy(self.display);
                }
                if self.damage != 0 {
                    XDamageDestroy(self.display, self.damage);
                }
                if self.pix != 0 {
                    XFreePixmap(self.display, self.pix);
                }
                if self.redirected && self.win != 0 {
                    XCompositeUnredirectWindow(
                        self.display,
                        self.win,
                        CompositeRedirectAutomatic,
                    );
                }
                XCloseDisplay(self.display);
                if SOURCE_DISPLAY.load(Ordering::SeqCst) == self.display {
                    SOURCE_DISPLAY.store(std::ptr::null_mut(), Ordering::SeqCst);
                    XSetErrorHandler(PREVIOUS_HANDLER);
                }
                self.display = std::ptr::null_mut();
            }
        }
        for child_opt in [&mut self.game, &mut self.server] {
            if let Some(child) = child_opt.as_mut() {
                terminate_child(child);
            }
        }
    }
}

fn terminate_child(child: &mut Child) {
    if let Ok(Some(_)) = child.try_wait() {
        return;
    }
    unsafe {
        libc::kill(child.id() as libc::pid_t, libc::SIGTERM);
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1000) {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let _ = child.kill();
    let _ = child.wait();
}

impl Source {
    pub fn open(&mut self, name: Option<&str>) -> bool {
        let c_name = name.and_then(|s| CString::new(s).ok());
        let ptr = c_name
            .as_ref()
            .map(|c| c.as_ptr())
            .unwrap_or(std::ptr::null());
        unsafe {
            self.display = XOpenDisplay(ptr);
            if self.display.is_null() {
                self.error = "无法连接 X11。请启用 XWayland，或使用独立启动。".into();
                return false;
            }
            SOURCE_DISPLAY.store(self.display, Ordering::SeqCst);
            PREVIOUS_HANDLER = XSetErrorHandler(Some(handle_error));
            self.root = XDefaultRootWindow(self.display);
            self.shm_possible = XShmQueryExtension(self.display) != 0;
            self.atoms = CachedAtoms {
                wm_transient_for: XInternAtom(self.display, c"WM_TRANSIENT_FOR".as_ptr(), False),
                net_wm_window_type: XInternAtom(self.display, c"_NET_WM_WINDOW_TYPE".as_ptr(), False),
                net_wm_window_type_dialog: XInternAtom(
                    self.display,
                    c"_NET_WM_WINDOW_TYPE_DIALOG".as_ptr(),
                    False,
                ),
                net_wm_window_type_utility: XInternAtom(
                    self.display,
                    c"_NET_WM_WINDOW_TYPE_UTILITY".as_ptr(),
                    False,
                ),
                net_wm_window_type_splash: XInternAtom(
                    self.display,
                    c"_NET_WM_WINDOW_TYPE_SPLASH".as_ptr(),
                    False,
                ),
                net_wm_pid: XInternAtom(self.display, c"_NET_WM_PID".as_ptr(), False),
            };
        }
        true
    }

    pub fn backend_label(&self, gpu_active: bool) -> &'static str {
        if gpu_active {
            "DMA-BUF"
        } else if self.shm.is_some() {
            "SHM"
        } else {
            "CPU"
        }
    }

    pub fn ensure_error_handler(&self) {
        if !self.display.is_null() {
            unsafe {
                SOURCE_DISPLAY.store(self.display, Ordering::SeqCst);
                XSetErrorHandler(Some(handle_error));
            }
        }
    }

    pub fn is_game_running(&mut self) -> bool {
        if let Some(child) = self.game.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    if self.last_exit_code.is_none() {
                        eprintln!("Sumi: game process exited with status {status}");
                    }
                    self.last_exit_code = status.code().or(Some(0));
                    false
                }
                Ok(None) => true,
                Err(_) => false,
            }
        } else {
            false
        }
    }

    pub fn launch_gamescope(&mut self, resolution: &str, fps: u32) -> bool {
        let mut parts = resolution.split('x');
        let (Some(w_str), Some(h_str)) = (parts.next(), parts.next()) else {
            self.error = "分辨率格式无效".into();
            return false;
        };
        let (Ok(w_num), Ok(h_num)) = (w_str.parse::<i32>(), h_str.parse::<i32>()) else {
            self.error = "分辨率格式无效".into();
            return false;
        };
        // Gamescope starts before the viewer has a winit monitor. Pick an
        // active host mode for the virtual display, then let the viewer pace
        // against its own monitor (including after moving between outputs).
        let hz = if fps == 0 {
            Command::new("xrandr").arg("--current").output().ok()
                .filter(|out| out.status.success())
                .and_then(|out| {
                    String::from_utf8_lossy(&out.stdout)
                        .split_whitespace()
                        .filter_map(|word| word.split_once('*')?.0.parse::<f32>().ok())
                        .filter(|hz| (1.0..=1000.0).contains(hz))
                        .map(|hz| hz.round() as u32)
                        .max()
                }).unwrap_or(60)
        } else {
            fps
        }.max(60).to_string();

        let mut cmd = Command::new("gamescope");
        for key in [
            "LD_PRELOAD",
            "ENABLE_GAMESCOPE_WSI",
            "SteamAppId",
            "SteamGameId",
            "STEAM_GAME_ID",
            "STEAM_COMPAT_APP_ID",
            "MANGOHUD",
            "VK_INSTANCE_LAYERS",
        ] {
            cmd.env_remove(key);
        }
        cmd.args([
            "--backend",
            "headless",
            "-W",
            w_str,
            "-H",
            h_str,
            "-w",
            w_str,
            "-h",
            h_str,
            "-r",
            &hz,
            "-o",
            &hz,
            "--keep-alive",
            "--",
            "/usr/bin/printenv",
            "DISPLAY",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());

        unsafe {
            cmd.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(_) => {
                self.error = "无法启动 Gamescope，请检查是否已安装 gamescope。".into();
                return false;
            }
        };

        let stdout = match child.stdout.take() {
            Some(s) => s,
            None => {
                self.error = "Gamescope 标准输出不可用".into();
                return false;
            }
        };

        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                let trimmed = line.trim().to_string();
                if trimmed.starts_with(':')
                    && trimmed.len() > 1
                    && trimmed[1..].chars().all(|c| c.is_ascii_digit())
                {
                    let _ = tx.send(trimmed);
                    break;
                }
            }
        });

        let display_name = rx.recv_timeout(Duration::from_secs(8)).ok();
        self.server = Some(child);

        let Some(name) = display_name else {
            self.error =
                "Gamescope 没有返回独立显示器。请检查 Vulkan 驱动和 Gamescope 日志。".into();
            return false;
        };
        if std::env::var("DISPLAY").ok().as_deref() == Some(name.as_str()) {
            self.error = "Gamescope 返回了宿主 DISPLAY 而非独立显示器。".into();
            return false;
        }
        if !self.open(Some(&name)) {
            return false;
        }
        unsafe {
            let scr = XDefaultScreen(self.display);
            if XDisplayWidth(self.display, scr) != w_num
                || XDisplayHeight(self.display, scr) != h_num
            {
                self.error = "虚拟显示器没有使用指定的分辨率，未启动游戏".into();
                return false;
            }
            let (mut ev, mut err) = (0, 0);
            if XCompositeQueryExtension(self.display, &mut ev, &mut err) == 0 {
                self.error = "虚拟屏幕缺少 XComposite".into();
                return false;
            }
        }
        self.nested = true;
        self.headless = true;
        eprintln!("Sumi: Gamescope {name} {w_str}x{h_str} @ {hz} Hz");
        true
    }

    pub fn detach(&mut self) {
        self.release();
        unsafe {
            if !self.display.is_null() {
                if self.damage != 0 {
                    XDamageDestroy(self.display, self.damage);
                }
                if self.pix != 0 {
                    XFreePixmap(self.display, self.pix);
                }
                if self.redirected && self.win != 0 {
                    XCompositeUnredirectWindow(
                        self.display,
                        self.win,
                        CompositeRedirectAutomatic,
                    );
                }
            }
        }
        self.damage = 0;
        self.pix = 0;
        self.win = 0;
        self.size = Size2D::new(0, 0);
        self.attr_valid = false;
        self.logged_backend = false;
        if !self.display.is_null() {
            if let Some(shm) = self.shm.take() {
                unsafe { shm.destroy(self.display) };
            }
        }
        self.redirected = false;
    }

    pub fn select_client(&mut self) -> bool {
        self.select_client_with_target(Size2D::new(0, 0), 80)
    }

    pub fn select_client_with_target(&mut self, target_size: Size2D, ratio_pct: u32) -> bool {
        if self.display.is_null() {
            return false;
        }
        let Some(best) = self.pick_best_client(target_size, ratio_pct) else {
            if self.win != 0 {
                self.detach();
                return true;
            }
            return false;
        };
        if best.window == self.win {
            return false;
        }
        self.detach();
        if best.window != 0 {
            self.attach(best.window);
        }
        true
    }

    pub fn inspect_active_client(
        &self,
        target_size: Size2D,
        ratio_pct: u32,
    ) -> Option<ActiveClientMeta> {
        if self.display.is_null() {
            return None;
        }
        if self.headless && self.win != 0 {
            return self.read_client_meta(self.win, target_size, ratio_pct);
        }
        self.pick_best_client(target_size, ratio_pct)
    }

    fn read_client_meta(
        &self,
        w: Window,
        target_size: Size2D,
        ratio_pct: u32,
    ) -> Option<ActiveClientMeta> {
        unsafe {
            let mut a: XWindowAttributes = std::mem::zeroed();
            if XGetWindowAttributes(self.display, w, &mut a) == 0
                || a.c_class != InputOutput
                || a.map_state != IsViewable
                || a.width < 64
                || a.height < 48
                || (a.depth != 24 && a.depth != 32)
            {
                return None;
            }
            let is_dialog = self.is_dialog_window(w);
            let process_name = self.window_process_name(w);
            let win_size = Size2D::new(a.width as u32, a.height as u32);
            let role = classify_window_role(
                win_size,
                target_size,
                ratio_pct,
                is_dialog,
                &process_name,
            );
            Some(ActiveClientMeta {
                window: w,
                width: win_size.width,
                height: win_size.height,
                is_dialog,
                process_name,
                role,
            })
        }
    }

    fn pick_best_client(&self, target_size: Size2D, ratio_pct: u32) -> Option<ActiveClientMeta> {
        unsafe {
            let mut focused: Window = 0;
            let mut revert: i32 = 0;
            XGetInputFocus(self.display, &mut focused, &mut revert);

            let (mut rr, mut parent) = (0, 0);
            let mut children: *mut Window = std::ptr::null_mut();
            let mut count: u32 = 0;
            if XQueryTree(
                self.display,
                self.root,
                &mut rr,
                &mut parent,
                &mut children,
                &mut count,
            ) == 0
            {
                return None;
            }

            let mut best: Option<ActiveClientMeta> = None;
            let mut best_score: i64 = -1;
            for i in 0..count as usize {
                let w = *children.add(i);
                let Some(meta) = self.read_client_meta(w, target_size, ratio_pct) else {
                    continue;
                };
                let mut rank = (meta.width as i64) * (meta.height as i64);
                // Strongly prefer actual Game windows over Launcher / dialog windows
                if meta.role == WindowRole::Game {
                    rank += 1i64 << 36;
                }
                if w == focused {
                    rank += 1i64 << 32;
                }
                if rank >= best_score {
                    best_score = rank;
                    best = Some(meta);
                }
            }
            if !children.is_null() {
                XFree(children as *mut _);
            }
            best
        }
    }

    unsafe fn is_dialog_window(&self, w: Window) -> bool {
        let transient_atom = self.atoms.wm_transient_for;
        let (mut t, mut f, mut n, mut left) = (0, 0, 0, 0);
        let mut data: *mut u8 = std::ptr::null_mut();
        XGetWindowProperty(
            self.display,
            w,
            transient_atom,
            0,
            4,
            False,
            AnyPropertyType,
            &mut t,
            &mut f,
            &mut n,
            &mut left,
            &mut data,
        );
        let has_transient = !data.is_null() && n > 0;
        if !data.is_null() {
            XFree(data as *mut _);
        }
        if has_transient {
            return true;
        }

        let type_atom = self.atoms.net_wm_window_type;
        let dialog_atom = self.atoms.net_wm_window_type_dialog;
        let utility_atom = self.atoms.net_wm_window_type_utility;
        let splash_atom = self.atoms.net_wm_window_type_splash;

        let mut data2: *mut u8 = std::ptr::null_mut();
        let (mut t2, mut f2, mut n2, mut left2) = (0, 0, 0, 0);
        XGetWindowProperty(
            self.display,
            w,
            type_atom,
            0,
            16,
            False,
            AnyPropertyType,
            &mut t2,
            &mut f2,
            &mut n2,
            &mut left2,
            &mut data2,
        );
        let mut dialog = false;
        if !data2.is_null() && f2 == 32 && n2 > 0 {
            let atoms = std::slice::from_raw_parts(data2 as *const Atom, n2 as usize);
            dialog = atoms
                .iter()
                .any(|&a| a == dialog_atom || a == utility_atom || a == splash_atom);
        }
        if !data2.is_null() {
            XFree(data2 as *mut _);
        }
        dialog
    }

    pub fn screenshot_names(&self, window: Window, title_needed: bool) -> (String, String) {
        if window == 0 || self.display.is_null() {
            return (String::new(), String::new());
        }
        let process = unsafe { self.window_process_name(window) };
        let title = if title_needed {
            self.windows().into_iter().find(|w| w.id == window)
                .map(|w| w.title).unwrap_or_default()
        } else {
            String::new()
        };
        (process, title)
    }

    unsafe fn window_process_name(&self, w: Window) -> String {
        let pid_atom = self.atoms.net_wm_pid;
        let (mut t, mut f, mut n, mut left) = (0, 0, 0, 0);
        let mut data: *mut u8 = std::ptr::null_mut();
        XGetWindowProperty(
            self.display,
            w,
            pid_atom,
            0,
            4,
            False,
            AnyPropertyType,
            &mut t,
            &mut f,
            &mut n,
            &mut left,
            &mut data,
        );
        let pid = if !data.is_null() && f == 32 && n > 0 {
            Some(*(data as *const u32))
        } else {
            None
        };
        if !data.is_null() {
            XFree(data as *mut _);
        }

        if let Some(pid) = pid {
            if let Ok(bytes) = std::fs::read(format!("/proc/{pid}/cmdline")) {
                let parts: Vec<String> = bytes
                    .split(|&b| b == 0)
                    .filter(|s| !s.is_empty())
                    .map(|s| String::from_utf8_lossy(s).to_string())
                    .collect();
                // Prefer any `.exe` basename for Wine/Proton processes
                for part in &parts {
                    if part.to_ascii_lowercase().ends_with(".exe") {
                        let base = part
                            .rsplit(['/', '\\'])
                            .next()
                            .unwrap_or(part);
                        return base.to_string();
                    }
                }
                if let Some(first) = parts.first() {
                    return first.rsplit('/').next().unwrap_or(first).to_string();
                }
            }
        }
        String::new()
    }

    pub fn launch(
        &mut self,
        mut args: Vec<String>,
        resolution: &str,
        use_gamescope: bool,
        fps: u32,
        native_command: bool,
        wine_prefix: Option<&str>,
        proton_path: Option<&str>,
    ) -> bool {
        if args.is_empty() {
            self.error = "请填写游戏命令".into();
            return false;
        }
        let tmp = match TempDir::new() {
            Ok(t) => t,
            Err(e) => {
                self.error = format!("无法创建临时目录: {e}");
                return false;
            }
        };
        let auth_path = tmp.path().join("Xauthority");
        self.tmp = Some(tmp);

        if use_gamescope {
            if !self.launch_gamescope(resolution, fps) {
                return false;
            }
        } else {
            if let Err(e) = std::fs::File::create(&auth_path) {
                self.error = format!("无法创建 Xauthority: {e}");
                return false;
            }
            let mut rng = rand::thread_rng();
            let disp_num: u16 = rng.gen_range(200..30000);
            let name = format!(":{disp_num}");
            let mut cookie = [0u8; 16];
            rng.fill(&mut cookie);
            let hex: String = cookie.iter().map(|b| format!("{b:02x}")).collect();

            let mut xa = match Command::new("xauth")
                .args(["-f", &auth_path.to_string_lossy(), "source", "-"])
                .stdin(Stdio::piped())
                .spawn()
            {
                Ok(c) => c,
                Err(_) => {
                    self.error = "无法设置 X11 访问权限，请安装 xauth".into();
                    return false;
                }
            };
            if let Some(mut stdin) = xa.stdin.take() {
                let _ = writeln!(stdin, "add {name} . {hex}");
            }
            match xa.wait() {
                Ok(s) if s.success() => {}
                _ => {
                    self.error = "无法设置 X11 访问权限，请检查 xauth".into();
                    return false;
                }
            }

            let screen_spec = format!("{resolution}x24");
            let mut xvfb = Command::new("Xvfb");
            xvfb.args([
                &name,
                "-screen",
                "0",
                &screen_spec,
                "-nolisten",
                "tcp",
                "-auth",
                &auth_path.to_string_lossy(),
                "-displayfd",
                "1",
                "-noreset",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
            unsafe {
                xvfb.pre_exec(|| {
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                    Ok(())
                });
            }
            let mut child = match xvfb.spawn() {
                Ok(c) => c,
                Err(_) => {
                    self.error = "虚拟屏幕启动失败，请检查 Xvfb".into();
                    return false;
                }
            };
            let stdout = child.stdout.take();
            let (tx, rx) = std::sync::mpsc::channel::<String>();
            if let Some(s) = stdout {
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(s);
                    let mut line = String::new();
                    if reader.read_line(&mut line).is_ok() {
                        let _ = tx.send(line.trim().to_string());
                    }
                });
            }
            let ready = rx.recv_timeout(Duration::from_secs(5)).ok();
            self.server = Some(child);
            if ready.as_deref() != Some(&disp_num.to_string()) {
                self.error = "虚拟屏幕启动失败，请检查 Xvfb".into();
                return false;
            }

            let ok = unsafe {
                let mut auth_name = b"MIT-MAGIC-COOKIE-1\0".to_vec();
                XSetAuthorization(
                    auth_name.as_mut_ptr() as *mut _,
                    18,
                    cookie.as_mut_ptr() as *mut _,
                    cookie.len() as i32,
                );
                let ok = self.open(Some(&name));
                XSetAuthorization(std::ptr::null_mut(), 0, std::ptr::null_mut(), 0);
                ok
            };
            if !ok {
                return false;
            }
            self.nested = true;
            self.win = self.root;
            self.watch();
        }

        let display_str = unsafe {
            CStr::from_ptr(XDisplayString(self.display))
                .to_string_lossy()
                .to_string()
        };

        let mut exe = args.remove(0);
        let mut work_dir: Option<std::path::PathBuf> = None;
        let mut using_proton_script = false;

        let prefix_clean = wine_prefix.map(str::trim).filter(|s| !s.is_empty());
        let proton_clean = proton_path.map(str::trim).filter(|s| !s.is_empty());

        if !native_command && exe.to_ascii_lowercase().ends_with(".exe") {
            let abs_path =
                std::fs::canonicalize(&exe).unwrap_or_else(|_| Path::new(&exe).to_path_buf());
            if let Some(parent) = abs_path.parent() {
                work_dir = Some(parent.to_path_buf());
            }
            let abs = abs_path.to_string_lossy().to_string();

            if let Some(runner) = proton_clean {
                let rp = Path::new(runner);
                if rp.is_dir() && rp.join("proton").is_file() {
                    exe = rp.join("proton").to_string_lossy().to_string();
                    args.insert(0, abs);
                    args.insert(0, "run".into());
                    using_proton_script = true;
                } else if rp.is_file()
                    && rp
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.eq_ignore_ascii_case("proton"))
                        .unwrap_or(false)
                {
                    exe = runner.to_string();
                    args.insert(0, abs);
                    args.insert(0, "run".into());
                    using_proton_script = true;
                } else if rp.is_dir() && rp.join("files/bin/wine").is_file() {
                    exe = rp.join("files/bin/wine").to_string_lossy().to_string();
                    args.insert(0, abs);
                } else if rp.is_dir() && rp.join("bin/wine").is_file() {
                    exe = rp.join("bin/wine").to_string_lossy().to_string();
                    args.insert(0, abs);
                } else {
                    exe = runner.to_string();
                    args.insert(0, abs);
                }
            } else {
                args.insert(0, abs);
                exe = "wine".into();
            }
        }

        let mut game = Command::new(&exe);
        game.args(&args);

        if let Some(dir) = work_dir {
            game.current_dir(dir);
        } else if exe == "wine" {
            if let Some(first) = args.first() {
                let p = Path::new(first);
                if p.is_absolute() {
                    if let Some(dir) = p.parent() {
                        game.current_dir(dir);
                    }
                }
            }
        }

        if using_proton_script {
            let compat_data = if let Some(pfx) = prefix_clean {
                let p = Path::new(pfx);
                if p.file_name().and_then(|n| n.to_str()) == Some("pfx") {
                    p.parent().unwrap_or(p).to_path_buf()
                } else {
                    p.to_path_buf()
                }
            } else {
                dirs::data_local_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
                    .join("Sumi")
                    .join("compatdata")
            };
            let _ = std::fs::create_dir_all(&compat_data);
            game.env("STEAM_COMPAT_DATA_PATH", &compat_data);
            let steam_root = dirs::home_dir()
                .map(|h| {
                    let a = h.join(".local/share/Steam");
                    if a.is_dir() {
                        a
                    } else {
                        h.join(".steam/steam")
                    }
                })
                .unwrap_or_else(|| std::path::PathBuf::from("/tmp"));
            game.env("STEAM_COMPAT_CLIENT_INSTALL_PATH", steam_root);
        } else if let Some(pfx) = prefix_clean {
            game.env("WINEPREFIX", pfx);
        }

        // Restore Steam wrapper saved env vars
        for key in [
            "LD_LIBRARY_PATH",
            "LD_PRELOAD",
            "PATH",
            "QT_QPA_PLATFORM",
            "VK_INSTANCE_LAYERS",
        ] {
            let saved = format!("SUMI_ORIG_{key}");
            if let Ok(val) = std::env::var(&saved) {
                if val.is_empty() {
                    game.env_remove(key);
                } else {
                    game.env(key, val);
                }
                game.env_remove(&saved);
            }
        }

        game.env("DISPLAY", &display_str);
        if !self.headless {
            game.env("XAUTHORITY", &auth_path);
        }
        game.env_remove("GAMESCOPE_WAYLAND_DISPLAY");
        game.env_remove("ENABLE_GAMESCOPE_WSI");
        game.env("DISABLE_GAMESCOPE_WSI", "1");
        game.env("SDL_VIDEO_DRIVER", "x11");
        game.env("SDL_VIDEODRIVER", "x11");
        game.env_remove("WAYLAND_DISPLAY");
        game.env_remove("WAYLAND_SOCKET");
        game.env("QT_QPA_PLATFORM", "xcb");
        game.env("GDK_BACKEND", "x11");
        game.env("XDG_SESSION_TYPE", "x11");
        game.stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());

        match game.spawn() {
            Ok(child) => {
                self.game = Some(child);
                true
            }
            Err(e) => {
                self.error = format!("启动游戏进程失败: {e}");
                false
            }
        }
    }

    pub fn windows(&self) -> Vec<WindowInfo> {
        let mut list = Vec::new();
        if self.display.is_null() {
            return list;
        }
        unsafe {
            let get_prop = |w: Window, key: &CStr| -> Option<(*mut u8, usize)> {
                let atom = XInternAtom(self.display, key.as_ptr(), False);
                let mut t: Atom = 0;
                let mut f: i32 = 0;
                let mut n: u64 = 0;
                let mut left: u64 = 0;
                let mut data: *mut u8 = std::ptr::null_mut();
                XGetWindowProperty(
                    self.display,
                    w,
                    atom,
                    0,
                    16384,
                    False,
                    AnyPropertyType,
                    &mut t,
                    &mut f,
                    &mut n,
                    &mut left,
                    &mut data,
                );
                let expected = if w == self.root { 32 } else { 8 };
                if f != expected || data.is_null() || n == 0 {
                    if !data.is_null() {
                        XFree(data as *mut _);
                    }
                    return None;
                }
                Some((data, n as usize))
            };

            let (mut ids_ptr, mut count, free_via_xfree) =
                if let Some((ptr, n)) = get_prop(self.root, c"_NET_CLIENT_LIST") {
                    (ptr as *mut Window, n, true)
                } else {
                    (std::ptr::null_mut(), 0, false)
                };

            if count == 0 {
                if free_via_xfree && !ids_ptr.is_null() {
                    XFree(ids_ptr as *mut _);
                }
                let (mut rr, mut parent) = (0, 0);
                let mut c: u32 = 0;
                ids_ptr = std::ptr::null_mut();
                XQueryTree(
                    self.display,
                    self.root,
                    &mut rr,
                    &mut parent,
                    &mut ids_ptr,
                    &mut c,
                );
                count = c as usize;
            }

            for i in 0..count {
                let w = *ids_ptr.add(i);
                let mut a: XWindowAttributes = std::mem::zeroed();
                if XGetWindowAttributes(self.display, w, &mut a) == 0
                    || a.map_state != IsViewable
                    || a.c_class != InputOutput
                    || a.width < 64
                    || a.height < 48
                {
                    continue;
                }
                let mut title = String::new();
                if let Some((ptr, len)) = get_prop(w, c"_NET_WM_NAME") {
                    let slice = std::slice::from_raw_parts(ptr, len);
                    title = String::from_utf8_lossy(slice).to_string();
                    XFree(ptr as *mut _);
                }
                if title.is_empty() {
                    let mut s: *mut std::ffi::c_char = std::ptr::null_mut();
                    if XFetchName(self.display, w, &mut s) != 0 && !s.is_null() {
                        title = CStr::from_ptr(s).to_string_lossy().to_string();
                        XFree(s as *mut _);
                    }
                }
                if !title.is_empty()
                    && !title.starts_with("Sumi •")
                    && !title.starts_with("Sumi ·")
                {
                    list.push(WindowInfo {
                        id: w,
                        title,
                        width: a.width as u32,
                        height: a.height as u32,
                    });
                }
            }
            if !ids_ptr.is_null() {
                XFree(ids_ptr as *mut _);
            }
        }
        list
    }

    pub fn has_mapped_client(&self) -> bool {
        if self.display.is_null() {
            return false;
        }
        unsafe {
            let (mut rr, mut parent) = (0, 0);
            let mut children: *mut Window = std::ptr::null_mut();
            let mut n: u32 = 0;
            if XQueryTree(
                self.display,
                self.root,
                &mut rr,
                &mut parent,
                &mut children,
                &mut n,
            ) == 0
            {
                return false;
            }
            let mut mapped = false;
            for i in 0..n as usize {
                let mut a: XWindowAttributes = std::mem::zeroed();
                if XGetWindowAttributes(self.display, *children.add(i), &mut a) != 0
                    && a.map_state == IsViewable
                    && a.c_class == InputOutput
                    && a.width > 16
                    && a.height > 16
                {
                    mapped = true;
                    break;
                }
            }
            if !children.is_null() {
                XFree(children as *mut _);
            }
            mapped
        }
    }

    pub fn attach(&mut self, w: Window) -> bool {
        self.win = w;
        self.attr_valid = false;
        self.logged_backend = false;
        unsafe {
            let (mut e, mut b) = (0, 0);
            if self.win == 0 || XCompositeQueryExtension(self.display, &mut e, &mut b) == 0 {
                self.error = "请先选择支持 XComposite 的游戏窗口".into();
                return false;
            }
            LAST_ERROR.store(0, Ordering::SeqCst);
            XCompositeRedirectWindow(self.display, w, CompositeRedirectAutomatic);
            XSelectInput(self.display, w, StructureNotifyMask);
            if self.headless {
                XSetInputFocus(self.display, w, RevertToPointerRoot, CurrentTime);
            }
            XSync(self.display, False);
            self.redirected = LAST_ERROR.load(Ordering::SeqCst) == 0;
            self.watch();
        }
        true
    }

    pub fn watch(&mut self) {
        unsafe {
            let mut b = 0;
            if XDamageQueryExtension(self.display, &mut self.damage_event, &mut b) != 0 {
                LAST_ERROR.store(0, Ordering::SeqCst);
                self.damage = XDamageCreate(self.display, self.win, XDamageReportNonEmpty);
                XSync(self.display, False);
                if LAST_ERROR.load(Ordering::SeqCst) != 0 {
                    self.damage = 0;
                }
            }
        }
    }

    fn export_pixmap(&mut self) -> Option<GpuFrame> {
        unsafe {
            let conn = XGetXCBConnection(self.display);
            if conn.is_null() {
                return None;
            }
            let ext = xcb_get_extension_data(
                conn,
                std::ptr::addr_of_mut!(xcb_dri3_id) as *mut xcb_extension_t,
            );
            if ext.is_null() || (*ext).present == 0 {
                self.dma_possible = false;
                return None;
            }
            let mut err: *mut xcb_generic_error_t = std::ptr::null_mut();
            let cookie = xcb_dri3_buffers_from_pixmap(conn, self.pix as xcb_pixmap_t);
            let r = xcb_dri3_buffers_from_pixmap_reply(conn, cookie, &mut err);
            if !err.is_null() {
                libc::free(err as *mut _);
            }
            if r.is_null() {
                return None;
            }
            let fds = xcb_dri3_buffers_from_pixmap_reply_fds(conn, r);
            let nfd = (*r).nfd as usize;
            let valid = nfd == 1
                && !fds.is_null()
                && xcb_dri3_buffers_from_pixmap_offsets_length(r) == 1
                && xcb_dri3_buffers_from_pixmap_strides_length(r) == 1
                && (*r).bpp == 32
                && ((*r).depth == 24 || (*r).depth == 32)
                && (*r).width as u32 == self.size.width
                && (*r).height as u32 == self.size.height
                && *fds >= 0;

            let frame = if valid {
                let fd = *fds;
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
                let pitch = *xcb_dri3_buffers_from_pixmap_strides(r);
                let offset = *xcb_dri3_buffers_from_pixmap_offsets(r);
                Some(GpuFrame::new(
                    std::fs::File::from_raw_fd(fd),
                    self.size,
                    pitch,
                    offset,
                    (*r).modifier,
                    (*r).depth,
                ))
            } else {
                if !fds.is_null() {
                    for i in 0..nfd {
                        libc::close(*fds.add(i));
                    }
                }
                None
            };
            libc::free(r as *mut _);
            frame
        }
    }

    pub fn grab(
        &mut self,
        frame: &mut CpuFrame,
        force: bool,
        share: &mut Option<SharedFrame>,
    ) -> GrabResult {
        if self.display.is_null() {
            return GrabResult::Idle;
        }
        unsafe {
            LAST_ERROR.store(0, Ordering::SeqCst);
            let mut damaged = false;
            let mut saw_configure = false;
            let mut saw_destroyed = false;
            while XPending(self.display) > 0 {
                let mut ev: XEvent = std::mem::zeroed();
                XNextEvent(self.display, &mut ev);
                if self.damage != 0 && ev.kind == self.damage_event + XDamageNotify {
                    damaged = true;
                } else if ev.kind == ConfigureNotify {
                    saw_configure = true;
                } else if ev.kind == DestroyNotify || ev.kind == UnmapNotify {
                    saw_destroyed = true;
                }
            }
            if damaged && self.damage != 0 {
                XDamageSubtract(self.display, self.damage, 0, 0);
            }
            if saw_destroyed && !self.nested {
                // Re-verify via XGetWindowAttributes below
                saw_configure = true;
            }
            let changed = damaged || saw_configure || force || self.damage == 0 || !self.attr_valid;
            if !changed || self.win == 0 {
                return GrabResult::Idle;
            }

            // Only perform synchronous XGetWindowAttributes / XTranslateCoordinates on attach,
            // ConfigureNotify, or periodic housekeeping — NOT on every hot frame!
            let need_attr_query = !self.attr_valid || saw_configure || force;
            let mut new_size = self.size;
            if need_attr_query {
                let mut a: XWindowAttributes = std::mem::zeroed();
                if XGetWindowAttributes(self.display, self.win, &mut a) == 0 {
                    if self.headless {
                        self.detach();
                        return GrabResult::Idle;
                    }
                    return GrabResult::Closed("游戏窗口已关闭".into());
                }
                if a.map_state != IsViewable || a.width <= 0 || a.height <= 0 {
                    self.size = Size2D::new(0, 0);
                    self.attr_valid = false;
                    return GrabResult::Idle;
                }
                if a.depth != 24 && a.depth != 32 {
                    return GrabResult::Closed("仅支持 24 / 32 位真彩色窗口".into());
                }
                self.win_depth = a.depth;
                self.win_border = a.border_width;
                self.win_visual = a.visual;
                self.attr_valid = true;
                if self.headless {
                    let (mut rx, mut ry) = (a.x + a.border_width, a.y + a.border_width);
                    let mut child = 0;
                    if XTranslateCoordinates(
                        self.display,
                        self.win,
                        self.root,
                        0,
                        0,
                        &mut rx,
                        &mut ry,
                        &mut child,
                    ) != 0
                    {
                        self.origin = (rx, ry);
                    } else {
                        self.origin = (a.x + a.border_width, a.y + a.border_width);
                    }
                }
                new_size = Size2D::new(a.width as u32, a.height as u32);
            }

            if new_size.is_empty() {
                return GrabResult::Idle;
            }

            self.size = new_size;
            // A Present flip can replace the backing pixmap without ConfigureNotify.
            // A name pins one buffer, so re-name on each actual capture. Reusing that
            // name through a triple-buffered swapchain only sees every third frame.
            if (!self.nested || self.headless) && (self.pix != 0 || need_attr_query) {
                if self.pix != 0 {
                    XFreePixmap(self.display, self.pix);
                }
                LAST_ERROR.store(0, Ordering::SeqCst);
                self.pix = XCompositeNameWindowPixmap(self.display, self.win);
                if need_attr_query {
                    XSync(self.display, False);
                    if LAST_ERROR.load(Ordering::SeqCst) != 0 {
                        self.pix = 0;
                    }
                } else if self.dma_possible {
                    // Flush Xlib before the XCB export. Its reply (or XShmGetImage
                    // on CPU) provides the round trip, so no hot-path XSync.
                    XFlush(self.display);
                }
            }

            if self.dma_possible && self.pix != 0 && self.win_border == 0 {
                if let Some(gpu) = self.export_pixmap() {
                    if !self.logged_backend {
                        self.logged_backend = true;
                        eprintln!(
                            "Sumi: capture path = DMA-BUF ({}x{})",
                            self.size.width, self.size.height
                        );
                    }
                    frame.clear();
                    return Self::publish_dma(gpu, share, damaged || self.damage == 0);
                }
            }
            *share = None;

            let drawable = if self.pix != 0 { self.pix } else { self.win };
            let ox = if self.pix != 0 { self.win_border } else { 0 };
            let oy = if self.pix != 0 { self.win_border } else { 0 };

            // Fast MIT-SHM capture path (avoids 8-33 MiB/frame Unix socket copies)
            if self.shm_possible {
                let need_new_shm = match &self.shm {
                    Some(s) => {
                        s.width != self.size.width
                            || s.height != self.size.height
                            || s.depth != self.win_depth as u32
                    }
                    None => true,
                };
                if need_new_shm {
                    if let Some(old) = self.shm.take() {
                        old.destroy(self.display);
                    }
                    let vis = if !self.win_visual.is_null() {
                        self.win_visual
                    } else {
                        XDefaultVisual(self.display, XDefaultScreen(self.display))
                    };
                    self.shm = ShmCapture::create(
                        self.display,
                        vis,
                        self.size.width,
                        self.size.height,
                        self.win_depth as u32,
                    );
                    if self.shm.is_none() {
                        self.shm_possible = false;
                    }
                }

                if let Some(ref shm) = self.shm {
                    LAST_ERROR.store(0, Ordering::SeqCst);
                    let ok = XShmGetImage(self.display, drawable, shm.img, ox, oy, AllPlanes);
                    if ok != 0 && LAST_ERROR.load(Ordering::SeqCst) == 0 {
                        if !self.logged_backend {
                            self.logged_backend = true;
                            eprintln!(
                                "Sumi: capture path = MIT-SHM ({}x{}, dma_possible={})",
                                self.size.width, self.size.height, self.dma_possible
                            );
                        }
                        return Self::copy_ximage_to_frame(shm.img, self.size, frame);
                    } else {
                        // Disable SHM if XShmGetImage rejected this drawable/visual
                        if let Some(old) = self.shm.take() {
                            old.destroy(self.display);
                        }
                        self.shm_possible = false;
                        self.logged_backend = false;
                    }
                }
            }

            // Fallback: plain XGetImage
            let img = XGetImage(
                self.display,
                drawable,
                ox,
                oy,
                self.size.width,
                self.size.height,
                AllPlanes,
                ZPixmap,
            );
            if img.is_null() {
                self.attr_valid = false;
                return GrabResult::Unchanged;
            }
            if !self.logged_backend {
                self.logged_backend = true;
                eprintln!(
                    "Sumi: capture path = XGetImage fallback ({}x{})",
                    self.size.width, self.size.height
                );
            }
            let res = Self::copy_ximage_to_frame(img, self.size, frame);
            destroy_ximage(img);
            res
        }
    }

    fn publish_dma(
        gpu: GpuFrame,
        share: &mut Option<SharedFrame>,
        may_have_changed: bool,
    ) -> GrabResult {
        if share.as_ref().is_some_and(|prev| prev.same_storage(&gpu)) {
            // Housekeeping can re-export an idle buffer. A real damage event
            // still matters, even if the game writes into the same allocation.
            if !may_have_changed {
                return GrabResult::Unchanged;
            }
        } else {
            *share = Some(Arc::new(gpu));
        }
        GrabResult::Updated
    }

    unsafe fn copy_ximage_to_frame(
        img: *mut XImage,
        new_size: Size2D,
        frame: &mut CpuFrame,
    ) -> GrabResult {
        let h = new_size.height as usize;
        let row_bytes = new_size.width as usize * 4;
        let total_bytes = row_bytes * h;
        if (*img).bits_per_pixel != 32 || (*img).byte_order != LSBFirst {
            return GrabResult::Closed("不支持此像素格式".into());
        }
        let bpl = (*img).bytes_per_line as usize;
        let data_ptr = (*img).data as *const u8;
        if data_ptr.is_null() || bpl < row_bytes || new_size.is_empty() {
            return GrabResult::Unchanged;
        }

        let same_dims = frame.width == new_size.width
            && frame.height == new_size.height
            && frame.bgra.len() == total_bytes;

        if bpl == row_bytes {
            let src_slice = std::slice::from_raw_parts(data_ptr, total_bytes);
            // XDamage reports writes, including a game presenting the same VN image again.
            // Equality usually exits early on motion and saves a copy, upload and the whole
            // filter chain on duplicate frames.
            if same_dims && frame.bgra.as_slice() == src_slice {
                return GrabResult::Unchanged;
            }
            frame.width = new_size.width;
            frame.height = new_size.height;
            if frame.bgra.len() != total_bytes {
                frame.bgra.resize(total_bytes, 0);
            }
            frame.bgra.copy_from_slice(src_slice);
            GrabResult::Updated
        } else {
            if same_dims {
                let mut identical = true;
                for y in 0..h {
                    let row = std::slice::from_raw_parts(data_ptr.add(y * bpl), row_bytes);
                    if &frame.bgra[y * row_bytes..(y + 1) * row_bytes] != row {
                        identical = false;
                        break;
                    }
                }
                if identical {
                    return GrabResult::Unchanged;
                }
            }
            frame.width = new_size.width;
            frame.height = new_size.height;
            if frame.bgra.len() != total_bytes {
                frame.bgra.resize(total_bytes, 0);
            }
            for y in 0..h {
                let row = std::slice::from_raw_parts(data_ptr.add(y * bpl), row_bytes);
                frame.bgra[y * row_bytes..(y + 1) * row_bytes].copy_from_slice(row);
            }
            GrabResult::Updated
        }
    }

    fn headless_motion_coords(&self, p: (i32, i32)) -> (i32, i32) {
        if !self.headless || self.display.is_null() || self.size.is_empty() {
            return (p.0 + self.origin.0, p.1 + self.origin.1);
        }
        unsafe {
            let scr = XDefaultScreen(self.display);
            let out_w = XDisplayWidth(self.display, scr) as f64;
            let out_h = XDisplayHeight(self.display, scr) as f64;
            let win_w = self.size.width as f64;
            let win_h = self.size.height as f64;
            if out_w > 0.0 && out_h > 0.0 && win_w > 0.0 && win_h > 0.0 {
                // Gamescope headless maps libei absolute pointer coords over its
                // aspect-fitted virtual output rectangle (-W x -H).
                let scale = (out_w / win_w).min(out_h / win_h);
                let fit_w = win_w * scale;
                let fit_h = win_h * scale;
                let off_x = (out_w - fit_w) * 0.5;
                let off_y = (out_h - fit_h) * 0.5;
                let gx = (off_x + p.0 as f64 * scale).round() as i32;
                let gy = (off_y + p.1 as f64 * scale).round() as i32;
                return (
                    gx.clamp(0, (out_w as i32).saturating_sub(1)),
                    gy.clamp(0, (out_h as i32).saturating_sub(1)),
                );
            }
        }
        (p.0 + self.origin.0, p.1 + self.origin.1)
    }

    pub fn mouse(&mut self, p: (i32, i32), button: u32, down: bool) {
        if self.win == 0 || self.display.is_null() {
            return;
        }
        if button != 0 {
            if down {
                self.buttons.insert(button);
            } else {
                self.buttons.remove(&button);
            }
        }
        unsafe {
            if self.nested {
                let scr = XDefaultScreen(self.display);
                if self.headless {
                    // Gamescope headless Xwayland uses libei mapped to the fitted output rect,
                    // while XWarpPointer updates X11 pointer coordinates directly inside `self.win`.
                    let (gx, gy) = self.headless_motion_coords(p);
                    XTestFakeMotionEvent(self.display, scr, gx, gy, 0);
                    XWarpPointer(self.display, 0, self.win, 0, 0, 0, 0, p.0, p.1);
                    if button != 0 && down {
                        XSetInputFocus(self.display, self.win, RevertToPointerRoot, CurrentTime);
                        XSync(self.display, False);
                        let (mut rr, mut child) = (0, 0);
                        let (mut rx, mut ry, mut wx, mut wy) = (0, 0, 0, 0);
                        let mut mask = 0;
                        XQueryPointer(
                            self.display,
                            self.win,
                            &mut rr,
                            &mut child,
                            &mut rx,
                            &mut ry,
                            &mut wx,
                            &mut wy,
                            &mut mask,
                        );
                        eprintln!(
                            "Sumi: click btn={button} client=({},{}) gs=({gx},{gy}) win={}x{} origin=({},{}) ptr_win=({wx},{wy})",
                            p.0, p.1, self.size.width, self.size.height, self.origin.0, self.origin.1
                        );
                    }
                    if button != 0 {
                        XTestFakeButtonEvent(
                            self.display,
                            button,
                            if down { True } else { False },
                            0,
                        );
                    }
                } else {
                    XTestFakeMotionEvent(self.display, scr, p.0, p.1, 0);
                    if button != 0 && down {
                        let (mut rr, mut child) = (0, 0);
                        let (mut x, mut y, mut u, mut v) = (0, 0, 0, 0);
                        let mut mask = 0;
                        if XQueryPointer(
                            self.display,
                            self.root,
                            &mut rr,
                            &mut child,
                            &mut x,
                            &mut y,
                            &mut u,
                            &mut v,
                            &mut mask,
                        ) != 0
                            && child != 0
                        {
                            XSetInputFocus(self.display, child, RevertToPointerRoot, CurrentTime);
                        }
                    }
                    if button != 0 {
                        XTestFakeButtonEvent(
                            self.display,
                            button,
                            if down { True } else { False },
                            0,
                        );
                    }
                }
            } else {
                let mut ev: XEvent = std::mem::zeroed();
                ev.xbutton.kind = if button != 0 {
                    if down {
                        ButtonPress
                    } else {
                        ButtonRelease
                    }
                } else {
                    MotionNotify
                };
                ev.xbutton.display = self.display;
                ev.xbutton.window = self.win;
                ev.xbutton.root = self.root;
                ev.xbutton.x = p.0;
                ev.xbutton.y = p.1;
                ev.xbutton.same_screen = True;
                ev.xbutton.state = self.state;
                ev.xbutton.button = button;
                let mut child = 0;
                XTranslateCoordinates(
                    self.display,
                    self.win,
                    self.root,
                    p.0,
                    p.1,
                    &mut ev.xbutton.x_root,
                    &mut ev.xbutton.y_root,
                    &mut child,
                );
                let mask = if button != 0 {
                    if down {
                        ButtonPressMask
                    } else {
                        ButtonReleaseMask
                    }
                } else {
                    PointerMotionMask
                };
                XSendEvent(self.display, self.win, True, mask, &mut ev);
            }

            if button != 0 && button <= 5 {
                let mask = Button1Mask << (button - 1);
                if down {
                    self.state |= mask;
                } else {
                    self.state &= !mask;
                }
            }
            XFlush(self.display);
        }
    }

    pub fn key(&mut self, keycode: u32, down: bool) {
        if keycode == 0 || self.win == 0 || self.display.is_null() {
            return;
        }
        if down {
            self.keys.insert(keycode);
        } else {
            self.keys.remove(&keycode);
        }
        unsafe {
            if self.nested {
                XTestFakeKeyEvent(self.display, keycode, if down { True } else { False }, 0);
            } else {
                let mut ev: XEvent = std::mem::zeroed();
                ev.xkey.kind = if down { KeyPress } else { KeyRelease };
                ev.xkey.display = self.display;
                ev.xkey.window = self.win;
                ev.xkey.root = self.root;
                ev.xkey.same_screen = True;
                ev.xkey.keycode = keycode;
                ev.xkey.state = self.state;
                XSendEvent(
                    self.display,
                    self.win,
                    True,
                    if down { KeyPressMask } else { KeyReleaseMask },
                    &mut ev,
                );
                for (left, right, mask) in [
                    (XK_Shift_L, XK_Shift_R, ShiftMask),
                    (XK_Control_L, XK_Control_R, ControlMask),
                    (XK_Alt_L, XK_Alt_R, Mod1Mask),
                ] {
                    let kc_l = XKeysymToKeycode(self.display, left) as u32;
                    let kc_r = XKeysymToKeycode(self.display, right) as u32;
                    if keycode == kc_l || keycode == kc_r {
                        if down {
                            self.state |= mask;
                        } else {
                            self.state &= !mask;
                        }
                    }
                }
            }
            XFlush(self.display);
        }
    }

    pub fn release(&mut self) {
        let keys: Vec<u32> = self.keys.iter().copied().collect();
        for k in keys {
            self.key(k, false);
        }
        let buttons: Vec<u32> = self.buttons.iter().copied().collect();
        for b in buttons {
            self.mouse((0, 0), b, false);
        }
    }
}

pub fn list_x11_windows() -> Result<Vec<WindowInfo>, String> {
    let mut s = Source::default();
    if !s.open(None) {
        return Err(s.error.clone());
    }
    Ok(s.windows())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Source installs a process-wide Xlib error handler.
    static X11_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    #[ignore = "requires an X server with XComposite and XDamage (run under xvfb-run)"]
    fn damage_reads_current_pixmap_even_without_resize() {
        use std::ffi::{c_int, c_uint, c_ulong};
        extern "C" {
            fn XCreateSimpleWindow(
                d: *mut Display,
                parent: Window,
                x: c_int,
                y: c_int,
                w: c_uint,
                h: c_uint,
                border_width: c_uint,
                border: c_ulong,
                background: c_ulong,
            ) -> Window;
            fn XMapWindow(d: *mut Display, w: Window) -> c_int;
            fn XClearWindow(d: *mut Display, w: Window) -> c_int;
        }
        let _guard = X11_TEST.lock().unwrap();
        let mut source = Source::default();
        assert!(source.open(None));
        source.dma_possible = false;
        let d = source.display;
        let mut frame = CpuFrame::default();
        let mut share = None;
        unsafe {
            let stale = XCreateSimpleWindow(d, source.root, 0, 0, 64, 64, 0, 0, 0xff0000);
            let live = XCreateSimpleWindow(d, source.root, 64, 0, 64, 64, 0, 0, 0x00ff00);
            XCompositeRedirectWindow(d, stale, CompositeRedirectAutomatic);
            XMapWindow(d, stale);
            XMapWindow(d, live);
            assert!(source.attach(live) && source.damage != 0);
            assert!(matches!(
                source.grab(&mut frame, true, &mut share),
                GrabResult::Updated
            ));
            assert_eq!(&frame.bgra[..3], &[0, 255, 0]);

            // Simulate a page flip: the old named pixmap remains valid, but the
            // current backing store has different pixels and the same dimensions.
            XFreePixmap(d, source.pix);
            source.pix = XCompositeNameWindowPixmap(d, stale);
            XClearWindow(d, live);
            XSync(d, False);
            frame.clear();
            assert!(matches!(
                source.grab(&mut frame, false, &mut share),
                GrabResult::Updated
            ));
            assert_eq!(&frame.bgra[..3], &[0, 255, 0]);
        }
    }

    #[test]
    fn dma_reexport_without_damage_reuses_the_import_but_new_storage_is_a_frame() {
        let storage = tempfile::tempfile().unwrap();
        let make_frame = |file| GpuFrame::new(file, Size2D::new(2, 2), 8, 0, 0, 24);
        let original = Arc::new(make_frame(storage.try_clone().unwrap()));
        let mut share = Some(Arc::clone(&original));
        assert!(matches!(
            Source::publish_dma(make_frame(storage.try_clone().unwrap()), &mut share, false),
            GrabResult::Unchanged
        ));
        assert!(Arc::ptr_eq(&original, share.as_ref().unwrap()));
        assert!(matches!(
            Source::publish_dma(make_frame(storage), &mut share, true),
            GrabResult::Updated
        ));
        let replacement = make_frame(tempfile::tempfile().unwrap());
        assert!(matches!(
            Source::publish_dma(replacement, &mut share, false),
            GrabResult::Updated
        ));
        assert!(!Arc::ptr_eq(&original, share.as_ref().unwrap()));
    }

    #[test]
    fn damage_with_identical_pixels_does_not_start_another_filter_pass() {
        for stride in [8, 12] {
            let mut pixels = [0u8; 24];
            let mut img: XImage = unsafe { std::mem::zeroed() };
            img.bits_per_pixel = 32;
            img.byte_order = LSBFirst;
            img.bytes_per_line = stride;
            img.data = pixels.as_mut_ptr().cast();
            let mut frame = CpuFrame::default();
            let mut grab =
                || unsafe { Source::copy_ximage_to_frame(&mut img, Size2D::new(2, 2), &mut frame) };
            assert!(matches!(grab(), GrabResult::Updated));
            assert!(matches!(grab(), GrabResult::Unchanged));
            pixels[stride as usize + 4] = 123;
            assert!(matches!(grab(), GrabResult::Updated));
            assert_eq!(frame.bgra[12], pixels[stride as usize + 4]);
        }
    }

    #[test]
    #[ignore = "requires an X server with MIT-SHM (run under xvfb-run)"]
    fn shm_image_keeps_its_segment_after_capture_moves() {
        let _guard = X11_TEST.lock().unwrap();
        let mut source = Source::default();
        assert!(source.open(None) && source.shm_possible);
        unsafe {
            let display = source.display;
            let screen = XDefaultScreen(display);
            let visual = XDefaultVisual(display, screen);
            let depth = XDefaultDepth(display, screen) as u32;
            source.shm = ShmCapture::create(display, visual, 2, 2, depth);
            let shm = source.shm.as_ref().unwrap();
            // XShmCreateImage stores the segment pointer in obdata. shmseg is its first field.
            assert!(std::ptr::eq((*shm.img).obdata.cast(), &shm.info.shmseg));
        }
    }
}
