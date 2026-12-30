use fontdue::{Font, FontSettings};
use std::path::PathBuf;
use std::process::Command;

const HUD_W: u32 = 316;
const HUD_H: u32 = 114;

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

impl OsdRenderer {
    pub fn new() -> Self {
        let mut hud_bg = vec![0u8; (HUD_W * HUD_H * 4) as usize];
        draw_rounded_card(
            &mut hud_bg,
            HUD_W,
            HUD_H,
            12.0,
            [10, 12, 16, 218],
            [255, 255, 255, 42],
        );
        // Pre-bake the sparkline background.
        let gx: i32 = 14;
        let gy: i32 = 46;
        let gw: i32 = HUD_W as i32 - 28;
        let gh: i32 = 28;
        for y in gy..gy + gh {
            for x in gx..gx + gw {
                blend_px(&mut hud_bg, HUD_W, HUD_H, x, y, 255, 255, 255, 10);
            }
        }
        Self {
            font: load_system_font(),
            hud_bg,
        }
    }

    pub fn render_pill(&self, text: &str, font_size: f32) -> Option<OsdBitmap> {
        let font = self.font.as_ref()?;
        let lines: Vec<&str> = text.lines().collect();
        if lines.is_empty() {
            return None;
        }

        let pad_x: i32 = 18;
        let pad_y: i32 = 12;
        let line_gap: i32 = 6;
        let line_height = (font_size * 1.32).ceil() as i32;

        let mut line_glyphs = Vec::with_capacity(lines.len());
        let mut max_w: i32 = 0;

        for line in &lines {
            let mut cursor_x: f32 = 0.0;
            let mut glyphs = Vec::new();
            for ch in line.chars() {
                let (metrics, bitmap) = font.rasterize(ch, font_size);
                glyphs.push((cursor_x, metrics, bitmap));
                cursor_x += metrics.advance_width;
            }
            max_w = max_w.max(cursor_x.ceil() as i32);
            line_glyphs.push(glyphs);
        }

        let width = (max_w + pad_x * 2).max(32) as u32;
        let height = (lines.len() as i32 * line_height
            + (lines.len() as i32 - 1).max(0) * line_gap
            + pad_y * 2)
            .max(32) as u32;

        let mut rgba = vec![0u8; (width * height * 4) as usize];
        draw_rounded_card(&mut rgba, width, height, 10.0, [14, 18, 24, 224], [142, 232, 202, 95]);

        let baseline_offset = (font_size * 0.96).round() as i32;
        for (li, glyphs) in line_glyphs.iter().enumerate() {
            let base_y = pad_y + li as i32 * (line_height + line_gap) + baseline_offset;
            draw_glyphs(
                &mut rgba,
                width,
                height,
                pad_x,
                base_y,
                glyphs,
                [226, 248, 241],
            );
        }

        Some(OsdBitmap {
            width,
            height,
            rgba,
        })
    }

    pub fn render_perf_hud(&self, data: &PerfHudData<'_>) -> Option<OsdBitmap> {
        let font = self.font.as_ref()?;
        let width: u32 = HUD_W;
        let height: u32 = HUD_H;
        let mut rgba = self.hud_bg.clone();

        // Accent color based on active frametime / FPS stability
        let accent: [u8; 3] = if data.frametimes_ms.is_empty() {
            [148, 163, 184] // slate idle
        } else if data.frametime_ms <= 18.5 {
            [134, 239, 172] // emerald smooth
        } else if data.frametime_ms <= 34.0 {
            [251, 191, 36] // amber
        } else {
            [248, 113, 113] // rose lag
        };

        // Top subtle accent bar (3px left pill)
        for y in 14..38 {
            for x in 13..16 {
                blend_px(&mut rgba, width, height, x, y, accent[0], accent[1], accent[2], 235);
            }
        }

        // Row 1 Left: Big FPS number + "FPS"
        let fps_str = format!("{:>3}", data.render_fps);
        let fps_w = draw_text(font, &mut rgba, width, height, 23, 35, 24.0, &fps_str, accent);
        draw_text(
            font,
            &mut rgba,
            width,
            height,
            23 + fps_w + 5,
            34,
            11.5,
            "FPS",
            [156, 168, 184],
        );

        // Row 1 Right: Frame interval and wall time spent drawing and swapping.
        let ms_str = if data.frametime_ms > 0.0 {
            format!("{:.1} ms", data.frametime_ms)
        } else if data.render_fps > 0 {
            "采样中".into()
        } else {
            "静止帧".into()
        };
        let low_str = if data.frametimes_ms.is_empty() {
            "1% Low —".into()
        } else {
            format!(
                "绘制+提交 {:.1}ms · 1% Low {}",
                data.draw_ms, data.one_pct_low_fps
            )
        };
        let ms_w = measure_text(font, 13.5, &ms_str);
        draw_text(
            font,
            &mut rgba,
            width,
            height,
            width as i32 - 14 - ms_w,
            23,
            13.5,
            &ms_str,
            [236, 242, 248],
        );
        let low_w = measure_text(font, 10.5, &low_str);
        draw_text(
            font,
            &mut rgba,
            width,
            height,
            width as i32 - 14 - low_w,
            38,
            10.5,
            &low_str,
            [148, 163, 184],
        );

        // Scale the 60 Hz guide with the data so frames slower than 35 ms stay visible.
        let gx: i32 = 14;
        let gy: i32 = 46;
        let gw: i32 = width as i32 - 28;
        let gh: i32 = 28;

        if !data.frametimes_ms.is_empty() {
            let max_ms = data.frametimes_ms.iter().copied().fold(35.0, f32::max);
            let plot_y = |ms: f32| gy + gh - 2 - (ms / max_ms * (gh - 4) as f32).round() as i32;
            let guide = plot_y(1000.0 / 60.0);
            for x in (gx..gx + gw).step_by(4) {
                blend_px(&mut rgba, width, height, x, guide, 255, 255, 255, 28);
                blend_px(&mut rgba, width, height, x + 1, guide, 255, 255, 255, 28);
            }
            let count = data.frametimes_ms.len();
            let mut prev: Option<(i32, i32)> = None;
            for (i, &ms) in data.frametimes_ms.iter().enumerate() {
                let t = if count > 1 {
                    i as f32 / (count - 1) as f32
                } else {
                    1.0
                };
                let x = gx + (t * (gw - 1) as f32).round() as i32;
                let y = plot_y(ms);

                // Vertical soft gradient fill under curve
                for fy in y..gy + gh {
                    let fade = 1.0 - (fy - y) as f32 / gh as f32;
                    let a = (fade * 58.0).round() as u8;
                    blend_px(
                        &mut rgba, width, height, x, fy, accent[0], accent[1], accent[2], a,
                    );
                }
                if let Some((px, py)) = prev {
                    draw_line(&mut rgba, width, height, px, py, x, y, accent, 235);
                }
                prev = Some((x, y));
            }
        }

        // Row 3: Backend + Resolution + Stage
        let meta_line = format!(
            "{} · {}×{}→{}×{} · {}",
            data.backend, data.src_w, data.src_h, data.dst_w, data.dst_h, data.stage_label
        );
        draw_text(
            font,
            &mut rgba,
            width,
            height,
            14,
            90,
            11.0,
            &meta_line,
            [203, 213, 225],
        );

        // Row 4: Capture / Swap + Profile Name
        let sub_line = format!(
            "采集 {}  总提交 {}  ·  {}",
            data.capture_fps, data.swap_fps, data.profile_name
        );
        draw_text(
            font,
            &mut rgba,
            width,
            height,
            14,
            105,
            10.5,
            &sub_line,
            [138, 152, 170],
        );

        Some(OsdBitmap {
            width,
            height,
            rgba,
        })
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

    for path in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            if let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) {
                return Some(font);
            }
        }
    }
    None
}
