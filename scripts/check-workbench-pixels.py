"""Check WebGL readbacks from check-workbench.mjs. Requires Pillow and NumPy."""
import csv
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

base = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("src-tauri/target/verification")
out = base / "workbench"


def load(path):
    return np.asarray(Image.open(path).convert("RGB"), dtype=np.float32)


def sample(texture, u, v):
    # Match WebGL's LINEAR sampling at texel centres with CLAMP_TO_EDGE.
    h, w = texture.shape[:2]
    x, y = (u * w - 0.5).clip(0, w - 1), (v * h - 0.5).clip(0, h - 1)
    i, j = x.astype(int), y.astype(int)
    ii, jj = (i + 1).clip(max=w - 1), (j + 1).clip(max=h - 1)
    fx, fy = (x - i)[..., None], (y - j)[..., None]
    top = texture[j, i] * (1 - fx) + texture[j, ii] * fx
    bottom = texture[jj, i] * (1 - fx) + texture[jj, ii] * fx
    return top * (1 - fy) + bottom * fy


def display_error(screen, original, result):
    h, w = screen.shape[:2]
    rh, rw = result.shape[:2]
    scale = min(w / rw, h / rh)
    u = ((np.arange(w) + 0.5 - w / 2) / (rw * scale) + 0.5)[None, :]
    v = ((np.arange(h) + 0.5 - h / 2) / (rh * scale) + 0.5)[:, None]
    inside = (u >= 0) & (u <= 1) & (v >= 0) & (v <= 1)
    expected = np.where((u < 0.5)[..., None], sample(original, u, v), sample(result, u, v))
    error = np.abs(screen - expected)
    assert np.max(np.abs(screen[~inside] - [11, 14, 19]), initial=0) <= 1
    return max(float(error[inside & side].mean()) for side in (u < 0.5, u >= 0.5))


def patches(image):
    h, w = image.shape[:2]
    return np.array([
        image[round(141*h/181):round(148*h/181),
              round((20*i+7)*w/321):round((20*i+14)*w/321)].mean(axis=(0, 1))
        for i in range(16)
    ])


def verify():
    log = json.loads((out / "draws.json").read_text())
    original = load(base / "chart.png")
    assert not log["errors"] and len(log["rows"]) >= 46
    assert original.shape == (181, 321, 3)
    measurements = []
    for row in log["rows"]:
        n = row["index"]
        assert row["ok"], row
        image = load(out / f"{n}.png")
        assert image.shape[:2] == (row["h"], row["w"])
        ref = original.copy()
        if row["name"] == "RGB gain":
            ref[:, :, 0] *= 0.5
        h, w = image.shape[:2]
        preview = sample(ref, (np.arange(w)[None, :] + 0.5) / w, (np.arange(h)[:, None] + 0.5) / h)
        corr = np.corrcoef(image.ravel(), preview.ravel())[0, 1]
        shift = float(abs(patches(image) - patches(ref)).max())
        error = display_error(load(out / f"split-{n}.png"), original, image)
        assert error < 1, (n, "split", error)
        if n == 45:  # CRT-Geom curves corners, applies a mask and darkens scanlines.
            assert corr > 0.75 and image[0, 0].max() == 0
            assert image[round(h*0.78):round(h*0.81), w//2].std() > 5
        else:
            assert corr > 0.90 and shift < 5, (n, corr, shift)
        if n == 9:
            assert abs(image - original).max() <= 1
        if n == 6:
            target = log["target"]
            scale = max(1, min(target["width"] // original.shape[1], target["height"] // original.shape[0]))
            assert np.array_equal(image, original.repeat(scale, 0).repeat(scale, 1))
        measurements.append([row["name"], w, h, row["count"], round(float(corr), 5),
                             round(shift, 3), round(error, 4)])
    for i in (14, 15, 16):
        wide = load(out / f"wide-{i}.png")
        assert wide.shape == (66, 4102, 3)
        assert abs(wide[:, :12] - [208, 32, 48]).max() <= 3
        assert abs(wide[:, -12:] - [48, 112, 224]).max() <= 3
    with (out / "pixels.csv").open("w", newline="") as f:
        writer = csv.writer(f)
        writer.writerow(["filter", "width", "height", "passes", "correlation",
                         "patch_max_error", "worst_split_half_mae"])
        writer.writerows(measurements)
    print(f"{len(measurements)} pixel checks and 3 wide ArtCNN checks passed")


if __name__ == "__main__":
    verify()
