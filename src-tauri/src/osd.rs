use fontdue::{Font, FontSettings};
use std::path::PathBuf;
use std::process::Command;

// Native counterpart of the dark shadcn/ui Zinc theme in src/styles/index.css.
const CARD: [u8; 4] = [18, 18, 21, 240];
const BORDER: [u8; 4] = [255, 255, 255, 32];
const FOREGROUND: [u8; 3] = [250, 250, 250];
const SECONDARY: [u8; 3] = [212, 212, 216];
const MUTED: [u8; 3] = [172, 172, 181];
const RADIUS: f32 = 10.0;
const HUD_W: u32 = 304;
const HUD_H: u32 = 128;
const PAD: i32 = 12;
const RIGHT: i32 = HUD_W as i32 - PAD;
const COLUMN: i32 = (RIGHT - PAD) / 4;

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
const LINE: [u8; 3] = [63, 63, 70];

fn card(w: u32, h: u32) -> OsdBitmap {
    let mut rgba = vec![0; (w * h * 4) as usize];
    draw_rounded_card(&mut rgba, w, h, RADIUS, CARD, BORDER);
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
}

impl OsdRenderer {
    pub fn new() -> Self {
        let mut hud_bg = vec![0u8; (HUD_W * HUD_H * 4) as usize];
        draw_rounded_card(&mut hud_bg, HUD_W, HUD_H, RADIUS, CARD, BORDER);
        for x in PAD..RIGHT {
            blend_px(&mut hud_bg, HUD_W, HUD_H, x, 81, 255, 255, 255, 32);
        }
        Self {
            font: load_system_font(),
            hud_bg,
        }
    }

    pub fn render_pill(&self, text: &str, font_size: f32) -> Option<OsdBitmap> {
        let font = self.font.as_ref()?;
        // Toast content may include paths, imported profile names and error messages.
        // Bound the bitmap before rasterizing user-controlled strings.
        let lines: Vec<_> = text.lines().take(8)
            .map(|line| fit_text(font, font_size, line, 640))
            .collect();
        let max_w = lines.iter().map(|line| measure_text(font, font_size, line)).max()?;
        let line_height = (font_size * 1.5).ceil() as i32;
        let width = (max_w + 32) as u32;
        let height = (lines.len() as i32 * line_height + 16) as u32;
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        draw_rounded_card(&mut rgba, width, height, RADIUS, CARD, BORDER);
        for (i, line) in lines.iter().enumerate() {
            let baseline = 8 + i as i32 * line_height + (font_size * 1.1).round() as i32;
            draw_text(font, &mut rgba, width, height, 16, baseline, font_size, line, FOREGROUND);
        }
        Some(OsdBitmap { width, height, rgba })
    }

    pub fn render_notice(&self, text: &str) -> Option<OsdBitmap> {
        self.render_pill(text, 15.0)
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
                    ("保存截图", "F6 / Alt+Shift+S"),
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

    pub fn render_perf_hud(&self, data: &PerfHudData<'_>) -> Option<OsdBitmap> {
        let font = self.font.as_ref()?;
        let mut rgba = self.hud_bg.clone();
        let idle = data.render_fps == 0;
        let sampled = !idle && !data.frametimes_ms.is_empty();
        let interval = if sampled {
            format_ms(data.frametime_ms)
        } else if idle {
            "静止帧".into()
        } else {
            "采样中".into()
        };
        let fps = format_count(data.render_fps);
        let size = if fps.len() > 3 { 21.0 } else { 26.0 };
        let number_width = draw_text(
            font, &mut rgba, HUD_W, HUD_H, PAD, 32, size, &fps,
            if idle { MUTED } else { FOREGROUND },
        );
        let unit_x = PAD + number_width + 4;
        let unit_w = draw_text(font, &mut rgba, HUD_W, HUD_H, unit_x, 31, 12.0, "FPS", MUTED);
        let time_x = RIGHT - measure_text(font, 13.0, &interval);
        draw_text(font, &mut rgba, HUD_W, HUD_H, time_x, 27, 13.0, &interval, SECONDARY);
        let graph_left = (unit_x + unit_w + 10).max(100);
        let graph_right = (time_x - 10).min(RIGHT - 68);
        draw_history(&mut rgba, graph_left, graph_right, if sampled { data.frametimes_ms } else { &[] });

        let low = if sampled { format_count(data.one_pct_low_fps) } else { "—".into() };
        let draw = if idle { "—".into() } else { format_ms(data.draw_ms) };
        let columns = [
            ("1% Low", low),
            ("采集", format_count(data.capture_fps)),
            ("总提交", format_count(data.swap_fps)),
            ("绘制+提交", draw),
        ];
        for (i, (label, value)) in columns.iter().enumerate() {
            let x = PAD + i as i32 * COLUMN;
            draw_text(font, &mut rgba, HUD_W, HUD_H, x, 53, 11.0, label, MUTED);
            let size = if measure_text(font, 14.0, value) > COLUMN { 12.0 } else { 14.0 };
            draw_text(font, &mut rgba, HUD_W, HUD_H, x, 71, size, value, FOREGROUND);
        }

        let resolution = format!(
            "{}×{} → {}×{}", data.src_w, data.src_h, data.dst_w, data.dst_h
        );
        for (y, left, right) in [
            (99, resolution.as_str(), data.backend),
            (117, data.profile_name, data.stage_label),
        ] {
            let right = fit_text(font, 12.0, right, 92);
            let x = RIGHT - measure_text(font, 12.0, &right);
            let left = fit_text(font, 12.0, left, x - PAD - 12);
            draw_text(font, &mut rgba, HUD_W, HUD_H, PAD, y, 12.0, &left, SECONDARY);
            draw_text(font, &mut rgba, HUD_W, HUD_H, x, y, 12.0, &right, MUTED);
        }
        Some(OsdBitmap { width: HUD_W, height: HUD_H, rgba })
    }
}

fn format_count(n: u32) -> String {
    if n > 9999 { "9999+".into() } else { n.to_string() }
}

fn format_ms(ms: f32) -> String {
    if !ms.is_finite() || ms < 0.0 {
        "—".into()
    } else if ms >= 1000.0 {
        format!("{:.1} s", (ms / 1000.0).min(999.9))
    } else {
        format!("{ms:.1} ms")
    }
}

// Keep the 60 Hz reference visible even when a single slow frame sets the scale.
// Draw connected samples so both sparse updates and subpixel spikes are visible.
fn draw_history(rgba: &mut [u8], left: i32, right: i32, samples: &[f32]) {
    let ceiling = samples.iter().copied().fold(33.34, f32::max);
    let y = |ms: f32| 33 - (ms / ceiling * 21.0).clamp(0.0, 21.0).round() as i32;
    let guide = y(1000.0 / 60.0);
    for x in (left..right).step_by(4) {
        blend_px(rgba, HUD_W, HUD_H, x, guide, 255, 255, 255, 65);
    }
    let mut previous = None;
    let span = samples.len().saturating_sub(1).max(1);
    for (i, &ms) in samples.iter().rev().enumerate() {
        let x = right - (i as f32 / span as f32 * (right - left) as f32).round() as i32;
        let point = (x, y(ms));
        let (px, py) = previous.unwrap_or(point);
        draw_line(rgba, HUD_W, HUD_H, px, py, point.0, point.1, FOREGROUND, 220);
        previous = Some(point);
    }
}

/// Fit a single line using the same glyph advances as draw_text.
fn fit_text(font: &Font, size: f32, text: &str, width: i32) -> String {
    let mut line = String::new();
    let mut used = 0.0;
    let dots = font.metrics('…', size).advance_width;
    let mut cut = 0;
    for ch in text.chars().take(512) {
        let ch = if ch.is_control() { ' ' } else { ch };
        used += font.metrics(ch, size).advance_width;
        if used > width as f32 {
            line.truncate(cut);
            if dots <= width as f32 {
                line.push('…');
            }
            return line;
        }
        line.push(ch);
        if used + dots <= width as f32 {
            cut = line.len();
        }
    }
    line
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
                blend_px(rgba, width, height, tx, ty, color[0], color[1], color[2], cov);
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
        blend_px(rgba, width, height, x, y, color[0], color[1], color[2], alpha);
        blend_px(rgba, width, height, x, y + 1, color[0], color[1], color[2], alpha / 2);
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

    // fc-match can choose a Latin-only face even for lang=zh.
    let mut latin = None;
    for path in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            if let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) {
                if font.lookup_glyph_index('帧') != 0 {
                    return Some(font);
                }
                latin.get_or_insert(font);
            }
        }
    }
    latin
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_distinguishes_idle_single_frame_and_spikes() {
        let mut pixels = vec![0; (HUD_W * HUD_H * 4) as usize];
        draw_history(&mut pixels, 100, 220, &[]);
        let idle = pixels.clone();
        draw_history(&mut pixels, 100, 220, &[16.0]);
        assert_ne!(pixels, idle);
        draw_history(&mut pixels, 100, 220, &[16.0, 200.0, 16.0]);
        let peak = (12 * HUD_W as usize + 160) * 4;
        assert!(pixels[peak] > 180);
        assert!(pixels[36 * HUD_W as usize * 4..].iter().all(|&px| px == 0));
    }

    #[test]
    fn imported_profiles_fit_their_column_without_cutting_utf8() {
        let Some(font) = load_system_font() else { return };
        let text = "游戏画面 A B".repeat(60);
        let short = fit_text(&font, 12.0, &text, 150);
        assert!(short.ends_with('…'));
        assert!(measure_text(&font, 12.0, &short) <= 150);
        assert_eq!(fit_text(&font, 12.0, "A\nB", 150), "A B");
        assert_eq!(fit_text(&font, 12.0, "test", 0), "");
    }
}
