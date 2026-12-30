#!/usr/bin/env python3
"""
Convert upstream Magpie HLSL and ArtCNN GLSL neural shaders into unified
OpenGL 3.3 Core / WebGL2 ES 3.00 multi-pass MRT fragment shader graphs for Sumi.

Validates 100% of generated passes with `glslangValidator -S frag --stdin` in
both `#version 330 core` and `#version 300 es` profiles.
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "src-tauri" / "shaders" / "neural"
OUT_RS = ROOT / "src-tauri" / "src" / "neural_graphs.rs"

DEFAULT_REPOS = Path(
    os.environ.get(
        "SUMI_UPSTREAM_REPOS",
        "/home/Dreemurr/.gemini/antigravity/brain/5a0d18cc-5709-40b3-9cf4-7dbe6853e059/scratch/repos",
    )
)
MAGPIE_FX = DEFAULT_REPOS / "Magpie" / "src" / "Effects"
ARTCNN_GLSL = DEFAULT_REPOS / "ArtCNN" / "GLSL"


@dataclass
class PassSpec:
    inputs: list[str]   # "INPUT" or temp slot name like "t0"
    outputs: list[str]  # empty => final OUTPUT; else temp slot names
    size_mode: str      # "Input" or "Output"
    glsl: str


@dataclass
class ModelGraph:
    const_name: str
    slug: str
    passes: list[PassSpec]
    peak_temps: int


def fmt_num(s: str) -> str:
    s = s.strip().rstrip("fF")
    v = float(s)
    if v == 0.0:
        return "0."
    out = f"{v:.6g}"
    if "." not in out and "e" not in out and "E" not in out:
        out += "."
    return out


def fmt_floats_in_expr(expr: str) -> str:
    return re.sub(
        r"(?<![A-Za-z0-9_])(-?(?:\d+\.\d*|\.\d+|\d+[eE][+-]?\d+)(?:[eE][+-]?\d+)?)[fF]?(?![A-Za-z0-9_])",
        lambda m: fmt_num(m.group(1)),
        expr,
    )


def clean_args_list(s: str) -> str:
    nums = [fmt_num(x) for x in s.split(",") if x.strip()]
    return ",".join(nums)


# ---------------------------------------------------------------------------
# Helpers for common GLSL snippets
# ---------------------------------------------------------------------------

BT601_YUV_HELPERS = """
vec3 yuv2rgb_bt601(float y, vec2 uv_c) {
  return clamp(vec3(
    y - 0.00093 * uv_c.x + 1.401687 * uv_c.y,
    y - 0.3437  * uv_c.x - 0.71417  * uv_c.y,
    y + 1.77216 * uv_c.x + 0.00099  * uv_c.y
  ), 0.0, 1.0);
}
vec2 rgb2uv_bt601(vec3 c) {
  return vec2(dot(c, vec3(-0.169, -0.331, 0.5)), dot(c, vec3(0.5, -0.419, -0.081)));
}
"""

BT709_YUV_HELPERS = """
vec3 merge_luma_bt709(float y, vec3 rgb) {
  // Preserve the predicted Y even at saturated edges. Clamping channels
  // independently changes Y and introduces a hue shift at the gamut boundary.
  vec3 chroma = rgb - vec3(dot(rgb, vec3(0.2126, 0.7152, 0.0722)));
  float hi = max(max(chroma.r, chroma.g), chroma.b);
  float lo = min(min(chroma.r, chroma.g), chroma.b);
  float scale = 1.0;
  if (hi > 1.0 - y) scale = (1.0 - y) / hi;
  if (-lo > y) scale = min(scale, y / -lo);
  return clamp(vec3(y) + scale * chroma, 0.0, 1.0);
}
"""


def tex_fetch_helper(tex_count: int) -> str:
    lines = ["ivec2 _sz = textureSize(u_t0, 0);", "ivec2 _p = ivec2(gl_FragCoord.xy);"]
    return "\n".join(lines)


def tf(u_idx: int, dx: int, dy: int) -> str:
    if dx == 0 and dy == 0:
        return f"texelFetch(u_t{u_idx}, clamp(_p, ivec2(0), _sz - 1), 0)"
    return f"texelFetch(u_t{u_idx}, clamp(_p + ivec2({dx}, {dy}), ivec2(0), _sz - 1), 0)"


# ---------------------------------------------------------------------------
# 1. CuNNy2 HLSL Converter
# ---------------------------------------------------------------------------

def convert_cunny(path: Path, const_name: str, slug: str) -> ModelGraph:
    txt = path.read_text()
    raw_passes = re.split(r"//!PASS\s+\d+", txt)[1:]
    passes: list[PassSpec] = []

    for idx, ptxt in enumerate(raw_passes):
        in_names = [x.strip() for x in re.search(r"//!IN\s+(.+)", ptxt).group(1).split(",")]
        out_names = [x.strip() for x in re.search(r"//!OUT\s+(.+)", ptxt).group(1).split(",")]
        is_final = out_names == ["OUTPUT"]

        # Parse #define L{k}(x, y) lines
        l_defs: dict[int, tuple[str, str]] = {}  # k -> (tex_name, mode: 'luma'|'rgb'|'vec4')
        for m in re.finditer(r"#define\s+L(\d+)\(x,\s*y\)\s+(.+)", ptxt):
            k = int(m.group(1))
            rhs = m.group(2).strip()
            tm = re.search(r"O\((\w+),\s*x,\s*y\)", rhs)
            assert tm, f"Unexpected L macro in {path}: {rhs}"
            tname = tm.group(1)
            if "0.299" in rhs:
                l_defs[k] = (tname, "luma")
            elif ".rgb" in rhs:
                l_defs[k] = (tname, "rgb")
            else:
                l_defs[k] = (tname, "vec4")

        # For final pass, split into 1x conv + 2x shuffle
        conv_inputs = [n for n in in_names if not (is_final and n == "INPUT")]
        in_map = {n: i for i, n in enumerate(conv_inputs)}

        # Find all r{n} accumulators
        decl_m = re.search(r"V4\s+(r0[^;]*);", ptxt)
        r_names = re.findall(r"\b(r\d+)\b", decl_m.group(1))
        num_r = len(r_names)

        # Build body lines
        body: list[str] = ["void main() {", "  ivec2 _sz = textureSize(u_t0, 0);", "  ivec2 _p = ivec2(gl_FragCoord.xy);"]
        # Declare s variables if needed
        s_decl_m = re.search(r"(MF|V3|V4)\s+(s0_0_0[^;]*);", ptxt)
        s_type_hlsl = s_decl_m.group(1)
        s_type = {"MF": "float", "V3": "vec3", "V4": "vec4"}[s_type_hlsl]
        s_vars = [x.strip() for x in s_decl_m.group(2).split(",")]
        body.append(f"  {s_type} " + ", ".join(s_vars) + ";")
        for rn in r_names:
            body.append(f"  vec4 {rn} = vec4(0.0);")

        # Process statements in Pass function
        func_m = re.search(r"void\s+Pass\d+\([^)]*\)\s*\{(.*)\}", ptxt, re.S)
        func_body = func_m.group(1)

        for raw_line in func_body.splitlines():
            line = raw_line.strip()
            if not line:
                continue
            # Bias initialization: r0 = V4(...);
            bm = re.match(r"^(r\d+)\s*=\s*V4\(([^)]+)\);$", line)
            if bm:
                body.append(f"  {bm.group(1)} = vec4({clean_args_list(bm.group(2))});")
                continue
            # Sampling lines: s0_0_0 = L0(-1.0, -1.0); s0_0_1 = ...
            if re.match(r"^s\d+_\d+_\d+\s*=\s*L\d+\(", line):
                stmts = []
                for sm in re.finditer(r"(s\d+_\d+_\d+)\s*=\s*L(\d+)\(([-\d.]+),\s*([-\d.]+)\);", line):
                    sv, lk, sx, sy = sm.group(1), int(sm.group(2)), int(float(sm.group(3))), int(float(sm.group(4)))
                    tname, mode = l_defs[lk]
                    u_idx = in_map[tname]
                    fetch = tf(u_idx, sx, sy)
                    if mode == "luma":
                        stmts.append(f"{sv} = dot(vec3(0.299, 0.587, 0.114), {fetch}.rgb);")
                    elif mode == "rgb":
                        stmts.append(f"{sv} = {fetch}.rgb;")
                    else:
                        stmts.append(f"{sv} = {fetch};")
                body.append("  " + " ".join(stmts))
                continue
            # mad(scalar, V4(...), rN)
            mm = re.match(r"^(r\d+)\s*=\s*mad\((s\d+_\d+_\d+),\s*V4\(([^)]+)\),\s*(r\d+)\);$", line)
            if mm:
                body.append(f"  {mm.group(1)} += {mm.group(2)} * vec4({clean_args_list(mm.group(3))});")
                continue
            # MulAdd(s, M4/M3x4(...), rN)
            ma = re.match(r"^(r\d+)\s*=\s*MulAdd\((s\d+_\d+_\d+),\s*(M4|M3x4)\(([^)]+)\),\s*(r\d+)\);$", line)
            if ma:
                mtype = "mat4" if ma.group(3) == "M4" else "mat3x4"
                body.append(f"  {ma.group(1)} += {mtype}({clean_args_list(ma.group(4))}) * {ma.group(2)};")
                continue
            # ReLU: r0 = max(r0, 0.0);
            rm = re.match(r"^(r\d+)\s*=\s*max\((r\d+),\s*0\.0\);$", line)
            if rm:
                body.append(f"  {rm.group(1)} = max({rm.group(2)}, vec4(0.0));")
                continue

        if not is_final:
            for oi, _ in enumerate(out_names):
                body.append(f"  u_o{oi} = {r_names[oi]};")
            body.append("}")
            passes.append(PassSpec(inputs=conv_inputs, outputs=out_names, size_mode="Input", glsl="\n".join(body) + "\n"))
        else:
            # Emit 1x conv outputting r0..r{num_r-1} into fresh temp slots _shuf0..
            shuf_slots = [f"_shuf{k}" for k in range(num_r)]
            for oi in range(num_r):
                body.append(f"  u_o{oi} = {r_names[oi]};")
            body.append("}")
            passes.append(PassSpec(inputs=conv_inputs, outputs=shuf_slots, size_mode="Input", glsl="\n".join(body) + "\n"))

            # Emit 2x shuffle pass
            if num_r == 1:
                # YUV luma residual
                shuf_glsl = BT601_YUV_HELPERS + """
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int k = (p.x & 1) + 2 * (p.y & 1);
  vec2 uv_s = (vec2(p) + 0.5) / u_dstSize;
  vec3 rgb = texture(u_t0, uv_s).rgb;
  float y = dot(rgb, vec3(0.299, 0.587, 0.114));
  vec2 uvc = rgb2uv_bt601(rgb);
  float delta = texelFetch(u_t1, clamp(p / 2, ivec2(0), textureSize(u_t1, 0) - 1), 0)[k];
  u_o0 = vec4(yuv2rgb_bt601(clamp(y + delta, 0.0, 1.0), uvc), 1.0);
}
"""
            else:
                assert num_r == 3
                shuf_glsl = """void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int k = (p.x & 1) + 2 * (p.y & 1);
  ivec2 lp = clamp(p / 2, ivec2(0), textureSize(u_t1, 0) - 1);
  vec2 uv_s = (vec2(p) + 0.5) / u_dstSize;
  vec3 delta = vec3(
    texelFetch(u_t1, lp, 0)[k],
    texelFetch(u_t2, lp, 0)[k],
    texelFetch(u_t3, lp, 0)[k]
  );
  u_o0 = vec4(clamp(texture(u_t0, uv_s).rgb + delta, 0.0, 1.0), 1.0);
}
"""
            passes.append(PassSpec(inputs=["INPUT"] + shuf_slots, outputs=[], size_mode="Output", glsl=shuf_glsl))

    return finalize_slots(const_name, slug, passes)


# ---------------------------------------------------------------------------
# 2. ArtCNN GLSL Converter (C4F16 / DS / DN)
# ---------------------------------------------------------------------------

def convert_artcnn(path: Path, const_name: str, slug: str) -> ModelGraph:
    txt = path.read_text()
    raw_passes = txt.split("//!DESC ")[1:]
    assert len(raw_passes) == 8, f"Expected 8 passes in {path}, got {len(raw_passes)}"

    passes: list[PassSpec] = []

    for idx, ptxt in enumerate(raw_passes):
        binds = re.findall(r"//!BIND\s+(\S+)", ptxt)
        saves = re.findall(r"//!SAVE\s+(\S+)", ptxt)

        if idx == 7:
            # Depth-to-Space + BT.709 chroma merge
            shuf_glsl = BT709_YUV_HELPERS + """
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int k = (p.x & 1) + 2 * (p.y & 1);
  ivec2 lp = clamp(p / 2, ivec2(0), textureSize(u_t1, 0) - 1);
  float y = clamp(texelFetch(u_t1, lp, 0)[k], 0.0, 1.0);
  vec2 uv_s = (vec2(p) + 0.5) / u_dstSize;
  vec3 rgb = texture(u_t0, uv_s).rgb;
  u_o0 = vec4(merge_luma_bt709(y, rgb), 1.0);
}
"""
            passes.append(PassSpec(inputs=["INPUT", "conv2d_6"], outputs=[], size_mode="Output", glsl=shuf_glsl))
            continue

        # Determine MRT inputs & outputs
        if idx == 0:
            in_slots = ["INPUT"]
            out_slots = [f"conv2d_{c}" for c in range(4)]
        elif idx == 6:
            # Skip connection: conv2d + conv2d_5
            in_slots = [f"conv2d_5_{c}" for c in range(4)] + [f"conv2d_{c}" for c in range(4)]
            out_slots = ["conv2d_6"]
        else:
            prev = binds[0]
            cur = saves[0]
            in_slots = [f"{prev}_{c}" for c in range(4)]
            out_slots = [f"{cur}_{c}" for c in range(4)]

        body: list[str] = ["void main() {", "  ivec2 _sz = textureSize(u_t0, 0);", "  ivec2 _p = ivec2(gl_FragCoord.xy);"]

        # Parse bias initializations: V4 result0 = V4(...);
        for bm in re.finditer(r"V4\s+(result\d+)\s*=\s*V4\(([^)]+)\);", ptxt):
            body.append(f"  vec4 {bm.group(1)} = vec4({clean_args_list(bm.group(2))});")

        # Parse inp declarations and emit exact texelFetch loads
        for im in re.finditer(r"const\s+(F|V4)\s+(inp_(\d+)_(\d+)_(\d+))\s*=", ptxt):
            vtype = "float" if im.group(1) == "F" else "vec4"
            vname = im.group(2)
            c = int(im.group(3))
            dx = int(im.group(4)) - 1
            dy = int(im.group(5)) - 1
            if idx == 0:
                body.append(f"  float {vname} = dot({tf(0, dx, dy)}.rgb, vec3(0.2126, 0.7152, 0.0722));")
            elif idx == 6:
                body.append(f"  vec4 {vname} = {tf(c, dx, dy)} + {tf(c + 4, dx, dy)};")
            else:
                body.append(f"  vec4 {vname} = {tf(c, dx, dy)};")

        # Parse accumulation lines:
        # idx==0: result0 += V4(...) * inp_0_0_0;
        # idx>=1: result0 += M4(...) * inp_0_0_0;
        for line in ptxt.splitlines():
            s = line.strip()
            m0 = re.match(r"^(result\d+)\s*\+=\s*V4\(([^)]+)\)\s*\*\s*(inp_\d+_\d+_\d+);$", s)
            if m0:
                body.append(f"  {m0.group(1)} += vec4({clean_args_list(m0.group(2))}) * {m0.group(3)};")
                continue
            m1 = re.match(r"^(result\d+)\s*\+=\s*M4\(([^)]+)\)\s*\*\s*(inp_\d+_\d+_\d+);$", s)
            if m1:
                body.append(f"  {m1.group(1)} += mat4({clean_args_list(m1.group(2))}) * {m1.group(3)};")
                continue
            mr = re.match(r"^(result\d+)\s*=\s*max\((result\d+),\s*V4\(0\.0\)\);$", s)
            if mr:
                body.append(f"  {mr.group(1)} = max({mr.group(2)}, vec4(0.0));")
                continue

        # Preserve inline ReLU when mapping ArtCNN's packed 2x2 image stores to MRTs.
        stores = re.findall(
            r"imageStore\(\s*out_image\s*,\s*output_base\s*\+\s*"
            r"ivec2\(\s*([01])\s*,\s*([01])\s*\)\s*,\s*([^;]+)\);",
            ptxt,
        )
        outputs = {}
        for x, y, expr in stores:
            slot = int(y) * 2 + int(x)
            expr = re.sub(r"\s+", "", expr)
            if expr == f"result{slot}":
                outputs[slot] = expr
            elif expr == f"max(result{slot},V4(0.0))":
                outputs[slot] = f"max(result{slot}, vec4(0.0))"
            else:
                raise ValueError(f"{path} pass {idx}: unsupported imageStore value {expr}")
        if len(stores) != len(out_slots) or set(outputs) != set(range(len(out_slots))):
            raise ValueError(f"{path} pass {idx}: unexpected ArtCNN output layout")
        for oi in range(len(out_slots)):
            body.append(f"  u_o{oi} = {outputs[oi]};")
        body.append("}")
        passes.append(PassSpec(inputs=in_slots, outputs=out_slots, size_mode="Input", glsl="\n".join(body) + "\n"))

    return finalize_slots(const_name, slug, passes)


# ---------------------------------------------------------------------------
# 3. Generic Magpie HLSL Conv Pass Parser (Anime4K L/M/GAN, FSRCNNX, k7)
# ---------------------------------------------------------------------------

OFFSET_3X3_AB = {
    "a": (-1, -1), "b": (-1, 0), "c": (-1, 1),
    "d": (0, -1),  "e": (0, 0),  "f": (0, 1),
    "g": (1, -1),  "h": (1, 0),  "i": (1, 1),
}
OFFSET_3X3_TL = {
    "tl": (-1, -1), "ml": (-1, 0), "bl": (-1, 1),
    "tc": (0, -1),  "mc": (0, 0),  "bc": (0, 1),
    "tr": (1, -1),  "mr": (1, 0),  "br": (1, 1),
}


def parse_acnet_arrays(ptxt: str) -> dict[str, list[float]]:
    arrays: dict[str, list[float]] = {}
    for m in re.finditer(r"const\s+static\s+MF4?\s+(\w+)(?:\[[^\]]+\])?\s*=\s*\{([^}]+)\};", ptxt, re.S):
        name = m.group(1)
        vals = [float(x.strip().rstrip("fF")) for x in m.group(2).split(",") if x.strip()]
        arrays[name] = vals
    return arrays


def eval_acnet_index(expr: str, arrays: dict[str, list[float]]) -> str:
    # Replace array[arithmetic] with float literal
    def repl(m):
        aname = m.group(1)
        idx_expr = m.group(2)
        idx = eval(idx_expr, {"__builtins__": {}}, {})
        return fmt_num(str(arrays[aname][idx]))

    return re.sub(r"\b(\w+)\[([^\]]+)\]", repl, expr)


def convert_magpie_cnn(path: Path, const_name: str, slug: str, family: str) -> ModelGraph:
    txt = path.read_text()
    raw_passes = re.split(r"//!PASS\s+\d+", txt)[1:]
    passes: list[PassSpec] = []

    for idx, ptxt in enumerate(raw_passes):
        in_names = [x.strip() for x in re.search(r"//!IN\s+(.+)", ptxt).group(1).split(",")]
        out_names = [x.strip() for x in re.search(r"//!OUT\s+(.+)", ptxt).group(1).split(",")]
        is_final = out_names == ["OUTPUT"]
        arrays = parse_acnet_arrays(ptxt) if family == "acnet" else {}

        # Detect if this final pass is a 2x depth-to-space pass vs 1x direct output vs 2x linear conv (GAN Pass 7)
        is_2x_shuffle = is_final and (
            "++gxy.x;" in ptxt or "destPos = gxy + uint2(i, j)" in ptxt
        )
        is_2x_direct_conv = is_final and (not is_2x_shuffle) and ("GetOutputSize()" in ptxt)

        if is_2x_shuffle:
            conv_inputs = [n for n in in_names if n != "INPUT"]
        else:
            conv_inputs = list(in_names)
        in_map = {n: i for i, n in enumerate(conv_inputs)}

        body: list[str] = ["void main() {"]
        if is_2x_direct_conv:
            body.append("  vec2 _opt = 1.0 / u_dstSize;")
            body.append("  vec2 _pos = (floor(gl_FragCoord.xy) + 0.5) * _opt;")
        else:
            body.append("  ivec2 _sz = textureSize(u_t0, 0);")
            body.append("  ivec2 _p = ivec2(gl_FragCoord.xy);")

        # Identify which sampling style this pass uses
        # Case A: FSRCNNX Pass 1 (5x5 luma from INPUT)
        if family == "fsrcnnx" and idx == 0:
            for x in range(5):
                for y in range(5):
                    body.append(
                        f"  float s_{x}_{y} = dot(vec3(0.299, 0.587, 0.114), {tf(0, x - 2, y - 2)}.rgb);"
                    )
        # Case B: Pass using src[i +/- 1][j +/- 1] (Anime4K, k7, ACNet)
        elif "src[i - 1][j - 1]" in ptxt:
            is_luma_in = "GetLuma(" in ptxt
            is_rgb_in = conv_inputs[0] == "INPUT"
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    vname = f"s_{dx+1}_{dy+1}"
                    if is_luma_in:
                        body.append(
                            f"  float {vname} = dot(vec3(0.299, 0.587, 0.114), {tf(0, dx, dy)}.rgb);"
                        )
                    elif is_rgb_in:
                        body.append(f"  vec3 {vname} = {tf(0, dx, dy)}.rgb;")
                    else:
                        body.append(f"  vec4 {vname} = {tf(0, dx, dy)};")
        else:
            # Parse explicit SampleLevel declarations: MF4 a1 = tex1.SampleLevel(sam, pos + ...);
            for line in ptxt.splitlines():
                ls = line.strip()
                sm = re.match(r"^(?:const\s+)?(MF[34]?)\s+(\w+)\s*=\s*(?:\(MF[34]?\)\s*)?(\w+)\.SampleLevel\((sam1?),\s*(.+?),\s*0\)(\.rgb)?;$", ls)
                if not sm:
                    continue
                vtype = {"MF3": "vec3", "MF4": "vec4", "MF": "float"}[sm.group(1)]
                vname, tname, sampler, coord_expr, swiz = sm.group(2), sm.group(3), sm.group(4), sm.group(5), sm.group(6) or ""
                if tname not in in_map:
                    continue
                u_idx = in_map[tname]
                if is_2x_direct_conv:
                    # Parse offset in units of outputPt
                    dx, dy = 0, 0
                    if "- outputPt" in coord_expr:
                        dx, dy = -1, -1
                    elif "+ outputPt" in coord_expr:
                        dx, dy = 1, 1
                    else:
                        fm = re.search(r"float2\(([^,]+),\s*([^)]+)\)", coord_expr)
                        if fm:
                            dx = -1 if "-outputPt.x" in fm.group(1) else (1 if "outputPt.x" in fm.group(1) else 0)
                            dy = -1 if "-outputPt.y" in fm.group(2) else (1 if "outputPt.y" in fm.group(2) else 0)
                    if dx == 0 and dy == 0:
                        body.append(f"  {vtype} {vname} = texture(u_t{u_idx}, _pos){swiz};")
                    else:
                        body.append(f"  {vtype} {vname} = texture(u_t{u_idx}, _pos + vec2({dx}.0, {dy}.0) * _opt){swiz};")
                else:
                    dx, dy = 0, 0
                    if "- inputPt" in coord_expr:
                        dx, dy = -1, -1
                    elif "+ inputPt" in coord_expr:
                        dx, dy = 1, 1
                    else:
                        fm = re.search(r"float2\(([^,]+),\s*([^)]+)\)", coord_expr)
                        if fm:
                            dx = -1 if "-inputPt.x" in fm.group(1) else (1 if "inputPt.x" in fm.group(1) else 0)
                            dy = -1 if "-inputPt.y" in fm.group(2) else (1 if "inputPt.y" in fm.group(2) else 0)
                    body.append(f"  {vtype} {vname} = {tf(u_idx, dx, dy)}{swiz};")

        # Now parse computation statements inside Pass function
        func_m = re.search(r"void\s+Pass\d+\([^)]*\)\s*\{(.*)\}", ptxt, re.S)
        func_body = func_m.group(1)

        # Track outputs written & already-declared local vars (k7 redeclares `target` in Pass 1)
        written_vars: list[str] = []
        declared_vars: set[str] = set()
        for raw_line in func_body.splitlines():
            line = raw_line.strip()
            if not line or line.startswith("//"):
                continue

            # Replace src[i+dx][j+dy] or src[x][y]
            line = re.sub(
                r"src\[i\s*-\s*1\]\[j\s*-\s*1\]", "s_0_0", line
            )
            line = re.sub(r"src\[i\s*-\s*1\]\[j\]", "s_0_1", line)
            line = re.sub(r"src\[i\s*-\s*1\]\[j\s*\+\s*1\]", "s_0_2", line)
            line = re.sub(r"src\[i\]\[j\s*-\s*1\]", "s_1_0", line)
            line = re.sub(r"src\[i\]\[j\]", "s_1_1", line)
            line = re.sub(r"src\[i\]\[j\s*\+\s*1\]", "s_1_2", line)
            line = re.sub(r"src\[i\s*\+\s*1\]\[j\s*-\s*1\]", "s_2_0", line)
            line = re.sub(r"src\[i\s*\+\s*1\]\[j\]", "s_2_1", line)
            line = re.sub(r"src\[i\s*\+\s*1\]\[j\s*\+\s*1\]", "s_2_2", line)
            if family == "fsrcnnx" and idx == 0:
                line = re.sub(r"src\[(\d+)\]\[(\d+)\]", r"s_\1_\2", line)

            # Expand ACNet array lookups (skip kernelsL10, handled explicitly at end of pass 9)
            if family == "acnet":
                if "kernelsL10" in line:
                    continue
                if "kernels" in line or "bias" in line:
                    for bname, bvals in arrays.items():
                        if bname.startswith("bias") and re.search(rf"\b{bname}\b", line):
                            line = re.sub(rf"\b{bname}\b", "MF4(" + ",".join(fmt_num(str(v)) for v in bvals) + ")", line)
                    line = eval_acnet_index(line, arrays)

            # CReLU temporaries: MF4 na1 = max(-a1, 0); a1 = max(a1, 0);
            m_crelu_decl = re.match(r"^(MF4)\s+(\w+)\s*=\s*max\((-?\w+),\s*0\);$", line)
            if m_crelu_decl:
                body.append(f"  vec4 {m_crelu_decl.group(2)} = max({m_crelu_decl.group(3)}, vec4(0.0));")
                continue
            m_crelu_assign = re.match(r"^(\w+)\s*=\s*max\((\w+),\s*0\);$", line)
            if m_crelu_assign:
                body.append(f"  {m_crelu_assign.group(1)} = max({m_crelu_assign.group(2)}, vec4(0.0));")
                continue
            m_relu_macro = re.match(r"^(\w+)\s*=\s*RELU\((\w+)\);$", line)
            if m_relu_macro:
                body.append(f"  {m_relu_macro.group(1)} = max({m_relu_macro.group(2)}, vec4(0.0));")
                continue
            # PReLU: target = max(target, 0) + MF4(...) * min(target, 0);
            m_prelu = re.match(r"^(\w+)\s*=\s*max\((\w+),\s*0\)\s*\+\s*MF4\(([^)]+)\)\s*\*\s*min\((\w+),\s*0\);$", line)
            if m_prelu:
                body.append(
                    f"  {m_prelu.group(1)} = max({m_prelu.group(2)}, vec4(0.0)) + vec4({clean_args_list(m_prelu.group(3))}) * min({m_prelu.group(4)}, vec4(0.0));"
                )
                continue

            # Variable init with bias: MF4 target1 = MF4(...); or MF3 result = { ... }; or MF4 src7 = { ... };
            m_init1 = re.match(r"^(MF[34])\s+(\w+)\s*=\s*(?:MF[34]\(([^)]+)\)|\{([^}]+)\});$", line)
            if m_init1:
                vtype = "vec4" if m_init1.group(1) == "MF4" else "vec3"
                vname = m_init1.group(2)
                vals = m_init1.group(3) if m_init1.group(3) is not None else m_init1.group(4)
                prefix = "" if vname in declared_vars else f"{vtype} "
                declared_vars.add(vname)
                body.append(f"  {prefix}{vname} = {vtype}({clean_args_list(vals)});")
                continue
            # MF4 target = 0; or target = MF4(...); (k7 Pass 1 reuses `target` without type)
            m_reassign = re.match(r"^(\w+)\s*=\s*MF([34])\(([^)]+)\);$", line)
            if m_reassign and m_reassign.group(1) in declared_vars:
                vtype = f"vec{m_reassign.group(2)}"
                body.append(f"  {m_reassign.group(1)} = {vtype}({clean_args_list(m_reassign.group(3))});")
                continue
            m_init0 = re.match(r"^(MF[34])\s+(\w+)\s*=\s*0(?:\.0)?;$", line)
            if m_init0:
                vtype = "vec4" if m_init0.group(1) == "MF4" else "vec3"
                vname = m_init0.group(2)
                prefix = "" if vname in declared_vars else f"{vtype} "
                declared_vars.add(vname)
                body.append(f"  {prefix}{vname} = {vtype}(0.0);")
                continue

            # Skip residual add: target1 += featureMap1.SampleLevel(sam, pos, 0);
            m_skip = re.match(r"^(\w+)\s*\+=\s*(\w+)\.SampleLevel\(sam,\s*pos,\s*0\);$", line)
            if m_skip:
                u_idx = in_map[m_skip.group(2)]
                body.append(f"  {m_skip.group(1)} += {tf(u_idx, 0, 0)};")
                continue

            # mad(s_x_y, MF4(...), target)
            m_mad = re.match(r"^(\w+)\s*=\s*mad\((s_\d+_\d+),\s*MF4\(([^)]+)\),\s*(\w+)\);$", line)
            if m_mad:
                body.append(f"  {m_mad.group(1)} += {m_mad.group(2)} * vec4({clean_args_list(m_mad.group(3))});")
                continue

            # MulAdd(arg, MF3x4/MF4x4/MF4x3(...), acc)
            m_ma = re.match(
                r"^(\w+)\s*=\s*MulAdd\(([^,]+(?:,\s*0\))?)\s*,\s*(MF3x4|MF4x4|MF4x3)\(([^)]+)\),\s*(\w+)\);$",
                line,
            )
            if m_ma:
                acc = m_ma.group(1)
                arg = m_ma.group(2).strip()
                # Convert max(x, 0) / max(-x, 0) to vec4(0.0)
                arg = re.sub(r"max\(([^,]+),\s*0\)", r"max(\1, vec4(0.0))", arg)
                mtype = {"MF3x4": "mat3x4", "MF4x4": "mat4", "MF4x3": "mat4x3"}[m_ma.group(3)]
                body.append(f"  {acc} += {mtype}({clean_args_list(m_ma.group(4))}) * {arg};")
                continue

            # Output store for non-final pass: tex1[gxy] = target1; or conv2d_1_0[destPos] = target;
            m_store = re.match(r"^(\w+)\[(?:gxy|destPos)\]\s*=\s*(\w+);$", line)
            if m_store and not is_final:
                tname, var = m_store.group(1), m_store.group(2)
                if tname in out_names:
                    oi = out_names.index(tname)
                    body.append(f"  u_o{oi} = {var};")
                    written_vars.append(tname)
                continue

            # Direct final 1x / 2x-conv output: OUTPUT[gxy] = MF4(result + origin, 1); or INPUT.SampleLevel(...)
            if is_final and not is_2x_shuffle and line.startswith("OUTPUT[gxy]"):
                if "origin" in line:
                    body.append("  u_o0 = vec4(clamp(result + origin, 0.0, 1.0), 1.0);")
                else:
                    u_in = in_map["INPUT"]
                    if is_2x_direct_conv:
                        body.append(f"  u_o0 = vec4(clamp(result + texture(u_t{u_in}, _pos).rgb, 0.0, 1.0), 1.0);")
                    else:
                        body.append(f"  u_o0 = vec4(clamp(result + {tf(u_in, 0, 0)}.rgb, 0.0, 1.0), 1.0);")
                continue

        if not is_final:
            assert len(written_vars) == len(out_names), f"{path} pass {idx+1}: expected {out_names}, wrote {written_vars}"
            body.append("}")
            passes.append(PassSpec(inputs=conv_inputs, outputs=out_names, size_mode="Input", glsl="\n".join(body) + "\n"))
        elif is_2x_direct_conv or not is_2x_shuffle:
            body.append("}")
            smode = "Output" if is_2x_direct_conv else "Input"
            passes.append(PassSpec(inputs=conv_inputs, outputs=[], size_mode=smode, glsl="\n".join(body) + "\n"))
        else:
            # Final 2x shuffle pass: split into 1x conv + 2x shuffle!
            if family == "acnet":
                # ACNet Pass 9 also has L10 1x1 conv (8 -> 4 subpixel luma)! Do L10 right here at 1x!
                k10 = arrays["kernelsL10"]
                # index = 0..3 -> subpixel (0,0), (1,0), (0,1), (1,1) since index = j*2+i
                m0 = ",".join(fmt_num(str(k10[c * 4 + k])) for c in range(4) for k in range(4))
                m1 = ",".join(fmt_num(str(k10[(4 + c) * 4 + k])) for c in range(4) for k in range(4))
                body.append(f"  vec4 luma4 = clamp(mat4({m0}) * target1 + mat4({m1}) * target2, vec4(0.0), vec4(1.0));")
                body.append("  u_o0 = luma4;")
                body.append("}")
                passes.append(PassSpec(inputs=conv_inputs, outputs=["_shuf0"], size_mode="Input", glsl="\n".join(body) + "\n"))
                shuf_glsl = BT601_YUV_HELPERS + """
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int k = (p.y & 1) * 2 + (p.x & 1);
  ivec2 lp = clamp(p / 2, ivec2(0), textureSize(u_t1, 0) - 1);
  float y = texelFetch(u_t1, lp, 0)[k];
  vec2 uv_s = (vec2(p) + 0.5) / u_dstSize;
  vec2 uvc = rgb2uv_bt601(texture(u_t0, uv_s).rgb);
  u_o0 = vec4(yuv2rgb_bt601(y, uvc), 1.0);
}
"""
                passes.append(PassSpec(inputs=["INPUT", "_shuf0"], outputs=[], size_mode="Output", glsl=shuf_glsl))
            elif family == "fsrcnnx":
                body.append("  u_o0 = result;")
                body.append("}")
                passes.append(PassSpec(inputs=conv_inputs, outputs=["_shuf0"], size_mode="Input", glsl="\n".join(body) + "\n"))
                shuf_glsl = BT601_YUV_HELPERS + """
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int k = (p.x & 1) * 2 + (p.y & 1);
  ivec2 lp = clamp(p / 2, ivec2(0), textureSize(u_t1, 0) - 1);
  float y = clamp(texelFetch(u_t1, lp, 0)[k], 0.0, 1.0);
  vec2 uv_s = (vec2(p) + 0.5) / u_dstSize;
  vec2 uvc = rgb2uv_bt601(texture(u_t0, uv_s).rgb);
  u_o0 = vec4(yuv2rgb_bt601(y, uvc), 1.0);
}
"""
                passes.append(PassSpec(inputs=["INPUT", "_shuf0"], outputs=[], size_mode="Output", glsl=shuf_glsl))
            elif family == "k7":
                body.append("  u_o0 = target1;")
                body.append("  u_o1 = target2;")
                body.append("  u_o2 = target3;")
                body.append("}")
                passes.append(PassSpec(inputs=conv_inputs, outputs=["_shuf0", "_shuf1", "_shuf2"], size_mode="Input", glsl="\n".join(body) + "\n"))
                # k7 uses nearest-neighbor INPUT residual (sam = POINT)!
                shuf_glsl = """void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int k = (p.x & 1) + 2 * (p.y & 1);
  ivec2 lp = clamp(p / 2, ivec2(0), textureSize(u_t1, 0) - 1);
  vec3 origin = texelFetch(u_t0, lp, 0).rgb;
  vec3 delta = vec3(
    texelFetch(u_t1, lp, 0)[k],
    texelFetch(u_t2, lp, 0)[k],
    texelFetch(u_t3, lp, 0)[k]
  );
  u_o0 = vec4(clamp(origin + delta, 0.0, 1.0), 1.0);
}
"""
                passes.append(PassSpec(inputs=["INPUT", "_shuf0", "_shuf1", "_shuf2"], outputs=[], size_mode="Output", glsl=shuf_glsl))
            else:
                # Anime4K_Upscale_L / Anime4K_Upscale_Denoise_L (bilinear RGB residual)
                body.append("  u_o0 = target1;")
                body.append("  u_o1 = target2;")
                body.append("  u_o2 = target3;")
                body.append("}")
                passes.append(PassSpec(inputs=conv_inputs, outputs=["_shuf0", "_shuf1", "_shuf2"], size_mode="Input", glsl="\n".join(body) + "\n"))
                shuf_glsl = """void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int k = (p.x & 1) + 2 * (p.y & 1);
  ivec2 lp = clamp(p / 2, ivec2(0), textureSize(u_t1, 0) - 1);
  vec2 uv_s = (vec2(p) + 0.5) / u_dstSize;
  vec3 delta = vec3(
    texelFetch(u_t1, lp, 0)[k],
    texelFetch(u_t2, lp, 0)[k],
    texelFetch(u_t3, lp, 0)[k]
  );
  u_o0 = vec4(clamp(texture(u_t0, uv_s).rgb + delta, 0.0, 1.0), 1.0);
}
"""
                passes.append(PassSpec(inputs=["INPUT", "_shuf0", "_shuf1", "_shuf2"], outputs=[], size_mode="Output", glsl=shuf_glsl))

    return finalize_slots(const_name, slug, passes)


# ---------------------------------------------------------------------------
# Slot Lifetime Register Allocator (minimizes VRAM temp slots!)
# ---------------------------------------------------------------------------

def finalize_slots(const_name: str, slug: str, passes: list[PassSpec]) -> ModelGraph:
    # Step 1: SSA-rename every temp write so overwritten HLSL texture names get distinct lifetimes
    ver: dict[str, int] = {}
    ssa_passes: list[PassSpec] = []
    for p in passes:
        ssa_in = [
            "INPUT" if inp == "INPUT" else f"{inp}#{ver[inp]}"
            for inp in p.inputs
        ]
        ssa_out = []
        for out in p.outputs:
            ver[out] = ver.get(out, 0) + 1
            ssa_out.append(f"{out}#{ver[out]}")
        ssa_passes.append(PassSpec(inputs=ssa_in, outputs=ssa_out, size_mode=p.size_mode, glsl=p.glsl))

    # Step 2: Compute last read pass index for every SSA temp
    last_use: dict[str, int] = {}
    for pi, p in enumerate(ssa_passes):
        for inp in p.inputs:
            if inp != "INPUT":
                last_use[inp] = pi

    name_to_slot: dict[str, int] = {}
    active: dict[int, str] = {}
    max_slot = 0

    new_passes: list[PassSpec] = []
    for pi, p in enumerate(ssa_passes):
        # Resolve inputs first (cannot be overwritten in same pass!)
        in_resolved: list[str] = []
        pinned_slots: set[int] = set()
        for inp in p.inputs:
            if inp == "INPUT":
                in_resolved.append("INPUT")
            else:
                sid = name_to_slot[inp]
                in_resolved.append(f"T{sid}")
                pinned_slots.add(sid)

        # Free slots whose last_use < pi (already dead before this pass)
        for sid, tname in list(active.items()):
            if last_use.get(tname, -1) < pi:
                del active[sid]

        # Allocate outputs avoiding currently active AND pinned input slots
        out_resolved: list[str] = []
        for out_name in p.outputs:
            sid = 0
            while sid in active or sid in pinned_slots:
                sid += 1
            active[sid] = out_name
            name_to_slot[out_name] = sid
            out_resolved.append(f"T{sid}")
            if sid + 1 > max_slot:
                max_slot = sid + 1

        new_passes.append(PassSpec(inputs=in_resolved, outputs=out_resolved, size_mode=p.size_mode, glsl=p.glsl))

    return ModelGraph(const_name=const_name, slug=slug, passes=new_passes, peak_temps=max_slot)


# ---------------------------------------------------------------------------
# GLSL Validation (BOTH OpenGL 3.3 Core and WebGL2 ES 3.00)
# ---------------------------------------------------------------------------

def build_full_glsl(p: PassSpec, version: str) -> str:
    hdr = [f"#version {version}"]
    if "es" in version:
        hdr.append("precision highp float;")
        hdr.append("precision highp int;")
        hdr.append("precision highp sampler2D;")
    hdr.append("in vec2 uv;")
    hdr.append("uniform vec2 u_srcSize;")
    hdr.append("uniform vec2 u_dstSize;")
    for i in range(len(p.inputs)):
        hdr.append(f"uniform sampler2D u_t{i};")
    nout = max(1, len(p.outputs))
    for i in range(nout):
        hdr.append(f"layout(location = {i}) out vec4 u_o{i};")
    return "\n".join(hdr) + "\n" + p.glsl


def validate_pass(label: str, p: PassSpec) -> None:
    for ver in ("330 core", "300 es"):
        src = build_full_glsl(p, ver)
        proc = subprocess.run(
            ["glslangValidator", "--stdin", "-S", "frag"],
            input=src,
            text=True,
            capture_output=True,
        )
        if proc.returncode != 0:
            print(f"GLSL VALIDATION FAILED [{label}] ({ver}):\n{proc.stdout}\n{proc.stderr}", file=sys.stderr)
            # Dump first 40 lines for debugging
            for ln, l in enumerate(src.splitlines()[:45], 1):
                print(f"{ln:3d}: {l}", file=sys.stderr)
            sys.exit(1)


# ---------------------------------------------------------------------------
# Main Generation Pipeline
# ---------------------------------------------------------------------------

def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    # Clean old generated files
    for old in OUT_DIR.glob("*.glsl"):
        old.unlink()

    graphs: list[ModelGraph] = [
        # Emerging VN models
        convert_cunny(MAGPIE_FX / "CuNNy2" / "CuNNy-veryfast-NVL.hlsl", "CUNNY_VERYFAST_NVL", "cunny_veryfast_nvl"),
        convert_cunny(MAGPIE_FX / "CuNNy2" / "CuNNy-fast-NVL.hlsl", "CUNNY_FAST_NVL", "cunny_fast_nvl"),
        convert_cunny(MAGPIE_FX / "CuNNy2" / "CuNNy-4x12-NVL.hlsl", "CUNNY_4X12_NVL", "cunny_4x12_nvl"),
        convert_cunny(MAGPIE_FX / "CuNNy2" / "CuNNy-4x16-NVL.hlsl", "CUNNY_4X16_NVL", "cunny_4x16_nvl"),
        convert_artcnn(ARTCNN_GLSL / "ArtCNN_C4F16.glsl", "ARTCNN_C4F16", "artcnn_c4f16"),
        convert_artcnn(ARTCNN_GLSL / "ArtCNN_C4F16_DS.glsl", "ARTCNN_C4F16_DS", "artcnn_c4f16_ds"),
        convert_artcnn(ARTCNN_GLSL / "ArtCNN_C4F16_DN.glsl", "ARTCNN_C4F16_DN", "artcnn_c4f16_dn"),
        convert_magpie_cnn(MAGPIE_FX / "k7_modernAnime_FHD_x2.hlsl", "K7_MODERN_ANIME_FHD_X2", "k7_modern_anime_fhd_x2", "k7"),
        # Upgraded Anime4K & Classic Neural models
        convert_magpie_cnn(MAGPIE_FX / "Anime4K" / "Anime4K_Upscale_L.hlsl", "ANIME4K_UPSCALE_L", "anime4k_upscale_l", "anime4k"),
        convert_magpie_cnn(MAGPIE_FX / "Anime4K" / "Anime4K_Upscale_Denoise_L.hlsl", "ANIME4K_UPSCALE_DENOISE_L", "anime4k_upscale_denoise_l", "anime4k"),
        convert_magpie_cnn(MAGPIE_FX / "Anime4K" / "Anime4K_Restore_M.hlsl", "ANIME4K_RESTORE_M", "anime4k_restore_m", "anime4k"),
        convert_magpie_cnn(MAGPIE_FX / "Anime4K" / "Anime4K_Restore_L.hlsl", "ANIME4K_RESTORE_L", "anime4k_restore_l", "anime4k"),
        convert_magpie_cnn(MAGPIE_FX / "Anime4K" / "Anime4K_Restore_Soft_M.hlsl", "ANIME4K_RESTORE_SOFT_M", "anime4k_restore_soft_m", "anime4k"),
        convert_magpie_cnn(MAGPIE_FX / "Anime4K" / "Anime4K_Restore_Soft_L.hlsl", "ANIME4K_RESTORE_SOFT_L", "anime4k_restore_soft_l", "anime4k"),
        convert_magpie_cnn(MAGPIE_FX / "Anime4K" / "Anime4K_Upscale_GAN_x2_S.hlsl", "ANIME4K_UPSCALE_GAN_X2_S", "anime4k_upscale_gan_x2_s", "anime4k"),
        convert_magpie_cnn(MAGPIE_FX / "FSRCNNX" / "FSRCNNX.hlsl", "FSRCNNX", "fsrcnnx", "fsrcnnx"),
        convert_magpie_cnn(MAGPIE_FX / "FSRCNNX" / "FSRCNNX_LineArt.hlsl", "FSRCNNX_LINEART", "fsrcnnx_lineart", "fsrcnnx"),
        convert_magpie_cnn(MAGPIE_FX / "ACNet.hlsl", "ACNET", "acnet", "acnet"),
    ]

    total_passes = 0
    total_bytes = 0

    rs_lines: list[str] = [
        "// Auto-generated by scripts/build_shaders.py — DO NOT EDIT BY HAND.",
        "// Contains multi-pass MRT fragment shader graphs for Sumi's neural models.",
        "",
        "use crate::shaders::{PassSize, ShaderPass, SlotRef};",
        "",
    ]

    for g in graphs:
        rs_lines.append(f"pub const {g.const_name}_PEAK_TEMPS: usize = {g.peak_temps};")
        rs_lines.append(f"pub const {g.const_name}: &[ShaderPass] = &[")
        for pi, p in enumerate(g.passes):
            validate_pass(f"{g.slug}_p{pi}", p)
            fname = f"{g.slug}_p{pi}.glsl"
            (OUT_DIR / fname).write_text(p.glsl)
            total_passes += 1
            total_bytes += len(p.glsl)

            ins_rs = ", ".join(
                "SlotRef::Input" if x == "INPUT" else f"SlotRef::Temp({x[1:]})"
                for x in p.inputs
            )
            outs_rs = ", ".join(x[1:] for x in p.outputs)
            rs_lines.append("    ShaderPass {")
            rs_lines.append(f'        id: "{g.slug}_p{pi}",')
            rs_lines.append(f"        inputs: &[{ins_rs}],")
            rs_lines.append(f"        outputs: &[{outs_rs}],")
            rs_lines.append(f"        size: PassSize::{p.size_mode},")
            rs_lines.append(f'        glsl: include_str!("../shaders/neural/{fname}"),')
            rs_lines.append("    },")
        rs_lines.append("];")
        rs_lines.append("")
        print(
            f"  [OK] {g.slug:26s} passes={len(g.passes):2d} peak_temps={g.peak_temps:2d}"
        )

    OUT_RS.write_text("\n".join(rs_lines) + "\n")
    print(
        f"\nValidated {total_passes} neural passes across {len(graphs)} models "
        f"({total_bytes / 1024:.1f} KiB total) in BOTH GLSL 330 core and GLSL 300 es!"
    )


if __name__ == "__main__":
    main()
