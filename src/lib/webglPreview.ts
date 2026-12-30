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
in vec2 uv;
out vec4 color;
uniform highp sampler2D src;
uniform highp sampler2D original;
uniform float strength;
uniform float split;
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

function assemblePassEs300(pass: WireShaderPass): string {
  const lines = [
    "#version 300 es",
    "precision highp float;",
    "precision highp int;",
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
    this.maxTexSize = gl.getParameter(gl.MAX_TEXTURE_SIZE);
    this.vao = gl.createVertexArray();
    this.srcTex = gl.createTexture();
    this.mrtFbo = gl.createFramebuffer();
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
    const cappedW = Math.min(w, this.maxTexSize, 4096);
    const cappedH = Math.min(h, this.maxTexSize, 4096);
    if (cappedW <= 0 || cappedH <= 0) return null;

    for (const s of this.outSlots) {
      if (s.width === cappedW && s.height === cappedH && s.tex !== input && s.tex !== skip) {
        return s;
      }
    }

    const gl = this.gl;
    const tex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    this.setupTexParams();
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, cappedW, cappedH, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    const fbo = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
      gl.deleteFramebuffer(fbo);
      gl.deleteTexture(tex);
      return null;
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    const slot: FboSlot = { fbo, tex, width: cappedW, height: cappedH };
    this.outSlots.push(slot);
    return slot;
  }

  private ensureTempSlot(idx: number, w: number, h: number): WebGLTexture | null {
    const cappedW = Math.min(w, this.maxTexSize, 4096);
    const cappedH = Math.min(h, this.maxTexSize, 4096);
    if (cappedW <= 0 || cappedH <= 0) return null;

    while (this.tempSlots.length <= idx) {
      this.tempSlots.push(null);
    }
    const existing = this.tempSlots[idx];
    if (existing && existing.width === cappedW && existing.height === cappedH) {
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
    const half = this.supportsHalfFloat;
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
    this.tempSlots[idx] = { tex, width: cappedW, height: cappedH };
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

    // Prefetch all needed shader graphs before touching GL state
    const activeSteps = steps.filter((s) => s.enabled);
    const graphs = await Promise.all(activeSteps.map((s) => getEffectGraph(s.kind)));
    if (this.disposed || !this.srcTex) return;

    const gl = this.gl;
    this.clearSlots();
    gl.bindVertexArray(this.vao);

    let result: WebGLTexture = this.srcTex;
    let curSize = { ...this.srcSize };

    for (let si = 0; si < activeSteps.length; si++) {
      const step = activeSteps[si];
      const graph = graphs[si];
      const base = result;
      const out = computeStepOutput(step, curSize, target);
      if (out.width * out.height > 16_777_216) break;

      let stepOutTex = base;
      const meta = EFFECT_META[step.kind];

      for (const pass of graph) {
        const passSz = pass.size === "input" ? curSize : out;
        const drawW = Math.min(passSz.width, this.maxTexSize, 4096);
        const drawH = Math.min(passSz.height, this.maxTexSize, 4096);

        if (pass.outputs.length === 0) {
          const slot = this.acquireOutSlot(drawW, drawH, result, base);
          if (!slot) break;
          gl.bindFramebuffer(gl.FRAMEBUFFER, slot.fbo);
          gl.viewport(0, 0, slot.width, slot.height);
          stepOutTex = slot.tex;
        } else {
          const outTexs: WebGLTexture[] = [];
          for (const slotIdx of pass.outputs) {
            const t = this.ensureTempSlot(slotIdx, drawW, drawH);
            if (!t) break;
            outTexs.push(t);
          }
          if (outTexs.length !== pass.outputs.length) break;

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
            console.error("WebGL2 MRT framebuffer incomplete");
            break;
          }
          gl.viewport(0, 0, drawW, drawH);
        }

        const prog = this.getPassProgram(pass);
        if (!prog) break;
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
