use super::{HudCorner, Size2D};

pub(super) type Rect = [f32; 4];

/// Position the performance card first. Keep it anchored during notifications,
/// including on narrow windows where the toast needs a separate row.
pub(super) fn layout(
    canvas: Size2D,
    dpi: f32,
    corner: HudCorner,
    hud: Option<Size2D>,
    toast: Option<Size2D>,
) -> (Option<Rect>, Option<Rect>) {
    let (width, height) = (canvas.width as f32, canvas.height as f32);
    let margin = (16.0 * dpi).min(width.min(height) * 0.05).floor();
    let available = (width - 2.0 * margin, height - 2.0 * margin);
    let fit = |size: Size2D, max_h: f32| {
        let scale = dpi.min(available.0 / size.width as f32).min(max_h / size.height as f32);
        ((size.width as f32 * scale).floor(), (size.height as f32 * scale).floor())
    };
    let top = matches!(corner, HudCorner::TopLeft | HudCorner::TopRight);
    let left = matches!(corner, HudCorner::TopLeft | HudCorner::BottomLeft);
    let card = hud.map(|size| {
        let (w, h) = fit(size, available.1 * 0.6);
        let x = if left { margin } else { width - margin - w };
        let y = if top { margin } else { height - margin - h };
        [x, y, w, h]
    });
    let notice = toast.map(|size| {
        let (mut w, mut h) = fit(size, available.1);
        let mut y = margin;
        if let Some([_, _, cw, ch]) = card {
            let gap = margin * 0.5;
            if (width - w) * 0.5 < margin + cw + gap {
                (w, h) = fit(size, (available.1 - ch - gap).max(0.0));
                if top {
                    y += ch + gap;
                }
            }
        }
        [((width - w) * 0.5).floor(), y, w, h]
    });
    (card, notice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlays_do_not_overlap_or_jump_at_any_corner() {
        let hud = Some(Size2D::new(304, 128));
        for corner in [HudCorner::TopLeft, HudCorner::TopRight, HudCorner::BottomLeft, HudCorner::BottomRight] {
            for canvas in [Size2D::new(240, 120), Size2D::new(800, 450), Size2D::new(3840, 2160)] {
                for scale in [1.0, 1.5, 2.0] {
                    let (a, b) = layout(canvas, scale, corner, hud, Some(Size2D::new(672, 208)));
                    assert_eq!(a, layout(canvas, scale, corner, hud, None).0);
                    let [x, y, w, h] = a.unwrap();
                    let [u, v, s, t] = b.unwrap();
                    assert!(x + w <= u || u + s <= x || y + h <= v || v + t <= y);
                    for [x, y, w, h] in [a.unwrap(), b.unwrap()] {
                        assert!(x >= 0.0 && y >= 0.0 && w > 0.0 && h > 0.0);
                        assert!(x + w <= canvas.width as f32 && y + h <= canvas.height as f32);
                    }
                }
            }
        }
    }
}
