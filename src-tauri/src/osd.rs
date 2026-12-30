use fontdue::{Font, FontSettings};
use std::path::PathBuf;
use std::process::Command;

pub struct OsdRenderer {
    font: Option<Font>,
}

pub struct OsdBitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl OsdRenderer {
    pub fn new() -> Self {
        Self {
            font: load_system_font(),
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

        // Measure lines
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
        let height =
            (lines.len() as i32 * line_height + (lines.len() as i32 - 1).max(0) * line_gap + pad_y * 2)
                .max(32) as u32;

        let mut rgba = vec![0u8; (width * height * 4) as usize];
        let radius = 10.0f32;
        let wf = width as f32;
        let hf = height as f32;

        // Draw rounded obsidian pill with subtle celadon hairline border
        for y in 0..height {
            for x in 0..width {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let dx = (px - wf * 0.5).abs() - (wf * 0.5 - radius);
                let dy = (py - hf * 0.5).abs() - (hf * 0.5 - radius);
                let dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;

                let coverage = (0.5 - dist).clamp(0.0, 1.0);
                if coverage <= 0.0 {
                    continue;
                }
                let border = (1.0 - (dist + 0.85).abs()).clamp(0.0, 1.0);
                let bg_r = 16.0 * (1.0 - border * 0.35) + 142.0 * (border * 0.35);
                let bg_g = 22.0 * (1.0 - border * 0.35) + 232.0 * (border * 0.35);
                let bg_b = 30.0 * (1.0 - border * 0.35) + 202.0 * (border * 0.35);
                let bg_a = 226.0 * coverage;

                let idx = ((y * width + x) * 4) as usize;
                rgba[idx] = bg_r.round().clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = bg_g.round().clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = bg_b.round().clamp(0.0, 255.0) as u8;
                rgba[idx + 3] = bg_a.round().clamp(0.0, 255.0) as u8;
            }
        }

        // Composite text in luminous celadon-white (#d8fbf0)
        let baseline_offset = (font_size * 0.96).round() as i32;
        for (li, glyphs) in line_glyphs.iter().enumerate() {
            let base_y = pad_y + li as i32 * (line_height + line_gap) + baseline_offset;
            for (cx, metrics, bitmap) in glyphs {
                let gx = pad_x + cx.round() as i32 + metrics.xmin;
                let gy = base_y - metrics.height as i32 - metrics.ymin;
                for row in 0..metrics.height {
                    let ty = gy + row as i32;
                    if ty < 0 || ty >= height as i32 {
                        continue;
                    }
                    for col in 0..metrics.width {
                        let tx = gx + col as i32;
                        if tx < 0 || tx >= width as i32 {
                            continue;
                        }
                        let cov = bitmap[row * metrics.width + col] as f32 / 255.0;
                        if cov <= 0.001 {
                            continue;
                        }
                        let idx = ((ty as u32 * width + tx as u32) * 4) as usize;
                        let inv = 1.0 - cov;
                        rgba[idx] = (rgba[idx] as f32 * inv + 216.0 * cov).round() as u8;
                        rgba[idx + 1] = (rgba[idx + 1] as f32 * inv + 251.0 * cov).round() as u8;
                        rgba[idx + 2] = (rgba[idx + 2] as f32 * inv + 240.0 * cov).round() as u8;
                        rgba[idx + 3] = rgba[idx + 3].max((cov * 255.0) as u8);
                    }
                }
            }
        }

        Some(OsdBitmap {
            width,
            height,
            rgba,
        })
    }
}

fn load_system_font() -> Option<Font> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    // Ask fontconfig for best Chinese sans font first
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
