import { ANIME4K_CNN_SHADERS } from "./anime4kModels";
import { computeStepOutput, EFFECT_META, getParamVal, type Size2D, type Step } from "../types/sumi";

const VERTEX_300 = `#version 300 es
out vec2 uv;
void main(){
  uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
  gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}
`;

const HEADER_300 = `#version 300 es
precision highp float;
precision highp int;
in vec2 uv;
out vec4 color;
uniform sampler2D src;
uniform sampler2D original;
uniform float strength;
uniform float sharp;
uniform float split;
uniform int mode;
`;

const SHUFFLE_300 = `
void main(){
  ivec2 p = ivec2(gl_FragCoord.xy);
  float delta = texelFetch(src, p / 2, 0)[(p.x & 1) + 2 * (p.y & 1)];
  color = vec4(clamp(texture(original, uv).rgb + delta, 0.0, 1.0), 1.0);
}
`;

const EFFECT_300 = `
uniform float paramB, paramC, ARStrength, sharpness, contrast, blackLevel, brightBoost, saturation, luminance, targetGamma, monitorGamma, r, g, b;
float weight(float x){
  x = abs(x);
  if(mode == 8){ x = max(x * 3.14159265, 0.00001); return 3.0 * sin(x) * sin(x / 3.0) / (x * x); }
  float B = paramB, C = paramC;
  if(x < 1.0) return ((12.0 - 9.0*B - 6.0*C)*x*x*x + (-18.0 + 12.0*B + 6.0*C)*x*x + 6.0 - 2.0*B) / 6.0;
  return ((-B - 6.0*C)*x*x*x + (6.0*B + 30.0*C)*x*x + (-12.0*B - 48.0*C)*x + 8.0*B + 24.0*C) / 6.0;
}
vec3 resample(vec2 size){
  vec2 p = uv * size - 0.5, f = fract(p);
  vec3 c = vec3(0.0), lo = vec3(1.0), hi = vec3(0.0);
  int radius = mode == 8 ? 3 : 2;
  float total = 0.0;
  for(int j = 1 - radius; j <= radius; j++){
    for(int i = 1 - radius; i <= radius; i++){
      float w = weight(float(i) - f.x) * weight(float(j) - f.y);
      vec3 v = texture(src, (floor(p) + vec2(float(i), float(j)) + 0.5) / size).rgb;
      c += w * v;
      total += w;
      if(i >= 0 && i <= 1 && j >= 0 && j <= 1){ lo = min(lo, v); hi = max(hi, v); }
    }
  }
  c /= total;
  return mode == 8 ? mix(c, clamp(c, lo, hi), ARStrength) : c;
}
void main(){
  vec3 c = texture(src, uv).rgb;
  vec2 size = vec2(textureSize(src, 0));
  if(mode == 4){
    vec3 a = textureOffset(src, uv, ivec2(-1, 0)).rgb;
    vec3 t = textureOffset(src, uv, ivec2(1, 0)).rgb;
    vec3 d = textureOffset(src, uv, ivec2(0, -1)).rgb;
    vec3 e = textureOffset(src, uv, ivec2(0, 1)).rgb;
    float lo = min(c.g, min(min(a.g, t.g), min(d.g, e.g)));
    float hi = max(c.g, max(max(a.g, t.g), max(d.g, e.g)));
    float w = -sqrt(clamp(min(lo, 1.0 - hi) / max(hi, 0.0001), 0.0, 1.0)) / mix(8.0, 5.0, sharpness);
    c = (c + w * (a + t + d + e)) / (1.0 + 4.0 * w);
  } else if(mode == 5 || mode == 8){
    c = resample(size);
  } else if(mode == 6){
    c = texture(src, (floor(uv * size) + 0.5) / size).rgb;
  } else if(mode == 9){
    c = clamp(mix(vec3(max(max(c.r, c.g), c.b)), c, saturation) * luminance, 0.0, 1.0);
    c = clamp((c - 0.5) * contrast + 0.5 + brightBoost, 0.0, 1.0);
    c = clamp((c - blackLevel) / max(1.0 - blackLevel, 0.00001), 0.0, 1.0);
    c = pow(max(c, vec3(0.0)), vec3(targetGamma / monitorGamma)) * vec3(r, g, b);
  }
  color = vec4(clamp(c, 0.0, 1.0), 1.0);
}
`;

const DISPLAY_300 = `
uniform float zoom;
uniform vec2 pan;
void main(){
  vec2 q = (vec2(uv.x, 1.0 - uv.y) - 0.5) / zoom + 0.5 + pan;
  if(q.x < 0.0 || q.x > 1.0 || q.y < 0.0 || q.y > 1.0){
    color = vec4(0.043, 0.055, 0.075, 1.0);
    return;
  }
  float mask = uv.x < split ? 0.0 : strength;
  vec3 orig = texture(original, q).rgb;
  vec3 filt = texture(src, q).rgb;
  color = vec4(mix(orig, filt, mask), 1.0);
}
`;

interface FboSlot {
  fbo: WebGLFramebuffer;
  tex: WebGLTexture;
  width: number;
  height: number;
  half: boolean;
}

export class WebGLPreviewEngine {
  private gl: WebGL2RenderingContext;
  private programs: (WebGLProgram | null)[] = new Array(19).fill(null);
  private vao: WebGLVertexArrayObject | null = null;
  private srcTex: WebGLTexture | null = null;
  private resultTex: WebGLTexture | null = null;
  private slots: FboSlot[] = [];
  private supportsHalfFloat: boolean;
  private srcSize: Size2D = { width: 0, height: 0 };
  private maxTexSize: number;

  constructor(canvas: HTMLCanvasElement) {
    const gl = canvas.getContext("webgl2", {
      alpha: false,
      antialias: false,
      depth: false,
      stencil: false,
      preserveDrawingBuffer: false,
    });
    if (!gl) {
      throw new Error("WebGL2 不可用");
    }
    this.gl = gl;
    this.supportsHalfFloat = Boolean(
      gl.getExtension("EXT_color_buffer_float") ||
        gl.getExtension("EXT_color_buffer_half_float")
    );
    gl.getExtension("OES_texture_float_linear");
    gl.getExtension("OES_texture_half_float_linear");
    this.maxTexSize = gl.getParameter(gl.MAX_TEXTURE_SIZE);
    this.vao = gl.createVertexArray();
    this.srcTex = gl.createTexture();
  }

  uploadImage(img: HTMLImageElement) {
    const gl = this.gl;
    if (!this.srcTex) return;
    this.srcSize = { width: img.naturalWidth, height: img.naturalHeight };
    gl.bindTexture(gl.TEXTURE_2D, this.srcTex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 0);
    this.setupTexParams();
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, img);
    this.resultTex = this.srcTex;
  }

  private setupTexParams() {
    const gl = this.gl;
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  }

  private getProgram(i: number): WebGLProgram | null {
    if (this.programs[i]) return this.programs[i];
    const gl = this.gl;
    const body =
      i === 18
        ? DISPLAY_300
        : i === 17
          ? EFFECT_300
          : i === 16
            ? SHUFFLE_300
            : ANIME4K_CNN_SHADERS[i];

    const vs = gl.createShader(gl.VERTEX_SHADER)!;
    gl.shaderSource(vs, VERTEX_300);
    gl.compileShader(vs);
    if (!gl.getShaderParameter(vs, gl.COMPILE_STATUS)) {
      console.error("VS error:", gl.getShaderInfoLog(vs));
      return null;
    }

    const fs = gl.createShader(gl.FRAGMENT_SHADER)!;
    gl.shaderSource(fs, HEADER_300 + body);
    gl.compileShader(fs);
    if (!gl.getShaderParameter(fs, gl.COMPILE_STATUS)) {
      console.error(`FS error [${i}]:`, gl.getShaderInfoLog(fs));
      return null;
    }

    const prog = gl.createProgram()!;
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);

    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      console.error(`Link error [${i}]:`, gl.getProgramInfoLog(prog));
      return null;
    }
    this.programs[i] = prog;
    return prog;
  }

  private acquireSlot(
    w: number,
    h: number,
    wantHalf: boolean,
    input: WebGLTexture,
    skip: WebGLTexture
  ): FboSlot | null {
    const half = wantHalf && this.supportsHalfFloat;
    const cappedW = Math.min(w, this.maxTexSize, 4096);
    const cappedH = Math.min(h, this.maxTexSize, 4096);
    if (cappedW <= 0 || cappedH <= 0) return null;

    for (const s of this.slots) {
      if (
        s.width === cappedW &&
        s.height === cappedH &&
        s.half === half &&
        s.tex !== input &&
        s.tex !== skip
      ) {
        return s;
      }
    }

    const gl = this.gl;
    const tex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    this.setupTexParams();
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      half ? gl.RGBA16F : gl.RGBA8,
      cappedW,
      cappedH,
      0,
      gl.RGBA,
      half ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE,
      null
    );
    const fbo = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
      gl.deleteFramebuffer(fbo);
      gl.deleteTexture(tex);
      return null;
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    const slot: FboSlot = { fbo, tex, width: cappedW, height: cappedH, half };
    this.slots.push(slot);
    return slot;
  }

  private clearSlots() {
    const gl = this.gl;
    for (const s of this.slots) {
      gl.deleteFramebuffer(s.fbo);
      gl.deleteTexture(s.tex);
    }
    this.slots = [];
  }

  runChain(steps: Step[], target: Size2D) {
    if (!this.srcTex || this.srcSize.width === 0) return;
    const gl = this.gl;
    this.clearSlots();
    gl.bindVertexArray(this.vao);

    let result: WebGLTexture = this.srcTex;
    let curSize = { ...this.srcSize };

    for (const step of steps) {
      if (!step.enabled) continue;
      const base = result;
      const out = computeStepOutput(step, curSize, target);
      if (out.width * out.height > 16_777_216) break;

      const passes = step.kind < 2 ? 5 : step.kind < 4 ? 4 : 1;
      for (let i = 0; i < passes; i++) {
        const hidden = i + 1 < passes;
        const sz = hidden ? curSize : out;
        const slot = this.acquireSlot(sz.width, sz.height, hidden, result, base);
        if (!slot) break;

        gl.bindFramebuffer(gl.FRAMEBUFFER, slot.fbo);
        gl.viewport(0, 0, slot.width, slot.height);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, base);
        this.setupTexParams();
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, result);
        this.setupTexParams();

        const progIdx = step.kind >= 4 ? 17 : i === 4 ? 16 : step.kind * 4 + i;
        const prog = this.getProgram(progIdx);
        if (!prog) break;
        gl.useProgram(prog);
        gl.uniform1i(gl.getUniformLocation(prog, "src"), 0);
        gl.uniform1i(gl.getUniformLocation(prog, "original"), 1);
        gl.uniform1f(gl.getUniformLocation(prog, "strength"), 1.0);
        gl.uniform1i(gl.getUniformLocation(prog, "mode"), step.kind);

        const meta = EFFECT_META[step.kind];
        if (meta) {
          for (const spec of meta.specs) {
            gl.uniform1f(gl.getUniformLocation(prog, spec.key), getParamVal(step, spec));
          }
        }
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        result = slot.tex;
      }
      curSize = out;
    }

    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    this.resultTex = result;
  }

  present(strength: number, split: number, zoom = 1.0, panX = 0, panY = 0) {
    if (!this.srcTex || !this.resultTex) return;
    const gl = this.gl;
    const w = gl.canvas.width;
    const h = gl.canvas.height;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, w, h);
    gl.clearColor(0.043, 0.055, 0.075, 1.0);
    gl.clear(gl.COLOR_BUFFER_BIT);

    const prog = this.getProgram(18);
    if (!prog) return;
    gl.bindVertexArray(this.vao);
    gl.useProgram(prog);

    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.srcTex);
    this.setupTexParams();
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.resultTex);
    this.setupTexParams();

    gl.uniform1i(gl.getUniformLocation(prog, "src"), 0);
    gl.uniform1i(gl.getUniformLocation(prog, "original"), 1);
    gl.uniform1f(gl.getUniformLocation(prog, "strength"), strength / 100);
    gl.uniform1f(gl.getUniformLocation(prog, "split"), split);
    gl.uniform1f(gl.getUniformLocation(prog, "zoom"), zoom);
    gl.uniform2f(gl.getUniformLocation(prog, "pan"), panX, panY);

    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindVertexArray(null);
  }

  dispose() {
    const gl = this.gl;
    this.clearSlots();
    for (const p of this.programs) {
      if (p) gl.deleteProgram(p);
    }
    if (this.srcTex) gl.deleteTexture(this.srcTex);
    if (this.vao) gl.deleteVertexArray(this.vao);
  }
}
