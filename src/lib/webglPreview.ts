import { getEffectGraph } from "./tauri";
import {
  computeStepOutput,
  EFFECT_META,
  getParamVal,
  type Size2D,
  type Step,
  type WireShaderPass,
} from "../types/sumi";

const VERTEX_300 = `#version 300 es
out vec2 uv;
void main(){
  uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
  gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}
`;

const DISPLAY_300 = `#version 300 es
precision highp float;
precision highp sampler2D;
in vec2 uv;
out vec4 color;
uniform highp sampler2D src;
uniform highp sampler2D original;
uniform float strength;
uniform float split;
uniform float zoom;
uniform vec2 pan;
uniform vec2 fit;
void main(){
  vec2 limit = max(vec2(0.0), (1.0 - fit / zoom) * 0.5);
  vec2 q = (vec2(uv.x, 1.0 - uv.y) - 0.5) * fit / zoom + 0.5 + clamp(pan, -limit, limit);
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

function assemblePassEs300(pass: WireShaderPass): string {
  const lines = [
    "#version 300 es",
    "precision highp float;",
    "precision highp int;",
    "precision highp sampler2D;",
    "in vec2 uv;",
    "uniform vec2 u_srcSize;",
    "uniform vec2 u_dstSize;",
  ];
  for (let i = 0; i < pass.inputs.length; i++) {
    // Low-precision samples can turn equal-luma colors into a false FSR edge.
    lines.push(`uniform highp sampler2D u_t${i};`);
  }
  const nout = Math.max(1, pass.outputs.length);
  for (let i = 0; i < nout; i++) {
    lines.push(`layout(location = ${i}) out vec4 u_o${i};`);
  }
  return lines.join("\n") + "\n" + pass.glsl;
}

interface FboSlot {
  fbo: WebGLFramebuffer;
  tex: WebGLTexture;
  width: number;
  height: number;
}

interface TempTex {
  tex: WebGLTexture;
  width: number;
  height: number;
}

export class WebGLPreviewEngine {
  private gl: WebGL2RenderingContext;
  private passPrograms = new Map<string, WebGLProgram>();
  private displayProg: WebGLProgram | null = null;
  private vao: WebGLVertexArrayObject | null = null;
  private srcTex: WebGLTexture | null = null;
  private resultTex: WebGLTexture | null = null;
  private mrtFbo: WebGLFramebuffer | null = null;
  private mrtAttachments = 0;
  private outSlots: FboSlot[] = [];
  private tempSlots: (TempTex | null)[] = new Array(16).fill(null);
  private supportsHalfFloat: boolean;
  private srcSize: Size2D = { width: 0, height: 0 };
  private resultSize = this.srcSize;
  private generation = 0;
  private maxTexSize: number;
  private disposed = false;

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
    const viewport: Int32Array = gl.getParameter(gl.MAX_VIEWPORT_DIMS);
    this.maxTexSize = Math.min(gl.getParameter(gl.MAX_TEXTURE_SIZE), viewport[0], viewport[1]);
    this.vao = gl.createVertexArray();
    this.srcTex = gl.createTexture();
    this.mrtFbo = gl.createFramebuffer();
  }

  uploadImage(img: HTMLImageElement) {
    const gl = this.gl;
    if (!this.srcTex) return;
    this.srcSize = { width: img.naturalWidth, height: img.naturalHeight };
    if (Math.max(this.srcSize.width, this.srcSize.height) > this.maxTexSize) {
      throw new Error(`原图超出当前 WebGL 尺寸上限（${this.maxTexSize} 像素）`);
    }
    this.resultSize = this.srcSize;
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

  private compile(fsSource: string, label: string): WebGLProgram | null {
    const gl = this.gl;
    const vs = gl.createShader(gl.VERTEX_SHADER)!;
    gl.shaderSource(vs, VERTEX_300);
    gl.compileShader(vs);
    if (!gl.getShaderParameter(vs, gl.COMPILE_STATUS)) {
      console.error(`VS error [${label}]:`, gl.getShaderInfoLog(vs));
      gl.deleteShader(vs);
      return null;
    }

    const fs = gl.createShader(gl.FRAGMENT_SHADER)!;
    gl.shaderSource(fs, fsSource);
    gl.compileShader(fs);
    if (!gl.getShaderParameter(fs, gl.COMPILE_STATUS)) {
      console.error(`FS error [${label}]:`, gl.getShaderInfoLog(fs));
      gl.deleteShader(vs);
      gl.deleteShader(fs);
      return null;
    }

    const prog = gl.createProgram()!;
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);

    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      console.error(`Link error [${label}]:`, gl.getProgramInfoLog(prog));
      gl.deleteProgram(prog);
      return null;
    }
    return prog;
  }

  private getPassProgram(pass: WireShaderPass): WebGLProgram | null {
    const existing = this.passPrograms.get(pass.id);
    if (existing) return existing;
    const prog = this.compile(assemblePassEs300(pass), pass.id);
    if (prog) this.passPrograms.set(pass.id, prog);
    return prog;
  }

  private getDisplayProgram(): WebGLProgram | null {
    if (!this.displayProg) {
      this.displayProg = this.compile(DISPLAY_300, "display");
    }
    return this.displayProg;
  }

  private acquireOutSlot(
    w: number,
    h: number,
    input: WebGLTexture,
    skip: WebGLTexture
  ): FboSlot | null {
    if (w <= 0 || h <= 0) return null;

    for (const s of this.outSlots) {
      if (s.width === w && s.height === h && s.tex !== input && s.tex !== skip) {
        return s;
      }
    }

    const gl = this.gl;
    const tex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    this.setupTexParams();
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    const fbo = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
      gl.deleteFramebuffer(fbo);
      gl.deleteTexture(tex);
      return null;
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    const slot: FboSlot = { fbo, tex, width: w, height: h };
    this.outSlots.push(slot);
    return slot;
  }

  private ensureTempSlot(idx: number, w: number, h: number): WebGLTexture | null {
    if (w <= 0 || h <= 0) return null;

    while (this.tempSlots.length <= idx) {
      this.tempSlots.push(null);
    }
    const existing = this.tempSlots[idx];
    if (existing && existing.width === w && existing.height === h) {
      return existing.tex;
    }
    const gl = this.gl;
    if (existing) {
      gl.deleteTexture(existing.tex);
      this.tempSlots[idx] = null;
    }
    const tex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    this.setupTexParams();
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.RGBA16F,
      w,
      h,
      0,
      gl.RGBA,
      gl.HALF_FLOAT,
      null
    );
    this.tempSlots[idx] = { tex, width: w, height: h };
    return tex;
  }

  private clearSlots() {
    const gl = this.gl;
    for (const s of this.outSlots) {
      gl.deleteFramebuffer(s.fbo);
      gl.deleteTexture(s.tex);
    }
    this.outSlots = [];
    for (let i = 0; i < this.tempSlots.length; i++) {
      const t = this.tempSlots[i];
      if (t) {
        gl.deleteTexture(t.tex);
        this.tempSlots[i] = null;
      }
    }
  }

  async runChain(steps: Step[], target: Size2D) {
    if (this.disposed || !this.srcTex || this.srcSize.width === 0) return;

    // A slower IPC response must not overwrite a newer selection's textures.
    const generation = ++this.generation;
    const activeSteps = steps.filter((s) => s.enabled);
    const graphs = await Promise.all(activeSteps.map((s) => getEffectGraph(s.kind)));
    if (this.disposed || !this.srcTex || generation !== this.generation) return;

    const gl = this.gl;
    this.resultTex = this.srcTex;
    this.clearSlots();
    gl.bindVertexArray(this.vao);

    let result: WebGLTexture = this.srcTex;
    let curSize = { ...this.srcSize };

    for (let si = 0; si < activeSteps.length; si++) {
      const step = activeSteps[si];
      const graph = graphs[si];
      const base = result;
      const out = computeStepOutput(step, curSize, target);
      // Pixel shuffle reads one feature texel per 2×2 output block. Capping
      // only the viewport crops the luma plane while chroma spans the full image.
      if (Math.max(curSize.width, curSize.height, out.width, out.height) > this.maxTexSize ||
          out.width * out.height > 16_777_216) {
        throw new Error(`滤镜输出 ${out.width}×${out.height} 超出预览限制，请降低分辨率`);
      }

      let stepOutTex = base;
      const meta = EFFECT_META[step.kind];

      for (const pass of graph) {
        const passSz = pass.size === "input" ? curSize : out;
        const { width: drawW, height: drawH } = passSz;

        if (pass.outputs.length === 0) {
          const slot = this.acquireOutSlot(drawW, drawH, result, base);
          if (!slot) throw new Error("滤镜输出纹理分配失败");
          gl.bindFramebuffer(gl.FRAMEBUFFER, slot.fbo);
          gl.viewport(0, 0, slot.width, slot.height);
          stepOutTex = slot.tex;
        } else {
          // Signed neural features cannot be stored in normalized RGBA8.
          if (!this.supportsHalfFloat) {
            throw new Error("当前 WebGL 环境不支持此滤镜所需的浮点纹理，请使用原生渲染窗口");
          }
          const outTexs: WebGLTexture[] = [];
          for (const slotIdx of pass.outputs) {
            const t = this.ensureTempSlot(slotIdx, drawW, drawH);
            if (!t) throw new Error("滤镜中间纹理分配失败");
            outTexs.push(t);
          }

          gl.bindFramebuffer(gl.FRAMEBUFFER, this.mrtFbo);
          const drawBufs: number[] = [];
          for (let ai = 0; ai < outTexs.length; ai++) {
            const att = gl.COLOR_ATTACHMENT0 + ai;
            gl.framebufferTexture2D(gl.FRAMEBUFFER, att, gl.TEXTURE_2D, outTexs[ai], 0);
            drawBufs.push(att);
          }
          for (let ai = outTexs.length; ai < this.mrtAttachments; ai++) {
            gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + ai, gl.TEXTURE_2D, null, 0);
          }
          this.mrtAttachments = outTexs.length;
          gl.drawBuffers(drawBufs);
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error("滤镜帧缓冲不完整，请降低分辨率");
          }
          gl.viewport(0, 0, drawW, drawH);
        }

        const prog = this.getPassProgram(pass);
        if (!prog) throw new Error(`滤镜编译失败 · ${pass.id}`);
        gl.useProgram(prog);

        for (let ti = 0; ti < pass.inputs.length; ti++) {
          const ref = pass.inputs[ti];
          const tex =
            ref.kind === "input"
              ? base
              : (this.tempSlots[ref.slot]?.tex ?? base);
          gl.activeTexture(gl.TEXTURE0 + ti);
          gl.bindTexture(gl.TEXTURE_2D, tex);
          this.setupTexParams();
          gl.uniform1i(gl.getUniformLocation(prog, `u_t${ti}`), ti);
        }

        gl.uniform2f(gl.getUniformLocation(prog, "u_srcSize"), curSize.width, curSize.height);
        gl.uniform2f(gl.getUniformLocation(prog, "u_dstSize"), drawW, drawH);

        if (meta) {
          for (const spec of meta.specs) {
            gl.uniform1f(gl.getUniformLocation(prog, spec.key), getParamVal(step, spec));
          }
        }

        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }

      result = stepOutTex;
      curSize = out;
    }

    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    this.resultTex = result;
    this.resultSize = curSize;
  }

  // Canvas pixels per axis expressed in units of the fitted image.
  viewScale() {
    const { width, height } = this.resultSize;
    const canvas = this.gl.canvas;
    if (!width || !height) return { x: 1, y: 1 };
    const ratio = (canvas.width * height) / (canvas.height * width);
    return { x: Math.max(1, ratio), y: Math.max(1, 1 / ratio) };
  }

  present(strength: number, split: number, zoom = 1.0, panX = 0, panY = 0) {
    if (this.disposed || !this.srcTex || !this.resultTex) return;
    const gl = this.gl;
    const w = gl.canvas.width;
    const h = gl.canvas.height;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, w, h);
    gl.clearColor(0.043, 0.055, 0.075, 1.0);
    gl.clear(gl.COLOR_BUFFER_BIT);

    const prog = this.getDisplayProgram();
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
    const fit = this.viewScale();
    gl.uniform2f(gl.getUniformLocation(prog, "fit"), fit.x, fit.y);

    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindVertexArray(null);
  }

  dispose() {
    this.disposed = true;
    const gl = this.gl;
    this.clearSlots();
    for (const p of this.passPrograms.values()) {
      gl.deleteProgram(p);
    }
    this.passPrograms.clear();
    if (this.displayProg) gl.deleteProgram(this.displayProg);
    if (this.mrtFbo) gl.deleteFramebuffer(this.mrtFbo);
    if (this.srcTex) gl.deleteTexture(this.srcTex);
    if (this.vao) gl.deleteVertexArray(this.vao);
  }
}
