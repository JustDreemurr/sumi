use crate::chain::*;
use crate::models::CNN;
use crate::neural_graphs;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "slot", rename_all = "snake_case")]
pub enum SlotRef {
    Input,
    Temp(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PassSize {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy)]
pub struct ShaderPass {
    pub id: &'static str,
    pub inputs: &'static [SlotRef],
    pub outputs: &'static [u8],
    pub size: PassSize,
    pub glsl: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct WireShaderPass {
    pub id: String,
    pub inputs: Vec<SlotRef>,
    pub outputs: Vec<u8>,
    pub size: PassSize,
    pub glsl: String,
}

pub const VERTEX: &str = r#"#version 330 core
out vec2 uv;
void main(){
 uv=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
 gl_Position=vec4(uv*2.-1.,0,1);
}
"#;

pub const LEGACY_HEADER: &str = r#"#version 330 core
in vec2 uv;
out vec4 color;
uniform sampler2D src, original;
uniform float strength,sharp,split;
uniform int mode;
"#;

pub const SHUFFLE: &str = r#"
void main(){
 ivec2 p=ivec2(gl_FragCoord.xy);
 float delta=texelFetch(src,p/2,0)[(p.x&1)+2*(p.y&1)];
 color=vec4(clamp(texture(original,uv).rgb+delta,0.,1.),1.);
}
"#;

pub const DISPLAY_SHADER: &str = r#"
void main(){
 vec2 q=vec2(uv.x,1.-uv.y);
 color=vec4(mix(texture(original,q).rgb,texture(src,q).rgb,q.x<split?0.:strength),1.);
 if(split>0. && split<1. && abs(q.x-split)<fwidth(q.x))color=vec4(.55,.96,.83,1.);
}
"#;

pub const OSD_VERTEX: &str = r#"#version 330 core
uniform vec4 rect;
uniform vec2 viewport;
out vec2 v_uv;
void main(){
 vec2 corners[4] = vec2[](vec2(0.,0.), vec2(1.,0.), vec2(0.,1.), vec2(1.,1.));
 vec2 c = corners[gl_VertexID];
 v_uv = c;
 vec2 px = rect.xy + c * rect.zw;
 vec2 ndc = (px / viewport) * 2.0 - 1.0;
 gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);
}
"#;

pub const OSD_FRAGMENT: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 color;
uniform sampler2D osdTex;
uniform float alpha;
void main(){
 vec4 t = texture(osdTex, v_uv);
 color = vec4(t.rgb, t.a * alpha);
}
"#;

/// Build complete GLSL fragment shader source for a unified `ShaderPass`.
pub fn assemble_pass_glsl(pass: &ShaderPass, es300: bool) -> String {
    let mut s = String::with_capacity(pass.glsl.len() + 256);
    if es300 {
        s.push_str("#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\n");
    } else {
        s.push_str("#version 330 core\n");
    }
    s.push_str("in vec2 uv;\nuniform vec2 u_srcSize;\nuniform vec2 u_dstSize;\n");
    for i in 0..pass.inputs.len() {
        s.push_str(&format!("uniform sampler2D u_t{i};\n"));
    }
    let nout = pass.outputs.len().max(1);
    for i in 0..nout {
        s.push_str(&format!("layout(location = {i}) out vec4 u_o{i};\n"));
    }
    s.push_str(pass.glsl);
    s
}

/// Convert legacy Anime4K-S shader (using `src`, `original`, `color`) to unified pass body.
fn legacy_to_unified(body: &str) -> String {
    // Restore S / Soft S use strength in their residual. As in Renderer::paint,
    // run the full filter here and blend with the original once at presentation.
    let mut out = String::from(
        "#define src u_t0\n#define original u_t1\n#define color u_o0\n",
    );
    // Match the native restore passes. User strength is mixed once at presentation.
    if body.contains("strength") {
        out.push_str("const float strength = 1.0;\n");
    }
    out.push_str(body);
    out
}

/// Return wire-serializable shader passes for any effect kind (used by WebGL2 preview).
pub fn wire_graph_for_kind(kind: usize) -> Vec<WireShaderPass> {
    if kind <= KIND_SOFT {
        let mut passes = Vec::new();
        let is_up = kind <= KIND_DENOISE;
        for i in 0..4 {
            let is_last = !is_up && i == 3;
            let inputs = if i == 0 {
                vec![SlotRef::Input, SlotRef::Input]
            } else {
                vec![SlotRef::Temp(((i - 1) & 1) as u8), SlotRef::Input]
            };
            let outputs = if is_last {
                Vec::new()
            } else {
                vec![(i & 1) as u8]
            };
            passes.push(WireShaderPass {
                id: format!("a4k_s_{kind}_p{i}"),
                inputs,
                outputs,
                size: PassSize::Input,
                glsl: legacy_to_unified(CNN[kind * 4 + i]),
            });
        }
        if is_up {
            passes.push(WireShaderPass {
                id: format!("a4k_s_{kind}_shuf"),
                inputs: vec![SlotRef::Temp(1), SlotRef::Input],
                outputs: Vec::new(),
                size: PassSize::Output,
                glsl: legacy_to_unified(SHUFFLE),
            });
        }
        return passes;
    }

    effect_graph(kind)
        .iter()
        .map(|p| WireShaderPass {
            id: p.id.to_string(),
            inputs: p.inputs.to_vec(),
            outputs: p.outputs.to_vec(),
            size: p.size,
            glsl: p.glsl.to_string(),
        })
        .collect()
}

/// Static MRT pass graph for effects 4..=45 (0..=3 are handled via `CNN` / `wire_graph_for_kind`).
pub fn effect_graph(kind: usize) -> &'static [ShaderPass] {
    match kind {
        // Analytical core (4..=9)
        KIND_CAS => PASS_CAS,
        KIND_BICUBIC => PASS_BICUBIC,
        KIND_NEAREST => PASS_NEAREST,
        KIND_BILINEAR => PASS_BILINEAR,
        KIND_LANCZOS => PASS_LANCZOS,
        KIND_ADJUST => PASS_ADJUST,
        // Emerging VN Neural Models (10..=17)
        KIND_CUNNY_VERYFAST => neural_graphs::CUNNY_VERYFAST_NVL,
        KIND_CUNNY_FAST => neural_graphs::CUNNY_FAST_NVL,
        KIND_CUNNY_4X12 => neural_graphs::CUNNY_4X12_NVL,
        KIND_CUNNY_4X16 => neural_graphs::CUNNY_4X16_NVL,
        KIND_ARTCNN => neural_graphs::ARTCNN_C4F16,
        KIND_ARTCNN_DS => neural_graphs::ARTCNN_C4F16_DS,
        KIND_ARTCNN_DN => neural_graphs::ARTCNN_C4F16_DN,
        KIND_K7_MODERN_ANIME => neural_graphs::K7_MODERN_ANIME_FHD_X2,
        // Upgraded Anime4K & Classic Neural Models (18..=27)
        KIND_A4K_UPSCALE_L => neural_graphs::ANIME4K_UPSCALE_L,
        KIND_A4K_DENOISE_L => neural_graphs::ANIME4K_UPSCALE_DENOISE_L,
        KIND_A4K_RESTORE_M => neural_graphs::ANIME4K_RESTORE_M,
        KIND_A4K_RESTORE_L => neural_graphs::ANIME4K_RESTORE_L,
        KIND_A4K_SOFT_M => neural_graphs::ANIME4K_RESTORE_SOFT_M,
        KIND_A4K_SOFT_L => neural_graphs::ANIME4K_RESTORE_SOFT_L,
        KIND_A4K_GAN_S => neural_graphs::ANIME4K_UPSCALE_GAN_X2_S,
        KIND_FSRCNNX => neural_graphs::FSRCNNX,
        KIND_FSRCNNX_LINEART => neural_graphs::FSRCNNX_LINEART,
        KIND_ACNET => neural_graphs::ACNET,
        // Spatial Super-Resolution (28..=31)
        KIND_FSR_EASU => PASS_FSR_EASU,
        KIND_FSR_RCAS => PASS_FSR_RCAS,
        KIND_SGSR => PASS_SGSR,
        KIND_CAS_SCALING => PASS_CAS_SCALING,
        // Advanced Resamplers (32..=33)
        KIND_JINC => PASS_JINC,
        KIND_SSIM_DOWNSCALER => PASS_SSIM_DOWNSCALER,
        // Sharpeners (34..=36)
        KIND_ADAPTIVE_SHARPEN => PASS_ADAPTIVE_SHARPEN,
        KIND_FINE_SHARP => PASS_FINE_SHARP,
        KIND_LUMA_SHARPEN => PASS_LUMA_SHARPEN,
        // Restoration & AA (37..=40)
        KIND_DEBAND => PASS_DEBAND,
        KIND_FXAA_HIGH => PASS_FXAA_HIGH,
        KIND_A4K_THIN_HQ => PASS_A4K_THIN_HQ,
        KIND_A4K_BILATERAL => PASS_A4K_BILATERAL,
        // Pixel Art & Retro CRT (41..=45)
        KIND_PIXELLATE => PASS_PIXELLATE,
        KIND_SHARP_BILINEAR => PASS_SHARP_BILINEAR,
        KIND_MMPX => PASS_MMPX,
        KIND_XBRZ_2X => PASS_XBRZ_2X,
        KIND_CRT_GEOM => PASS_CRT_GEOM,
        _ => PASS_BILINEAR,
    }
}

// ============================================================================
// Analytical, Spatial SR, Resampling, Sharpening, Restoration, AA & Pixel Art
// All passes below are verified against BOTH GLSL 330 core and GLSL 300 es.
// ============================================================================

const PASS_CAS: &[ShaderPass] = &[ShaderPass {
    id: "fx_cas",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Input,
    glsl: r#"
uniform float sharpness;
void main() {
  ivec2 sz = textureSize(u_t0, 0);
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec3 c = texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).rgb;
  vec3 a = texelFetch(u_t0, clamp(p + ivec2(-1, 0), ivec2(0), sz - 1), 0).rgb;
  vec3 t = texelFetch(u_t0, clamp(p + ivec2( 1, 0), ivec2(0), sz - 1), 0).rgb;
  vec3 d = texelFetch(u_t0, clamp(p + ivec2( 0,-1), ivec2(0), sz - 1), 0).rgb;
  vec3 e = texelFetch(u_t0, clamp(p + ivec2( 0, 1), ivec2(0), sz - 1), 0).rgb;
  float lo = min(c.g, min(min(a.g, t.g), min(d.g, e.g)));
  float hi = max(c.g, max(max(a.g, t.g), max(d.g, e.g)));
  float w = -sqrt(clamp(min(lo, 1.0 - hi) / max(hi, 0.0001), 0.0, 1.0)) / mix(8.0, 5.0, sharpness);
  vec3 outC = (c + w * (a + t + d + e)) / (1.0 + 4.0 * w);
  u_o0 = vec4(clamp(outC, 0.0, 1.0), 1.0);
}
"#,
}];

const PASS_CAS_SCALING: &[ShaderPass] = &[ShaderPass {
    id: "fx_cas_scaling",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
uniform float sharpness;
vec3 sampleClamp(ivec2 p, ivec2 sz) {
  return texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).rgb;
}
void main() {
  ivec2 sz = textureSize(u_t0, 0);
  vec2 sp = uv * vec2(sz) - 0.5;
  ivec2 base = ivec2(floor(sp));
  vec2 f = sp - vec2(base);
  // AMD FidelityFX CAS scaling 4-tap adaptive sharpen + bilinear
  vec3 b = sampleClamp(base + ivec2( 0, -1), sz);
  vec3 c = sampleClamp(base + ivec2( 1, -1), sz);
  vec3 e = sampleClamp(base + ivec2(-1,  0), sz);
  vec3 f0 = sampleClamp(base + ivec2( 0,  0), sz);
  vec3 g = sampleClamp(base + ivec2( 1,  0), sz);
  vec3 h = sampleClamp(base + ivec2( 2,  0), sz);
  vec3 i = sampleClamp(base + ivec2(-1,  1), sz);
  vec3 j = sampleClamp(base + ivec2( 0,  1), sz);
  vec3 k = sampleClamp(base + ivec2( 1,  1), sz);
  vec3 l = sampleClamp(base + ivec2( 2,  1), sz);
  vec3 n = sampleClamp(base + ivec2( 0,  2), sz);
  vec3 o = sampleClamp(base + ivec2( 1,  2), sz);

  float peak = -1.0 / mix(8.0, 5.0, sharpness);
  vec3 mn0 = min(min(f0, b), min(min(e, g), j));
  vec3 mx0 = max(max(f0, b), max(max(e, g), j));
  vec3 w0 = sqrt(clamp(min(mn0, 1.0 - mx0) / max(mx0, vec3(0.0001)), 0.0, 1.0)) * peak;
  vec3 s0 = (f0 + w0 * (b + e + g + j)) / (1.0 + 4.0 * w0);

  vec3 mn1 = min(min(g, c), min(min(f0, h), k));
  vec3 mx1 = max(max(g, c), max(max(f0, h), k));
  vec3 w1 = sqrt(clamp(min(mn1, 1.0 - mx1) / max(mx1, vec3(0.0001)), 0.0, 1.0)) * peak;
  vec3 s1 = (g + w1 * (c + f0 + h + k)) / (1.0 + 4.0 * w1);

  vec3 mn2 = min(min(j, f0), min(min(i, k), n));
  vec3 mx2 = max(max(j, f0), max(max(i, k), n));
  vec3 w2 = sqrt(clamp(min(mn2, 1.0 - mx2) / max(mx2, vec3(0.0001)), 0.0, 1.0)) * peak;
  vec3 s2 = (j + w2 * (f0 + i + k + n)) / (1.0 + 4.0 * w2);

  vec3 mn3 = min(min(k, g), min(min(j, l), o));
  vec3 mx3 = max(max(k, g), max(max(j, l), o));
  vec3 w3 = sqrt(clamp(min(mn3, 1.0 - mx3) / max(mx3, vec3(0.0001)), 0.0, 1.0)) * peak;
  vec3 s3 = (k + w3 * (g + j + l + o)) / (1.0 + 4.0 * w3);

  vec3 outC = mix(mix(s0, s1, f.x), mix(s2, s3, f.x), f.y);
  u_o0 = vec4(clamp(outC, 0.0, 1.0), 1.0);
}
"#,
}];

const PASS_BICUBIC: &[ShaderPass] = &[ShaderPass {
    id: "fx_bicubic",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
uniform float paramB, paramC;
float weight(float x) {
  x = abs(x);
  float B = paramB, C = paramC;
  if (x < 1.0) return ((12.0 - 9.0*B - 6.0*C)*x*x*x + (-18.0 + 12.0*B + 6.0*C)*x*x + 6.0 - 2.0*B) / 6.0;
  if (x < 2.0) return ((-B - 6.0*C)*x*x*x + (6.0*B + 30.0*C)*x*x + (-12.0*B - 48.0*C)*x + 8.0*B + 24.0*C) / 6.0;
  return 0.0;
}
void main() {
  vec2 size = vec2(textureSize(u_t0, 0));
  vec2 p = uv * size - 0.5, f = fract(p);
  vec3 c = vec3(0.0);
  float total = 0.0;
  for (int j = -1; j <= 2; j++) {
    for (int i = -1; i <= 2; i++) {
      float w = weight(float(i) - f.x) * weight(float(j) - f.y);
      vec3 v = texture(u_t0, (floor(p) + vec2(float(i), float(j)) + 0.5) / size).rgb;
      c += w * v;
      total += w;
    }
  }
  u_o0 = vec4(clamp(c / max(total, 1e-5), 0.0, 1.0), 1.0);
}
"#,
}];

const PASS_NEAREST: &[ShaderPass] = &[ShaderPass {
    id: "fx_nearest",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
void main() {
  ivec2 sz = textureSize(u_t0, 0);
  ivec2 p = clamp(ivec2(floor(uv * vec2(sz))), ivec2(0), sz - 1);
  u_o0 = vec4(texelFetch(u_t0, p, 0).rgb, 1.0);
}
"#,
}];

const PASS_BILINEAR: &[ShaderPass] = &[ShaderPass {
    id: "fx_bilinear",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
void main() {
  u_o0 = vec4(texture(u_t0, uv).rgb, 1.0);
}
"#,
}];

const PASS_LANCZOS: &[ShaderPass] = &[ShaderPass {
    id: "fx_lanczos",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
uniform float ARStrength;
float weight(float x) {
  x = abs(x);
  if (x >= 3.0) return 0.0;
  x = max(x * 3.14159265, 0.00001);
  return 3.0 * sin(x) * sin(x / 3.0) / (x * x);
}
void main() {
  vec2 size = vec2(textureSize(u_t0, 0));
  vec2 p = uv * size - 0.5, f = fract(p);
  vec3 c = vec3(0.0), lo = vec3(1.0), hi = vec3(0.0);
  float total = 0.0;
  for (int j = -2; j <= 3; j++) {
    for (int i = -2; i <= 3; i++) {
      float w = weight(float(i) - f.x) * weight(float(j) - f.y);
      vec3 v = texture(u_t0, (floor(p) + vec2(float(i), float(j)) + 0.5) / size).rgb;
      c += w * v;
      total += w;
      if (i >= 0 && i <= 1 && j >= 0 && j <= 1) { lo = min(lo, v); hi = max(hi, v); }
    }
  }
  c /= max(total, 1e-5);
  c = mix(c, clamp(c, lo, hi), ARStrength);
  u_o0 = vec4(clamp(c, 0.0, 1.0), 1.0);
}
"#,
}];

const PASS_ADJUST: &[ShaderPass] = &[ShaderPass {
    id: "fx_adjust",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Input,
    glsl: r#"
uniform float saturation, luminance, contrast, brightBoost, blackLevel, targetGamma, monitorGamma, r, g, b;
void main() {
  vec3 c = texture(u_t0, uv).rgb;
  c = clamp(mix(vec3(max(max(c.r, c.g), c.b)), c, saturation) * luminance, 0.0, 1.0);
  c = clamp((c - 0.5) * contrast + 0.5 + brightBoost, 0.0, 1.0);
  c = clamp((c - blackLevel) / max(1.0 - blackLevel, 0.00001), 0.0, 1.0);
  c = pow(max(c, vec3(0.0)), vec3(targetGamma / max(monitorGamma, 0.01))) * vec3(r, g, b);
  u_o0 = vec4(clamp(c, 0.0, 1.0), 1.0);
}
"#,
}];

// --- AMD FidelityFX FSR 1.0 EASU (12-tap Edge-Adaptive Spatial Upsampling) ---
const PASS_FSR_EASU: &[ShaderPass] = &[ShaderPass {
    id: "fx_fsr_easu",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
float lumaEasu(vec3 c) { return c.b * 0.5 + (c.r * 0.5 + c.g); }

void easuSet(inout vec2 dir, inout float len, vec2 pp, bool biS, bool biT, bool biU, bool biV,
             float lA, float lB, float lC, float lD, float lE) {
  float w = 0.0;
  if (biS) w = (1.0 - pp.x) * (1.0 - pp.y);
  if (biT) w = pp.x * (1.0 - pp.y);
  if (biU) w = (1.0 - pp.x) * pp.y;
  if (biV) w = pp.x * pp.y;
  float dc = lD - lC;
  float cb = lC - lB;
  float lenX = max(abs(dc), abs(cb));
  lenX = lenX > 0.0 ? 1.0 / lenX : 0.0;
  float dirX = lD - lB;
  dir.x += dirX * w;
  lenX = clamp(abs(dirX) * lenX, 0.0, 1.0);
  lenX *= lenX;
  len += lenX * w;

  float ec = lE - lC;
  float ca = lC - lA;
  float lenY = max(abs(ec), abs(ca));
  lenY = lenY > 0.0 ? 1.0 / lenY : 0.0;
  float dirY = lE - lA;
  dir.y += dirY * w;
  lenY = clamp(abs(dirY) * lenY, 0.0, 1.0);
  lenY *= lenY;
  len += lenY * w;
}

void easuTap(inout vec3 aC, inout float aW, vec2 off, vec2 dir, vec2 len, float lob, float clp, vec3 c) {
  vec2 v;
  v.x = (off.x * dir.x) + (off.y * dir.y);
  v.y = (off.x * (-dir.y)) + (off.y * dir.x);
  v *= len;
  float d2 = min(dot(v, v), clp);
  float wB = 0.4 * d2 - 1.0;
  float wA = lob * d2 - 1.0;
  wB *= wB;
  wA *= wA;
  wB = 1.5625 * wB - 0.5625;
  float w = wB * wA;
  aC += c * w;
  aW += w;
}

vec3 fetchC(ivec2 p, ivec2 sz) {
  return texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).rgb;
}

void main() {
  ivec2 sz = textureSize(u_t0, 0);
  vec2 pp = uv * vec2(sz) - 0.5;
  ivec2 fp = ivec2(floor(pp));
  pp -= vec2(fp);

  vec3 b = fetchC(fp + ivec2( 0, -1), sz);
  vec3 c = fetchC(fp + ivec2( 1, -1), sz);
  vec3 e = fetchC(fp + ivec2(-1,  0), sz);
  vec3 f = fetchC(fp + ivec2( 0,  0), sz);
  vec3 g = fetchC(fp + ivec2( 1,  0), sz);
  vec3 h = fetchC(fp + ivec2( 2,  0), sz);
  vec3 i = fetchC(fp + ivec2(-1,  1), sz);
  vec3 j = fetchC(fp + ivec2( 0,  1), sz);
  vec3 k = fetchC(fp + ivec2( 1,  1), sz);
  vec3 l = fetchC(fp + ivec2( 2,  1), sz);
  vec3 n = fetchC(fp + ivec2( 0,  2), sz);
  vec3 o = fetchC(fp + ivec2( 1,  2), sz);

  float bL = lumaEasu(b), cL = lumaEasu(c);
  float eL = lumaEasu(e), fL = lumaEasu(f), gL = lumaEasu(g), hL = lumaEasu(h);
  float iL = lumaEasu(i), jL = lumaEasu(j), kL = lumaEasu(k), lL = lumaEasu(l);
  float nL = lumaEasu(n), oL = lumaEasu(o);

  vec2 dir = vec2(0.0);
  float len = 0.0;
  easuSet(dir, len, pp, true,  false, false, false, bL, eL, fL, gL, jL);
  easuSet(dir, len, pp, false, true,  false, false, cL, fL, gL, hL, kL);
  easuSet(dir, len, pp, false, false, true,  false, fL, iL, jL, kL, nL);
  easuSet(dir, len, pp, false, false, false, true,  gL, jL, kL, lL, oL);

  float dirR = dot(dir, dir);
  bool zro = dirR < (1.0 / 32768.0);
  dirR = inversesqrt(max(dirR, 1.0 / 32768.0));
  dir = zro ? vec2(1.0, 0.0) : dir * dirR;

  len = len * 0.5;
  len *= len;
  float stretch = dot(dir, dir) / max(abs(dir.x), abs(dir.y));
  vec2 len2 = vec2(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len);
  float lob = 0.5 + ((1.0 / 4.0 - 0.04) - 0.5) * len;
  float clp = 1.0 / lob;

  vec3 min4 = min(min(f, g), min(j, k));
  vec3 max4 = max(max(f, g), max(j, k));

  vec3 aC = vec3(0.0);
  float aW = 0.0;
  easuTap(aC, aW, vec2( 0.0, -1.0) - pp, dir, len2, lob, clp, b);
  easuTap(aC, aW, vec2( 1.0, -1.0) - pp, dir, len2, lob, clp, c);
  easuTap(aC, aW, vec2(-1.0,  0.0) - pp, dir, len2, lob, clp, e);
  easuTap(aC, aW, vec2( 0.0,  0.0) - pp, dir, len2, lob, clp, f);
  easuTap(aC, aW, vec2( 1.0,  0.0) - pp, dir, len2, lob, clp, g);
  easuTap(aC, aW, vec2( 2.0,  0.0) - pp, dir, len2, lob, clp, h);
  easuTap(aC, aW, vec2(-1.0,  1.0) - pp, dir, len2, lob, clp, i);
  easuTap(aC, aW, vec2( 0.0,  1.0) - pp, dir, len2, lob, clp, j);
  easuTap(aC, aW, vec2( 1.0,  1.0) - pp, dir, len2, lob, clp, k);
  easuTap(aC, aW, vec2( 2.0,  1.0) - pp, dir, len2, lob, clp, l);
  easuTap(aC, aW, vec2( 0.0,  2.0) - pp, dir, len2, lob, clp, n);
  easuTap(aC, aW, vec2( 1.0,  2.0) - pp, dir, len2, lob, clp, o);

  vec3 outC = clamp(aC / max(aW, 1e-5), min4, max4);
  u_o0 = vec4(clamp(outC, 0.0, 1.0), 1.0);
}
"#,
}];

// --- AMD FidelityFX FSR 1.0 RCAS (Robust Contrast Adaptive Sharpening) ---
const PASS_FSR_RCAS: &[ShaderPass] = &[ShaderPass {
    id: "fx_fsr_rcas",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Input,
    glsl: r#"
uniform float sharpness;
float lumaRcas(vec3 c) { return c.b * 0.5 + (c.r * 0.5 + c.g); }
void main() {
  ivec2 sz = textureSize(u_t0, 0);
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec3 e = texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).rgb;
  vec3 b = texelFetch(u_t0, clamp(p + ivec2( 0, -1), ivec2(0), sz - 1), 0).rgb;
  vec3 d = texelFetch(u_t0, clamp(p + ivec2(-1,  0), ivec2(0), sz - 1), 0).rgb;
  vec3 f = texelFetch(u_t0, clamp(p + ivec2( 1,  0), ivec2(0), sz - 1), 0).rgb;
  vec3 h = texelFetch(u_t0, clamp(p + ivec2( 0,  1), ivec2(0), sz - 1), 0).rgb;

  float bL = lumaRcas(b), dL = lumaRcas(d), eL = lumaRcas(e), fL = lumaRcas(f), hL = lumaRcas(h);
  float nz = 0.25 * (bL + dL + fL + hL) - eL;
  float rng = max(max(max(bL, dL), max(eL, fL)), hL) - min(min(min(bL, dL), min(eL, fL)), hL);
  nz = clamp(abs(nz) / max(rng, 1e-4), 0.0, 1.0);
  nz = -0.5 * nz + 1.0;

  vec3 mn4 = min(min(b, d), min(f, h));
  vec3 mx4 = max(max(b, d), max(f, h));
  vec3 hitMin = min(mn4, e) / max(4.0 * mx4, vec3(1e-4));
  vec3 hitMax = (1.0 - max(mx4, e)) / max(4.0 * mn4 - 4.0, vec3(-1e-4));
  // Clamp using standard RCAS formula
  vec3 lobeRGB = max(-hitMin, -(1.0 - max(mx4, e)) / max(4.0 * (1.0 - mn4), vec3(1e-4)));
  float lobe = max(-0.1875, min(max(lobeRGB.r, max(lobeRGB.g, lobeRGB.b)), 0.0));
  float s = exp2(-(1.0 - clamp(sharpness, 0.0, 1.0)) * 2.0);
  float w = lobe * s * nz;
  vec3 outC = (e + w * (b + d + f + h)) / (1.0 + 4.0 * w);
  u_o0 = vec4(clamp(outC, 0.0, 1.0), 1.0);
}
"#,
}];

// --- Qualcomm Snapdragon Game Super Resolution (SGSR v1) ---
const PASS_SGSR: &[ShaderPass] = &[ShaderPass {
    id: "fx_sgsr",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
uniform float EdgeSharpness, EdgeThreshold;

float fastLanczos2(float x) {
  float wA = x - 4.0;
  float wB = x * wA - wA;
  wA *= wA;
  return wB * wA;
}

vec2 weightY(float dx, float dy, float c, vec3 data) {
  float stdVal = data.x;
  vec2 dir = data.yz;
  float edgeDis = dx * dir.y + dy * dir.x;
  float x = (dx * dx + dy * dy) + (edgeDis * edgeDis) * (clamp(c * c * stdVal, 0.0, 1.0) * 0.7 - 1.0);
  float w = fastLanczos2(x);
  return vec2(w, w * c);
}

float gAt(ivec2 p, ivec2 sz) {
  return texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).g;
}

void main() {
  ivec2 sz = textureSize(u_t0, 0);
  vec3 pix = texture(u_t0, uv).rgb;
  float edgeThres = EdgeThreshold / 255.0;

  vec2 imgCoord = uv * vec2(sz) - 0.5;
  ivec2 base = ivec2(floor(imgCoord));
  vec2 pl = imgCoord - vec2(base);

  // 2x2 neighborhood around base + 12-tap SGSR ring
  float g00 = gAt(base + ivec2(0, 0), sz);
  float g10 = gAt(base + ivec2(1, 0), sz);
  float g01 = gAt(base + ivec2(0, 1), sz);
  float g11 = gAt(base + ivec2(1, 1), sz);

  float edgeVote = abs(g10 - g00) + abs(pix.g - g00) + abs(pix.g - g10);
  if (edgeVote > edgeThres) {
    float g_m1_0 = gAt(base + ivec2(-1, 0), sz);
    float g_m1_1 = gAt(base + ivec2(-1, 1), sz);
    float g_2_0  = gAt(base + ivec2( 2, 0), sz);
    float g_2_1  = gAt(base + ivec2( 2, 1), sz);
    float g_0_m1 = gAt(base + ivec2( 0,-1), sz);
    float g_1_m1 = gAt(base + ivec2( 1,-1), sz);
    float g_0_2  = gAt(base + ivec2( 0, 2), sz);
    float g_1_2  = gAt(base + ivec2( 1, 2), sz);

    float mean = 0.25 * (g00 + g10 + g01 + g11);
    vec4 left   = vec4(g_m1_1, g01, g00, g_m1_0) - mean;
    vec4 right  = vec4(g11, g_2_1, g_2_0, g10) - mean;
    vec4 upDown = vec4(g_0_m1, g_1_m1, g_1_2, g_0_2) - mean;

    float sum = abs(left.x)+abs(left.y)+abs(left.z)+abs(left.w)
              + abs(right.x)+abs(right.y)+abs(right.z)+abs(right.w)
              + abs(upDown.x)+abs(upDown.y)+abs(upDown.z)+abs(upDown.w);
    float sumMean = 10.14185 / max(sum, 1e-4);
    float stdVal = sumMean * sumMean;

    float RxLz = right.x - left.z;
    float RwLy = right.w - left.y;
    vec2 delta = vec2(RxLz + RwLy, RxLz - RwLy);
    vec2 dir = delta * inversesqrt(dot(delta, delta) + 3.07574e-5);
    vec3 data = vec3(stdVal, dir);

    vec2 aWY = weightY(pl.x,       pl.y + 1.0, upDown.x, data);
    aWY +=     weightY(pl.x - 1.0, pl.y + 1.0, upDown.y, data);
    aWY +=     weightY(pl.x - 1.0, pl.y - 2.0, upDown.z, data);
    aWY +=     weightY(pl.x,       pl.y - 2.0, upDown.w, data);
    aWY +=     weightY(pl.x + 1.0, pl.y - 1.0, left.x,   data);
    aWY +=     weightY(pl.x,       pl.y - 1.0, left.y,   data);
    aWY +=     weightY(pl.x,       pl.y,       left.z,   data);
    aWY +=     weightY(pl.x + 1.0, pl.y,       left.w,   data);
    aWY +=     weightY(pl.x - 1.0, pl.y - 1.0, right.x,  data);
    aWY +=     weightY(pl.x - 2.0, pl.y - 1.0, right.y,  data);
    aWY +=     weightY(pl.x - 2.0, pl.y,       right.z,  data);
    aWY +=     weightY(pl.x - 1.0, pl.y,       right.w,  data);

    float finalY = aWY.y / max(aWY.x, 1e-5);
    float maxY = max(max(left.y, left.z), max(right.x, right.w));
    float minY = min(min(left.y, left.z), min(right.x, right.w));
    float deltaY = clamp(EdgeSharpness * finalY, minY, maxY) - (pix.g - mean);
    pix = clamp(pix + vec3(deltaY), 0.0, 1.0);
  }
  u_o0 = vec4(pix, 1.0);
}
"#,
}];

// --- Jinc2 EWA Resampler with Anti-Ringing ---
const PASS_JINC: &[ShaderPass] = &[ShaderPass {
    id: "fx_jinc",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
uniform float windowSinc, sinc, ARStrength;
const float PI = 3.14159265358979323846;

float jincW(float x, float wa, float wb) {
  if (x < 1e-5) return wa * wb;
  return sin(x * wa) * sin(x * wb) / (x * x);
}

void main() {
  ivec2 sz = textureSize(u_t0, 0);
  vec2 pc = uv * vec2(sz);
  vec2 tc = floor(pc - 0.5) + 0.5;
  ivec2 base = ivec2(tc - 0.5);
  float wa = max(windowSinc, 0.001) * PI;
  float wb = max(sinc, 0.001) * PI;

  vec3 sum = vec3(0.0);
  float wsum = 0.0;
  vec3 lo = vec3(1.0), hi = vec3(0.0);

  for (int j = -1; j <= 2; j++) {
    for (int i = -1; i <= 2; i++) {
      vec2 samplePos = tc + vec2(float(i), float(j));
      float dist = length(pc - samplePos);
      float w = jincW(dist, wa, wb);
      vec3 c = texelFetch(u_t0, clamp(base + ivec2(i, j), ivec2(0), sz - 1), 0).rgb;
      sum += w * c;
      wsum += w;
      if (i >= 0 && i <= 1 && j >= 0 && j <= 1) {
        lo = min(lo, c);
        hi = max(hi, c);
      }
    }
  }
  vec3 col = sum / max(wsum, 1e-5);
  col = mix(col, clamp(col, lo, hi), ARStrength);
  u_o0 = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#,
}];

// --- SSimDownscaler (2-pass Structural Similarity Downscaler) ---
const PASS_SSIM_DOWNSCALER: &[ShaderPass] = &[
    // Pass 1: Local mean & variance statistics at Output size (box/gaussian)
    ShaderPass {
        id: "fx_ssim_p0",
        inputs: &[SlotRef::Input],
        outputs: &[0, 1],
        size: PassSize::Output,
        glsl: r#"
float lum(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }
void main() {
  vec2 scale = max(u_srcSize / max(u_dstSize, vec2(1.0)), vec2(1.0));
  vec2 pt = 1.0 / max(u_srcSize, vec2(1.0));
  vec3 meanC = vec3(0.0);
  float meanL2 = 0.0;
  float wsum = 0.0;
  for (int j = -1; j <= 1; j++) {
    for (int i = -1; i <= 1; i++) {
      vec2 off = vec2(float(i), float(j)) * scale * 0.5;
      float w = exp(-0.5 * dot(vec2(float(i), float(j)), vec2(float(i), float(j))));
      vec3 c = texture(u_t0, uv + off * pt).rgb;
      float y = lum(c);
      meanC += w * c;
      meanL2 += w * y * y;
      wsum += w;
    }
  }
  meanC /= wsum;
  meanL2 /= wsum;
  float yMean = lum(meanC);
  float varSrc = max(meanL2 - yMean * yMean, 0.0);
  u_o0 = vec4(meanC, yMean);
  u_o1 = vec4(varSrc, 0.0, 0.0, 1.0);
}
"#,
    },
    // Pass 2: Structural variance matching
    ShaderPass {
        id: "fx_ssim_p1",
        inputs: &[SlotRef::Temp(0), SlotRef::Temp(1)],
        outputs: &[],
        size: PassSize::Output,
        glsl: r#"
uniform float oversharp;
void main() {
  ivec2 sz = textureSize(u_t0, 0);
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec4 center = texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0);
  float avgL = 0.0, avgL2 = 0.0, avgVarSrc = 0.0, wsum = 0.0;
  for (int j = -1; j <= 1; j++) {
    for (int i = -1; i <= 1; i++) {
      ivec2 q = clamp(p + ivec2(i, j), ivec2(0), sz - 1);
      float w = (i == 0 && j == 0) ? 4.0 : ((i == 0 || j == 0) ? 2.0 : 1.0);
      float y = texelFetch(u_t0, q, 0).a;
      float vs = texelFetch(u_t1, q, 0).r;
      avgL += w * y;
      avgL2 += w * y * y;
      avgVarSrc += w * vs;
      wsum += w;
    }
  }
  avgL /= wsum;
  avgL2 /= wsum;
  avgVarSrc /= wsum;
  float varDst = max(avgL2 - avgL * avgL, 0.0);
  float r = sqrt((avgVarSrc + 1e-4) / (varDst + 1e-4));
  r = clamp(mix(1.0, r, clamp(oversharp * 0.65, 0.0, 2.0)), 0.75, 1.65);
  vec3 outC = center.rgb + (r - 1.0) * (center.rgb - vec3(avgL));
  u_o0 = vec4(clamp(outC, 0.0, 1.0), 1.0);
}
"#,
    },
];

// --- AdaptiveSharpen (edge-aware soft-knee sharpener) ---
const PASS_ADAPTIVE_SHARPEN: &[ShaderPass] = &[ShaderPass {
    id: "fx_adaptive_sharpen",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Input,
    glsl: r#"
uniform float curveHeight;
float lumaAS(vec3 c) { return sqrt(dot(c * c, vec3(0.2126, 0.7152, 0.0722))); }
vec3 fAt(ivec2 p, ivec2 sz) { return texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).rgb; }
void main() {
  ivec2 sz = textureSize(u_t0, 0);
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec3 c0 = fAt(p, sz);
  vec3 c1 = fAt(p + ivec2( 0, -1), sz);
  vec3 c2 = fAt(p + ivec2(-1,  0), sz);
  vec3 c3 = fAt(p + ivec2( 1,  0), sz);
  vec3 c4 = fAt(p + ivec2( 0,  1), sz);
  vec3 c5 = fAt(p + ivec2(-1, -1), sz);
  vec3 c6 = fAt(p + ivec2( 1, -1), sz);
  vec3 c7 = fAt(p + ivec2(-1,  1), sz);
  vec3 c8 = fAt(p + ivec2( 1,  1), sz);

  float l0 = lumaAS(c0);
  float l1 = lumaAS(c1), l2 = lumaAS(c2), l3 = lumaAS(c3), l4 = lumaAS(c4);
  float l5 = lumaAS(c5), l6 = lumaAS(c6), l7 = lumaAS(c7), l8 = lumaAS(c8);

  float blur = (4.0*l0 + 2.0*(l1+l2+l3+l4) + (l5+l6+l7+l8)) / 16.0;
  float diff = l0 - blur;
  float mn = min(l0, min(min(min(l1, l2), min(l3, l4)), min(min(l5, l6), min(l7, l8))));
  float mx = max(l0, max(max(max(l1, l2), max(l3, l4)), max(max(l5, l6), max(l7, l8))));
  float edge = clamp(abs(l1 - l4) + abs(l2 - l3), 0.0, 1.0);
  float scale = curveHeight * (1.0 - 0.5 * smoothstep(0.05, 0.35, edge));
  float sharpDiff = diff * scale;
  float maxPos = max(mx - l0, 0.0) * 0.75 + 0.015;
  float maxNeg = max(l0 - mn, 0.0) * 0.75 + 0.015;
  sharpDiff = clamp(sharpDiff, -maxNeg, maxPos);
  vec3 outC = c0 + vec3(sharpDiff);
  u_o0 = vec4(clamp(outC, 0.0, 1.0), 1.0);
}
"#,
}];

// --- FineSharp (micro-contrast luma sharpener with halo suppression) ---
const PASS_FINE_SHARP: &[ShaderPass] = &[ShaderPass {
    id: "fx_finesharp",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Input,
    glsl: r#"
uniform float sstr, cstr, xstr, xrep;
float lumaFS(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }
float yAt(ivec2 p, ivec2 sz) { return lumaFS(texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).rgb); }
void main() {
  ivec2 sz = textureSize(u_t0, 0);
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec3 c0 = texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).rgb;
  float y0 = lumaFS(c0);
  float y1 = yAt(p + ivec2( 0,-1), sz), y2 = yAt(p + ivec2(-1, 0), sz);
  float y3 = yAt(p + ivec2( 1, 0), sz), y4 = yAt(p + ivec2( 0, 1), sz);
  float y5 = yAt(p + ivec2(-1,-1), sz), y6 = yAt(p + ivec2( 1,-1), sz);
  float y7 = yAt(p + ivec2(-1, 1), sz), y8 = yAt(p + ivec2( 1, 1), sz);

  float avg = (4.0*y0 + 2.0*(y1+y2+y3+y4) + (y5+y6+y7+y8)) / 16.0;
  float sd = y0 - avg;
  float sharp = sign(sd) * pow(abs(sd), 0.75) * (sstr * 0.14);
  float mn = min(y0, min(min(y1, y2), min(y3, y4)));
  float mx = max(y0, max(max(y1, y2), max(y3, y4)));
  float ySharp = clamp(y0 + sharp, mix(mn, y0 + sharp, 1.0 - xrep), mix(mx, y0 + sharp, 1.0 - xrep));
  float eq = (ySharp - y0) * (1.0 - 0.15 * cstr) + (y0 - avg) * xstr * 0.25;
  u_o0 = vec4(clamp(c0 + vec3(eq), 0.0, 1.0), 1.0);
}
"#,
}];

// --- LumaSharpen ---
const PASS_LUMA_SHARPEN: &[ShaderPass] = &[ShaderPass {
    id: "fx_lumasharpen",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Input,
    glsl: r#"
uniform float sharpStrength, sharpClamp, offsetBias;
void main() {
  vec2 pt = 1.0 / max(u_srcSize, vec2(1.0));
  vec3 ori = texture(u_t0, uv).rgb;
  vec2 off = pt * 0.5 * offsetBias;
  vec3 blur = 0.25 * (
    texture(u_t0, uv + vec2( off.x, -off.y)).rgb +
    texture(u_t0, uv + vec2(-off.x, -off.y)).rgb +
    texture(u_t0, uv + vec2( off.x,  off.y)).rgb +
    texture(u_t0, uv + vec2(-off.x,  off.y)).rgb
  );
  vec3 sharp = ori - blur;
  vec3 coefLuma = vec3(0.2126, 0.7152, 0.0722) * sharpStrength * 1.5;
  float lumaDelta = clamp(dot(sharp, coefLuma), -sharpClamp, sharpClamp);
  u_o0 = vec4(clamp(ori + vec3(lumaDelta), 0.0, 1.0), 1.0);
}
"#,
}];

// --- Deband (haasn / mpv stochastic gradient debanding) ---
const PASS_DEBAND: &[ShaderPass] = &[ShaderPass {
    id: "fx_deband",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Input,
    glsl: r#"
uniform float threshold, range, iterations, grain;
float mod289(float x) { return x - floor(x / 289.0) * 289.0; }
float permute(float x) { return mod289((34.0 * x + 1.0) * x); }
float randH(float x) { return fract(x / 41.0); }

vec3 avgSample(vec2 pos, vec2 pt, float r, inout float h) {
  float dist = randH(h) * r;          h = permute(h);
  float dir  = randH(h) * 6.2831853;  h = permute(h);
  vec2 o = vec2(cos(dir), sin(dir)) * pt * dist;
  vec3 c0 = texture(u_t0, pos + vec2( o.x,  o.y)).rgb;
  vec3 c1 = texture(u_t0, pos + vec2(-o.y,  o.x)).rgb;
  vec3 c2 = texture(u_t0, pos + vec2(-o.x, -o.y)).rgb;
  vec3 c3 = texture(u_t0, pos + vec2( o.y, -o.x)).rgb;
  return 0.25 * (c0 + c1 + c2 + c3);
}

void main() {
  vec2 pt = 1.0 / max(u_srcSize, vec2(1.0));
  vec3 m = vec3(uv * 100.0, 4.6);
  float h = permute(permute(permute(m.x) + m.y) + m.z);
  vec3 col = texture(u_t0, uv).rgb;
  int iters = clamp(int(round(iterations)), 1, 10);
  for (int i = 1; i <= 10; i++) {
    if (i > iters) break;
    float fi = float(i);
    vec3 avg = avgSample(uv, pt, fi * range, h);
    vec3 diff = abs(col - avg);
    vec3 thres = vec3(threshold / (fi * 16384.0));
    col = mix(avg, col, step(thres, diff));
  }
  vec3 noise;
  noise.x = randH(h); h = permute(h);
  noise.y = randH(h); h = permute(h);
  noise.z = randH(h);
  col += (grain / 8192.0) * (noise - 0.5);
  u_o0 = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#,
}];

// --- FXAA High (Quality 3.11) ---
const PASS_FXAA_HIGH: &[ShaderPass] = &[ShaderPass {
    id: "fx_fxaa_high",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Input,
    glsl: r#"
float lumaFx(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
void main() {
  vec2 rcp = 1.0 / max(u_srcSize, vec2(1.0));
  vec3 rgbM = texture(u_t0, uv).rgb;
  float lumaM  = lumaFx(rgbM);
  float lumaN  = lumaFx(texture(u_t0, uv + vec2( 0.0, -rcp.y)).rgb);
  float lumaS  = lumaFx(texture(u_t0, uv + vec2( 0.0,  rcp.y)).rgb);
  float lumaW  = lumaFx(texture(u_t0, uv + vec2(-rcp.x,  0.0)).rgb);
  float lumaE  = lumaFx(texture(u_t0, uv + vec2( rcp.x,  0.0)).rgb);
  float rangeMin = min(lumaM, min(min(lumaN, lumaS), min(lumaW, lumaE)));
  float rangeMax = max(lumaM, max(max(lumaN, lumaS), max(lumaW, lumaE)));
  float range = rangeMax - rangeMin;
  if (range < max(0.0312, rangeMax * 0.125)) {
    u_o0 = vec4(rgbM, 1.0);
    return;
  }
  float lumaNW = lumaFx(texture(u_t0, uv + vec2(-rcp.x, -rcp.y)).rgb);
  float lumaNE = lumaFx(texture(u_t0, uv + vec2( rcp.x, -rcp.y)).rgb);
  float lumaSW = lumaFx(texture(u_t0, uv + vec2(-rcp.x,  rcp.y)).rgb);
  float lumaSE = lumaFx(texture(u_t0, uv + vec2( rcp.x,  rcp.y)).rgb);

  float lumaNS = lumaN + lumaS;
  float lumaWE = lumaW + lumaE;
  float subpix = clamp(abs((2.0 * (lumaNS + lumaWE) + (lumaNW + lumaNE + lumaSW + lumaSE)) / 12.0 - lumaM) / range, 0.0, 1.0);
  float subpixBlend = smoothstep(0.0, 1.0, subpix);
  subpixBlend = subpixBlend * subpixBlend * 0.75;

  float edgeHorz = abs(-2.0 * lumaW + lumaNW + lumaSW) + abs(-2.0 * lumaM + lumaN + lumaS) * 2.0 + abs(-2.0 * lumaE + lumaNE + lumaSE);
  float edgeVert = abs(-2.0 * lumaN + lumaNW + lumaNE) + abs(-2.0 * lumaM + lumaW + lumaE) * 2.0 + abs(-2.0 * lumaS + lumaSW + lumaSE);
  bool isHorz = edgeHorz >= edgeVert;

  float luma1 = isHorz ? lumaN : lumaW;
  float luma2 = isHorz ? lumaS : lumaE;
  float grad1 = abs(luma1 - lumaM);
  float grad2 = abs(luma2 - lumaM);
  bool is1Steepest = grad1 >= grad2;
  float gradScaled = 0.25 * max(grad1, grad2);

  float stepLen = isHorz ? rcp.y : rcp.x;
  float lumaLocalAvg = is1Steepest ? 0.5 * (luma1 + lumaM) : 0.5 * (luma2 + lumaM);
  if (is1Steepest) stepLen = -stepLen;

  vec2 curUv = uv;
  if (isHorz) curUv.y += stepLen * 0.5; else curUv.x += stepLen * 0.5;
  vec2 offset = isHorz ? vec2(rcp.x, 0.0) : vec2(0.0, rcp.y);
  vec2 uv1 = curUv - offset;
  vec2 uv2 = curUv + offset;
  float lumaEnd1 = lumaFx(texture(u_t0, uv1).rgb) - lumaLocalAvg;
  float lumaEnd2 = lumaFx(texture(u_t0, uv2).rgb) - lumaLocalAvg;
  bool reached1 = abs(lumaEnd1) >= gradScaled;
  bool reached2 = abs(lumaEnd2) >= gradScaled;
  for (int i = 0; i < 6; i++) {
    if (reached1 && reached2) break;
    if (!reached1) { uv1 -= offset * 1.5; lumaEnd1 = lumaFx(texture(u_t0, uv1).rgb) - lumaLocalAvg; reached1 = abs(lumaEnd1) >= gradScaled; }
    if (!reached2) { uv2 += offset * 1.5; lumaEnd2 = lumaFx(texture(u_t0, uv2).rgb) - lumaLocalAvg; reached2 = abs(lumaEnd2) >= gradScaled; }
  }
  float d1 = isHorz ? (uv.x - uv1.x) : (uv.y - uv1.y);
  float d2 = isHorz ? (uv2.x - uv.x) : (uv2.y - uv.y);
  bool isDir1 = d1 < d2;
  float distFinal = min(d1, d2);
  float edgeThick = d1 + d2;
  float pixelOffset = -distFinal / max(edgeThick, 1e-5) + 0.5;
  bool isLumaCenterSmaller = lumaM < lumaLocalAvg;
  bool correctVar = ((isDir1 ? lumaEnd1 : lumaEnd2) < 0.0) != isLumaCenterSmaller;
  float finalOffset = max(correctVar ? pixelOffset : 0.0, subpixBlend);
  vec2 finalUv = uv;
  if (isHorz) finalUv.y += finalOffset * stepLen; else finalUv.x += finalOffset * stepLen;
  u_o0 = vec4(texture(u_t0, finalUv).rgb, 1.0);
}
"#,
}];

// --- Anime4K Thin HQ (2-pass dark line thinning) ---
const PASS_A4K_THIN_HQ: &[ShaderPass] = &[
    // Pass 1: Sobel gradient of luma
    ShaderPass {
        id: "fx_a4k_thin_p0",
        inputs: &[SlotRef::Input],
        outputs: &[0],
        size: PassSize::Input,
        glsl: r#"
float yAt(ivec2 p, ivec2 sz) {
  return dot(texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).rgb, vec3(0.299, 0.587, 0.114));
}
void main() {
  ivec2 sz = textureSize(u_t0, 0);
  ivec2 p = ivec2(gl_FragCoord.xy);
  float tl = yAt(p + ivec2(-1,-1), sz), tc = yAt(p + ivec2(0,-1), sz), tr = yAt(p + ivec2(1,-1), sz);
  float ml = yAt(p + ivec2(-1, 0), sz), mc = yAt(p, sz),               mr = yAt(p + ivec2(1, 0), sz);
  float bl = yAt(p + ivec2(-1, 1), sz), bc = yAt(p + ivec2(0, 1), sz), br = yAt(p + ivec2(1, 1), sz);
  float gx = (tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl);
  float gy = (bl + 2.0 * bc + br) - (tl + 2.0 * tc + tr);
  float mag = length(vec2(gx, gy));
  u_o0 = vec4(gx, gy, mag, mc);
}
"#,
    },
    // Pass 2: Warp along inverted gradient toward brighter side to thin dark lines
    ShaderPass {
        id: "fx_a4k_thin_p1",
        inputs: &[SlotRef::Input, SlotRef::Temp(0)],
        outputs: &[],
        size: PassSize::Input,
        glsl: r#"
uniform float strength;
void main() {
  ivec2 sz = textureSize(u_t1, 0);
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec2 pt = 1.0 / vec2(sz);
  vec4 g = texelFetch(u_t1, clamp(p, ivec2(0), sz - 1), 0);
  // Compute gradient of gradient-magnitude (points away from dark line center)
  float gl = texelFetch(u_t1, clamp(p + ivec2(-1, 0), ivec2(0), sz - 1), 0).z;
  float gr = texelFetch(u_t1, clamp(p + ivec2( 1, 0), ivec2(0), sz - 1), 0).z;
  float gu = texelFetch(u_t1, clamp(p + ivec2( 0,-1), ivec2(0), sz - 1), 0).z;
  float gd = texelFetch(u_t1, clamp(p + ivec2( 0, 1), ivec2(0), sz - 1), 0).z;
  vec2 dir = vec2(gr - gl, gd - gu);
  float len = length(dir);
  vec2 warp = len > 1e-4 ? (dir / len) * clamp(len * strength * 0.45, 0.0, 1.25) * pt : vec2(0.0);
  vec3 c0 = texture(u_t0, uv).rgb;
  vec3 cW = texture(u_t0, uv + warp).rgb;
  // Only lighten/thin dark outlines, never darken bright areas
  float y0 = dot(c0, vec3(0.299, 0.587, 0.114));
  float yW = dot(cW, vec3(0.299, 0.587, 0.114));
  vec3 outC = yW > y0 ? mix(c0, cW, clamp(strength * 0.5, 0.0, 1.0)) : c0;
  u_o0 = vec4(clamp(outC, 0.0, 1.0), 1.0);
}
"#,
    },
];

// --- Anime4K Bilateral Mode Denoise ---
const PASS_A4K_BILATERAL: &[ShaderPass] = &[ShaderPass {
    id: "fx_a4k_bilateral",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Input,
    glsl: r#"
uniform float intensitySigma;
void main() {
  ivec2 sz = textureSize(u_t0, 0);
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec3 vc = texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).rgb;
  float inv2SigI = 1.0 / max(2.0 * intensitySigma * intensitySigma, 1e-5);
  float inv2SigS = 1.0 / (2.0 * 1.5 * 1.5);
  vec3 sum = vec3(0.0);
  float wsum = 0.0;
  for (int j = -2; j <= 2; j++) {
    for (int i = -2; i <= 2; i++) {
      vec3 v = texelFetch(u_t0, clamp(p + ivec2(i, j), ivec2(0), sz - 1), 0).rgb;
      vec3 d = v - vc;
      float ws = exp(-float(i * i + j * j) * inv2SigS);
      float wi = exp(-dot(d, d) * inv2SigI);
      float w = ws * wi;
      sum += w * v;
      wsum += w;
    }
  }
  u_o0 = vec4(clamp(sum / max(wsum, 1e-5), 0.0, 1.0), 1.0);
}
"#,
}];

// --- Pixel Art: Pixellate (area-averaged subpixel box) ---
const PASS_PIXELLATE: &[ShaderPass] = &[ShaderPass {
    id: "fx_pixellate",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
void main() {
  vec2 srcSz = vec2(textureSize(u_t0, 0));
  vec2 range = srcSz / max(u_dstSize, vec2(1.0));
  vec2 p = uv * srcSz;
  vec2 lo = p - 0.5 * range;
  vec2 hi = p + 0.5 * range;
  vec2 border = clamp(ceil(lo), lo, hi);
  vec2 w = clamp((hi - border) / max(range, vec2(1e-5)), 0.0, 1.0);
  ivec2 i0 = clamp(ivec2(floor(lo)), ivec2(0), ivec2(srcSz) - 1);
  ivec2 i1 = clamp(ivec2(floor(hi)), ivec2(0), ivec2(srcSz) - 1);
  vec3 c00 = texelFetch(u_t0, ivec2(i0.x, i0.y), 0).rgb;
  vec3 c10 = texelFetch(u_t0, ivec2(i1.x, i0.y), 0).rgb;
  vec3 c01 = texelFetch(u_t0, ivec2(i0.x, i1.y), 0).rgb;
  vec3 c11 = texelFetch(u_t0, ivec2(i1.x, i1.y), 0).rgb;
  vec3 outC = mix(mix(c00, c10, w.x), mix(c01, c11, w.x), w.y);
  u_o0 = vec4(outC, 1.0);
}
"#,
}];

// --- Pixel Art: SharpBilinear ---
const PASS_SHARP_BILINEAR: &[ShaderPass] = &[ShaderPass {
    id: "fx_sharp_bilinear",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
void main() {
  vec2 srcSz = vec2(textureSize(u_t0, 0));
  vec2 scale = max(floor(u_dstSize / max(srcSz, vec2(1.0))), vec2(1.0));
  vec2 texel = uv * srcSz;
  vec2 texelFloored = floor(texel);
  vec2 s = fract(texel);
  vec2 regionRange = 0.5 - 0.5 / scale;
  vec2 centerDist = s - 0.5;
  vec2 f = (centerDist - clamp(centerDist, -regionRange, regionRange)) * scale + 0.5;
  vec2 modTexel = (texelFloored + f) / srcSz;
  u_o0 = vec4(texture(u_t0, modTexel).rgb, 1.0);
}
"#,
}];

// --- Pixel Art: MMPX 2x (Morgan McGuire 2021) ---
const PASS_MMPX: &[ShaderPass] = &[ShaderPass {
    id: "fx_mmpx",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
vec3 srcPx(ivec2 p, ivec2 sz) { return texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).rgb; }
float lumaM(vec3 c) { return c.r + c.g + c.b; }
bool eq(vec3 a, vec3 b) { return all(lessThan(abs(a - b), vec3(0.002))); }
bool neq(vec3 a, vec3 b) { return !eq(a, b); }
bool all_eq2(vec3 B, vec3 A0, vec3 A1) { return eq(B, A0) && eq(B, A1); }
bool all_eq3(vec3 B, vec3 A0, vec3 A1, vec3 A2) { return eq(B, A0) && eq(B, A1) && eq(B, A2); }
bool all_eq4(vec3 B, vec3 A0, vec3 A1, vec3 A2, vec3 A3) { return eq(B, A0) && eq(B, A1) && eq(B, A2) && eq(B, A3); }
bool any_eq3(vec3 B, vec3 A0, vec3 A1, vec3 A2) { return eq(B, A0) || eq(B, A1) || eq(B, A2); }
bool none_eq2(vec3 B, vec3 A0, vec3 A1) { return neq(B, A0) && neq(B, A1); }
bool none_eq4(vec3 B, vec3 A0, vec3 A1, vec3 A2, vec3 A3) { return neq(B, A0) && neq(B, A1) && neq(B, A2) && neq(B, A3); }

void main() {
  ivec2 sz = textureSize(u_t0, 0);
  ivec2 fp = ivec2(gl_FragCoord.xy);
  ivec2 s = fp / 2;
  vec3 A = srcPx(s + ivec2(-1,-1), sz), B = srcPx(s + ivec2(0,-1), sz), C = srcPx(s + ivec2(1,-1), sz);
  vec3 D = srcPx(s + ivec2(-1, 0), sz), E = srcPx(s, sz),               F = srcPx(s + ivec2(1, 0), sz);
  vec3 G = srcPx(s + ivec2(-1, 1), sz), H = srcPx(s + ivec2(0, 1), sz), I = srcPx(s + ivec2(1, 1), sz);
  vec3 J = E, K = E, L = E, M = E;

  if (neq(A,E)||neq(B,E)||neq(C,E)||neq(D,E)||neq(F,E)||neq(G,E)||neq(H,E)||neq(I,E)) {
    vec3 P = srcPx(s + ivec2( 0,-2), sz), S = srcPx(s + ivec2( 0, 2), sz);
    vec3 Q = srcPx(s + ivec2(-2, 0), sz), R = srcPx(s + ivec2( 2, 0), sz);
    float Bl = lumaM(B), Dl = lumaM(D), El = lumaM(E), Fl = lumaM(F), Hl = lumaM(H);

    if ((eq(D,B) && neq(D,H) && neq(D,F)) && (El >= Dl || eq(E,A)) && any_eq3(E,A,C,G) && ((El < Dl) || neq(A,D) || neq(E,P) || neq(E,Q))) J = D;
    if ((eq(B,F) && neq(B,D) && neq(B,H)) && (El >= Bl || eq(E,C)) && any_eq3(E,A,C,I) && ((El < Bl) || neq(C,B) || neq(E,P) || neq(E,R))) K = B;
    if ((eq(H,D) && neq(H,F) && neq(H,B)) && (El >= Hl || eq(E,G)) && any_eq3(E,A,G,I) && ((El < Hl) || neq(G,H) || neq(E,S) || neq(E,Q))) L = H;
    if ((eq(F,H) && neq(F,B) && neq(F,D)) && (El >= Fl || eq(E,I)) && any_eq3(E,C,G,I) && ((El < Fl) || neq(I,H) || neq(E,R) || neq(E,S))) M = F;

    if ((neq(E,F) && all_eq4(E,C,I,D,Q) && all_eq2(F,B,H)) && neq(F, srcPx(s + ivec2( 3, 0), sz))) { K = F; M = F; }
    if ((neq(E,D) && all_eq4(E,A,G,F,R) && all_eq2(D,B,H)) && neq(D, srcPx(s + ivec2(-3, 0), sz))) { J = D; L = D; }
    if ((neq(E,H) && all_eq4(E,G,I,B,P) && all_eq2(H,D,F)) && neq(H, srcPx(s + ivec2( 0, 3), sz))) { L = H; M = H; }
    if ((neq(E,B) && all_eq4(E,A,C,H,S) && all_eq2(B,D,F)) && neq(B, srcPx(s + ivec2( 0,-3), sz))) { J = B; K = B; }
    if (Bl < El && all_eq4(E,G,H,I,S) && none_eq4(E,A,D,C,F)) { J = B; K = B; }
    if (Hl < El && all_eq4(E,A,B,C,P) && none_eq4(E,D,G,I,F)) { L = H; M = H; }
    if (Fl < El && all_eq4(E,A,D,G,Q) && none_eq4(E,B,C,I,H)) { K = F; M = F; }
    if (Dl < El && all_eq4(E,C,F,I,R) && none_eq4(E,B,A,G,H)) { J = D; L = D; }

    if (neq(H,B)) {
      if (neq(H,A) && neq(H,E) && neq(H,C)) {
        if (all_eq3(H,G,F,R) && none_eq2(H,D, srcPx(s + ivec2( 2,-1), sz))) L = M;
        if (all_eq3(H,I,D,Q) && none_eq2(H,F, srcPx(s + ivec2(-2,-1), sz))) M = L;
      }
      if (neq(B,I) && neq(B,G) && neq(B,E)) {
        if (all_eq3(B,A,F,R) && none_eq2(B,D, srcPx(s + ivec2( 2, 1), sz))) J = K;
        if (all_eq3(B,C,D,Q) && none_eq2(B,F, srcPx(s + ivec2(-2, 1), sz))) K = J;
      }
    }
    if (neq(F,D)) {
      if (neq(D,I) && neq(D,E) && neq(D,C)) {
        if (all_eq3(D,A,H,S) && none_eq2(D,B, srcPx(s + ivec2( 1, 2), sz))) J = L;
        if (all_eq3(D,G,B,P) && none_eq2(D,H, srcPx(s + ivec2( 1,-2), sz))) L = J;
      }
      if (neq(F,E) && neq(F,A) && neq(F,G)) {
        if (all_eq3(F,C,H,S) && none_eq2(F,B, srcPx(s + ivec2(-1, 2), sz))) K = M;
        if (all_eq3(F,I,B,P) && none_eq2(F,H, srcPx(s + ivec2(-1,-2), sz))) M = K;
      }
    }
  }
  int sub = (fp.x & 1) + 2 * (fp.y & 1);
  vec3 outC = (sub == 0) ? J : (sub == 1) ? K : (sub == 2) ? L : M;
  u_o0 = vec4(outC, 1.0);
}
"#,
}];

// --- xBRZ 2x (Zenju perceptual YCbCr edge-directed 2x pixel scaler) ---
const PASS_XBRZ_2X: &[ShaderPass] = &[ShaderPass {
    id: "fx_xbrz_2x",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
vec3 pxAt(ivec2 p, ivec2 sz) { return texelFetch(u_t0, clamp(p, ivec2(0), sz - 1), 0).rgb; }
float distYCbCr(vec3 a, vec3 b) {
  vec3 d = a - b;
  float y = 0.2627 * d.r + 0.6780 * d.g + 0.0593 * d.b;
  float cb = (d.b - y) * 0.56433;
  float cr = (d.r - y) * 0.67815;
  return sqrt(y * y + cb * cb + cr * cr);
}
bool eqCol(vec3 a, vec3 b) { return distYCbCr(a, b) < (30.0 / 255.0); }

// Corner blend helper for one quadrant (center E, orthogonal N & W, diagonal NW, outer neighbors)
vec3 blendCorner(vec3 E, vec3 N, vec3 W, vec3 NW, vec3 S, vec3 Ea, vec3 NE, vec3 SW, vec3 N2, vec3 W2) {
  if (eqCol(E, N) || eqCol(E, W)) return E;
  float dNW = distYCbCr(N, W);
  float dE  = distYCbCr(E, NW);
  // Compute directional dominance weight (xBRZ heuristic)
  float wDiag = distYCbCr(E, NE) + distYCbCr(E, SW) + distYCbCr(N, N2) + distYCbCr(W, W2) + 4.0 * dNW;
  float wOrtho = distYCbCr(N, NW) + distYCbCr(W, NW) + distYCbCr(E, S) + distYCbCr(E, Ea) + 4.0 * dE;
  if (wDiag < wOrtho && dNW < 0.22) {
    vec3 blendCol = (distYCbCr(E, N) < distYCbCr(E, W)) ? N : W;
    float steep = (distYCbCr(N, W2) * 2.2 <= distYCbCr(W, N2)) || (distYCbCr(W, N2) * 2.2 <= distYCbCr(N, W2)) ? 0.62 : 0.42;
    return mix(E, blendCol, steep);
  }
  return E;
}

void main() {
  ivec2 sz = textureSize(u_t0, 0);
  ivec2 fp = ivec2(gl_FragCoord.xy);
  ivec2 p = fp / 2;
  vec3 E  = pxAt(p, sz);
  vec3 N  = pxAt(p + ivec2( 0,-1), sz), S  = pxAt(p + ivec2( 0, 1), sz);
  vec3 W  = pxAt(p + ivec2(-1, 0), sz), Ea = pxAt(p + ivec2( 1, 0), sz);
  vec3 NW = pxAt(p + ivec2(-1,-1), sz), NE = pxAt(p + ivec2( 1,-1), sz);
  vec3 SW = pxAt(p + ivec2(-1, 1), sz), SE = pxAt(p + ivec2( 1, 1), sz);

  int sx = fp.x & 1;
  int sy = fp.y & 1;
  vec3 outC;
  if (sx == 0 && sy == 0) {
    outC = blendCorner(E, N, W, NW, S, Ea, NE, SW, pxAt(p + ivec2( 0,-2), sz), pxAt(p + ivec2(-2, 0), sz));
  } else if (sx == 1 && sy == 0) {
    outC = blendCorner(E, N, Ea, NE, S, W, NW, SE, pxAt(p + ivec2( 0,-2), sz), pxAt(p + ivec2( 2, 0), sz));
  } else if (sx == 0 && sy == 1) {
    outC = blendCorner(E, S, W, SW, N, Ea, SE, NW, pxAt(p + ivec2( 0, 2), sz), pxAt(p + ivec2(-2, 0), sz));
  } else {
    outC = blendCorner(E, S, Ea, SE, N, W, SW, NE, pxAt(p + ivec2( 0, 2), sz), pxAt(p + ivec2( 2, 0), sz));
  }
  u_o0 = vec4(clamp(outC, 0.0, 1.0), 1.0);
}
"#,
}];

// --- CRT-Geom (authentic curved CRT with phosphor dot-mask & scanlines) ---
const PASS_CRT_GEOM: &[ShaderPass] = &[ShaderPass {
    id: "fx_crt_geom",
    inputs: &[SlotRef::Input],
    outputs: &[],
    size: PassSize::Output,
    glsl: r#"
uniform float curvature, scanlineWeight, dotMask, CRTGamma, monitorGamma;

vec2 curveUv(vec2 xy) {
  vec2 c = xy * 2.0 - 1.0;
  vec2 off = abs(c.yx) / vec2(5.5, 4.5);
  c = c + c * off * off * curvature;
  return c * 0.5 + 0.5;
}

void main() {
  vec2 q = curvature > 0.001 ? curveUv(uv) : uv;
  if (q.x < 0.0 || q.x > 1.0 || q.y < 0.0 || q.y > 1.0) {
    u_o0 = vec4(0.0, 0.0, 0.0, 1.0);
    return;
  }
  vec2 srcSz = vec2(textureSize(u_t0, 0));
  vec2 p = q * srcSz;
  vec2 f = fract(p);
  vec2 sampleUv = (floor(p) + vec2(smoothstep(0.0, 1.0, f.x), 0.5)) / srcSz;
  vec3 col = pow(max(texture(u_t0, sampleUv).rgb, vec3(0.0)), vec3(CRTGamma));

  // Gaussian scanline profile
  float dy = abs(f.y - 0.5) * 2.0;
  float wid = mix(0.28, 0.62, max(max(col.r, col.g), col.b));
  float scan = exp(-dy * dy / (wid * wid * max(scanlineWeight * 2.2, 0.2)));
  col *= mix(1.0, scan, clamp(scanlineWeight * 2.0, 0.0, 0.95));

  // Aperture grille phosphor dot mask
  float maskPhase = mod(floor(gl_FragCoord.x), 3.0);
  vec3 mask = (maskPhase < 0.5) ? vec3(1.0, 1.0 - dotMask, 1.0 - dotMask)
            : (maskPhase < 1.5) ? vec3(1.0 - dotMask, 1.0, 1.0 - dotMask)
                                : vec3(1.0 - dotMask, 1.0 - dotMask, 1.0);
  col *= mask * (1.0 + dotMask * 0.55);

  // Subtle corner vignette
  vec2 vig = q * (1.0 - q);
  float v = clamp(pow(vig.x * vig.y * 16.0, 0.12 * curvature + 0.01), 0.0, 1.0);
  col *= v;

  col = pow(max(col, vec3(0.0)), vec3(1.0 / max(monitorGamma, 0.01)));
  u_o0 = vec4(clamp(col, 0.0, 1.0), 1.0);
}
"#,
}];
