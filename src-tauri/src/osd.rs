use fontdue::{Font, FontSettings};
use std::path::PathBuf;
use std::process::Command;

const HUD_W: u32 = 340;
const HUD_H: u32 = 196;

pub struct OsdRenderer {
    font: Option<Font>,
    hud_bg: Vec<u8>,
}

pub struct OsdBitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct PerfHudData<'a> {
    pub render_fps: u32,
    pub capture_fps: u32,
    pub swap_fps: u32,
    pub one_pct_low_fps: u32,
    pub frametime_ms: f32,
    pub draw_ms: f32,
    pub backend: &'a str,
    pub stage_label: &'a str,
    pub src_w: u32,
    pub src_h: u32,
    pub dst_w: u32,
    pub dst_h: u32,
    pub profile_name: &'a str,
    pub frametimes_ms: &'a [f32],
}

const FG: [u8; 3] = [250, 250, 250];
const MUTED: [u8; 3] = [174, 174, 184];
const LINE: [u8; 3] = [63, 63, 70];
const GREEN: [u8; 3] = [52, 211, 153];

fn card(w: u32, h: u32) -> OsdBitmap {
    let mut rgba = vec![0; (w * h * 4) as usize];
    draw_rounded_card(&mut rgba, w, h, 12., [16, 16, 19, 242], [255, 255, 255, 52]);
    OsdBitmap {
        width: w,
        height: h,
        rgba,
    }
}

impl OsdBitmap {
    fn text(&mut self, f: &Font, x: i32, y: i32, size: f32, s: &str, c: [u8; 3]) -> i32 {
        draw_text(f, &mut self.rgba, self.width, self.height, x, y, size, s, c)
    }
    fn right(&mut self, f: &Font, x: i32, y: i32, size: f32, s: &str, c: [u8; 3]) {
        self.text(f, x - measure_text(f, size, s), y, size, s, c);
    }
    fn line(&mut self, x: i32, y: i32, end: i32) {
        for i in x..end {
            blend_px(
                &mut self.rgba,
                self.width,
                self.height,
                i,
                y,
                LINE[0],
                LINE[1],
                LINE[2],
                180,
            );
        }
    }
    fn badge(&mut self, f: &Font, right: i32, top: i32, s: &str) -> i32 {
        let w = measure_text(f, 12., s) + 16;
        let mut bg = vec![0; w as usize * 22 * 4];
        draw_rounded_card(
            &mut bg,
            w as u32,
            22,
            6.,
            [36, 36, 40, 255],
            [255, 255, 255, 48],
        );
        for (i, p) in bg.chunks_exact(4).enumerate() {
            blend_px(
                &mut self.rgba,
                self.width,
                self.height,
                right - w + i as i32 % w,
                top + i as i32 / w,
                p[0],
                p[1],
                p[2],
                p[3],
            );
        }
        self.text(f, right - w + 8, top + 16, 12., s, FG);
        right - w
    }
    fn pulse(&mut self, x: i32, y: i32, c: [u8; 3]) {
        for pair in [(0, 9), (4, 9), (7, 1), (12, 17), (15, 9), (19, 9)].windows(2) {
            draw_line(
                &mut self.rgba,
                self.width,
                self.height,
                x + pair[0].0,
                y + pair[0].1,
                x + pair[1].0,
                y + pair[1].1,
                c,
                255,
            );
        }
    }
}

fn fit(f: &Font, s: &str, size: f32, limit: i32) -> String {
    let mut w = 0.;
    let mut cut = 0;
    let dots = measure_text(f, size, "…") as f32;
    for (i, ch) in s.char_indices() {
        w += f.metrics(ch, size).advance_width;
        if w > limit as f32 {
            return format!("{}…", &s[..cut]);
        }
        if w + dots <= limit as f32 {
            cut = i + ch.len_utf8();
        }
    }
    s.to_owned()
}

impl OsdRenderer {
    pub fn new() -> Self {
        let mut bg = card(HUD_W, HUD_H);
        bg.line(16, 43, 324);
        bg.line(16, 137, 324);
        Self {
            font: load_system_font(),
            hud_bg: bg.rgba,
        }
    }

    pub fn render_notice(&self, text: &str) -> Option<OsdBitmap> {
        let f = self.font.as_ref()?;
        let msg = fit(f, text, 15., 544);
        let mut b = card((measure_text(f, 15., &msg) + 62) as u32, 50);
        b.pulse(16, 15, GREEN);
        b.text(f, 46, 31, 15., &msg, FG);
        Some(b)
    }

    pub fn render_help(&self) -> Option<OsdBitmap> {
        let f = self.font.as_ref()?;
        let mut b = card(484, 278);
        b.text(f, 22, 36, 19., "映窗快捷键", FG);
        let left = b.badge(f, 462, 17, "F1");
        b.right(f, left - 10, 33, 13., "再次按下关闭", MUTED);
        b.line(22, 56, 462);
        for (col, (title, rows)) in [
            (
                "画面与滤镜",
                [
                    ("分屏对比", "F2"),
                    ("切换方案", "F3"),
                    ("调整强度", "F4 / F5"),
                    ("保存截图", "F6"),
                    ("编辑滤镜", "F7"),
                ],
            ),
            (
                "监控与窗口",
                [
                    ("帧率监控", "F8"),
                    ("切换位置", "Shift + F8"),
                    ("切换直通", "F9"),
                    ("全屏", "F11"),
                    ("返回主界面", "F12"),
                ],
            ),
        ]
        .iter()
        .enumerate()
        {
            let x = 22 + col as i32 * 236;
            b.text(f, x, 82, 13., title, MUTED);
            for (i, (action, key)) in rows.iter().enumerate() {
                let y = 113 + 34 * i as i32;
                b.text(f, x, y, 14., action, FG);
                b.badge(f, x + 204, y - 16, key);
            }
        }
        Some(b)
    }

    pub fn render_perf_hud(&self, d: &PerfHudData<'_>) -> Option<OsdBitmap> {
        let f = self.font.as_ref()?;
        let mut b = OsdBitmap {
            width: HUD_W,
            height: HUD_H,
            rgba: self.hud_bg.clone(),
        };
        let samples = d.frametimes_ms;
        let accent = if samples.is_empty() {
            MUTED
        } else if d.frametime_ms <= 18.5 {
            GREEN
        } else if d.frametime_ms <= 34. {
            [251, 191, 36]
        } else {
            [251, 113, 133]
        };
        b.pulse(16, 12, accent);
        let left = b.badge(f, 324, 11, d.backend);
        let title = fit(f, d.profile_name, 14., left - 56);
        b.text(f, 45, 27, 14., &title, FG);

        let ms = if samples.is_empty() {
            if d.render_fps == 0 {
                "静止".into()
            } else {
                "采样中".into()
            }
        } else {
            format!("{:.1} ms", d.frametime_ms)
        };
        let low = if samples.is_empty() {
            "—".into()
        } else {
            d.one_pct_low_fps.to_string()
        };
        let w = b.text(f, 16, 80, 30., &d.render_fps.to_string(), FG);
        b.text(f, 22 + w, 79, 13., "FPS", MUTED);
        b.text(f, 139, 63, 12., "帧时间", MUTED);
        b.text(f, 139, 84, 16., &fit(f, &ms, 16., 103), FG);
        b.right(f, 324, 63, 12., "1% Low", MUTED);
        b.right(f, 324, 84, 16., &low, FG);

        let max = samples.iter().copied().fold(34., f32::max);
        let y = |v: f32| 128 - (v / max * 32.).round() as i32;
        let guide = y(1000. / 60.);
        for x in (16..324).step_by(6) {
            b.line(x, guide, x + 3);
        }
        if !samples.is_empty() {
            let mut prev = y(samples[0]);
            for x in 0..308 {
                let t = x as f32 / 307. * (samples.len() - 1) as f32;
                let i = t.floor() as usize;
                let v =
                    samples[i] + (samples[(i + 1).min(samples.len() - 1)] - samples[i]) * t.fract();
                let py = y(v);
                for row in py..129 {
                    blend_px(
                        &mut b.rgba,
                        HUD_W,
                        HUD_H,
                        x + 16,
                        row,
                        accent[0],
                        accent[1],
                        accent[2],
                        ((129 - row) * 2) as u8,
                    );
                }
                draw_line(
                    &mut b.rgba,
                    HUD_W,
                    HUD_H,
                    (x + 15).max(16),
                    prev,
                    x + 16,
                    py,
                    accent,
                    250,
                );
                prev = py;
            }
        }
        let res = format!("{}×{}  →  {}×{}", d.src_w, d.src_h, d.dst_w, d.dst_h);
        b.text(f, 16, 159, 13., &res, FG);
        b.right(f, 324, 159, 13., d.stage_label, MUTED);
        b.text(
            f,
            16,
            181,
            12.,
            &format!("采集 {}    总提交 {}", d.capture_fps, d.swap_fps),
            MUTED,
        );
        b.right(
            f,
            324,
            181,
            12.,
            &format!("绘制+提交 {:.1} ms", d.draw_ms),
            MUTED,
        );
        Some(b)
    }
}

fn draw_rounded_card(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    radius: f32,
    bg: [u8; 4],
    border: [u8; 4],
) {
    let wf = width as f32;
    let hf = height as f32;
    for y in 0..height {
        for x in 0..width {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dx = (px - wf * 0.5).abs() - (wf * 0.5 - radius);
            let dy = (py - hf * 0.5).abs() - (hf * 0.5 - radius);
            let dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
            let cov = (0.5 - dist).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let edge = (1.0 - (dist + 0.85).abs()).clamp(0.0, 1.0);
            let b_alpha = (border[3] as f32 / 255.0) * edge;
            let r = bg[0] as f32 * (1.0 - b_alpha) + border[0] as f32 * b_alpha;
            let g = bg[1] as f32 * (1.0 - b_alpha) + border[1] as f32 * b_alpha;
            let b = bg[2] as f32 * (1.0 - b_alpha) + border[2] as f32 * b_alpha;
            let a = bg[3] as f32 * cov;

            let idx = ((y * width + x) * 4) as usize;
            rgba[idx] = r.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = b.round().clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = a.round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn measure_text(font: &Font, size: f32, text: &str) -> i32 {
    let mut x = 0.0f32;
    for ch in text.chars() {
        let m = font.metrics(ch, size);
        x += m.advance_width;
    }
    x.ceil() as i32
}

fn draw_text(
    font: &Font,
    rgba: &mut [u8],
    width: u32,
    height: u32,
    start_x: i32,
    base_y: i32,
    size: f32,
    text: &str,
    color: [u8; 3],
) -> i32 {
    let mut cursor_x = 0.0f32;
    let mut glyphs = Vec::new();
    for ch in text.chars() {
        let (m, bmp) = font.rasterize(ch, size);
        glyphs.push((cursor_x, m, bmp));
        cursor_x += m.advance_width;
    }
    draw_glyphs(rgba, width, height, start_x, base_y, &glyphs, color);
    cursor_x.ceil() as i32
}

fn draw_glyphs(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    start_x: i32,
    base_y: i32,
    glyphs: &[(f32, fontdue::Metrics, Vec<u8>)],
    color: [u8; 3],
) {
    for (cx, metrics, bitmap) in glyphs {
        let gx = start_x + cx.round() as i32 + metrics.xmin;
        let gy = base_y - metrics.height as i32 - metrics.ymin;
        for row in 0..metrics.height {
            let ty = gy + row as i32;
            if ty < 0 || ty >= height as i32 {
                continue;
            }
            for col in 0..metrics.width {
                let tx = gx + col as i32;
                if tx < 0 || tx >= width as i32 - 8 {
                    continue;
                }
                let cov = bitmap[row * metrics.width + col];
                if cov == 0 {
                    continue;
                }
                blend_px(
                    rgba, width, height, tx, ty, color[0], color[1], color[2], cov,
                );
            }
        }
    }
}

fn blend_px(rgba: &mut [u8], width: u32, height: u32, x: i32, y: i32, r: u8, g: u8, b: u8, a: u8) {
    if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 || a == 0 {
        return;
    }
    let idx = ((y as u32 * width + x as u32) * 4) as usize;
    let cov = a as f32 / 255.0;
    let inv = 1.0 - cov;
    rgba[idx] = (rgba[idx] as f32 * inv + r as f32 * cov).round() as u8;
    rgba[idx + 1] = (rgba[idx + 1] as f32 * inv + g as f32 * cov).round() as u8;
    rgba[idx + 2] = (rgba[idx + 2] as f32 * inv + b as f32 * cov).round() as u8;
    rgba[idx + 3] = rgba[idx + 3].max(a);
}

fn draw_line(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
    alpha: u8,
) {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let steps = dx.max(dy).max(1);
    for s in 0..=steps {
        let t = s as f32 / steps as f32;
        let x = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32;
        let y = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32;
        blend_px(
            rgba, width, height, x, y, color[0], color[1], color[2], alpha,
        );
        blend_px(
            rgba,
            width,
            height,
            x,
            y + 1,
            color[0],
            color[1],
            color[2],
            alpha / 2,
        );
    }
}

fn load_system_font() -> Option<Font> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(out) = Command::new("fc-match")
        .args(["sans-serif:lang=zh", "-f", "%{file}"])
        .output()
    {
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                candidates.push(PathBuf::from(p));
            }
        }
    }

    for fallback in [
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/wenquanyi/wqy-microhei/wqy-microhei.ttc",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ] {
        candidates.push(PathBuf::from(fallback));
    }

    for path in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            if let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) {
                return Some(font);
            }
        }
    }
    None
}
