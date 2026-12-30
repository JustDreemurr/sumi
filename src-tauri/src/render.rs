mod duplicate;
mod overlay;
mod readback;
pub(crate) use readback::Readback;

use crate::capture::CpuFrame;
use crate::chain::{Size2D, Step, KIND_SOFT};
use crate::gpu::SharedFrame;
use crate::models::CNN;
use crate::osd::{OsdBitmap, OsdRenderer, PerfHudData};
use crate::shaders::{
    assemble_pass_glsl, effect_graph, PassSize, ShaderPass, SlotRef, DISPLAY_SHADER,
    LEGACY_HEADER, OSD_FRAGMENT, OSD_VERTEX, SHUFFLE, VERTEX,
};
use glow::HasContext;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, Default)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl RectI {
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.width && py < self.y + self.height
    }
}

struct FboBuffer {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    size: Size2D,
    format: u32,
}

struct OsdTexture {
    tex: glow::Texture,
    width: u32,
    height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl HudCorner {
    pub fn from_str(s: &str) -> Self {
        match s {
            "top-left" => Self::TopLeft,
            "bottom-left" => Self::BottomLeft,
            "bottom-right" => Self::BottomRight,
            _ => Self::TopRight,
        }
    }
}

const TEX_UNIFORMS: [&str; 16] = [
    "u_t0", "u_t1", "u_t2", "u_t3", "u_t4", "u_t5", "u_t6", "u_t7", "u_t8", "u_t9", "u_t10",
    "u_t11", "u_t12", "u_t13", "u_t14", "u_t15",
];

struct TempSlot {
    tex: glow::Texture,
    size: Size2D,
}

pub struct Renderer {
    gl: glow::Context,
    programs: [Option<glow::Program>; 19],
    pass_programs: HashMap<String, glow::Program>,
    osd_program: Option<glow::Program>,
    buffers: Vec<FboBuffer>,
    mrt_fbo: glow::Framebuffer,
    mrt_attachments: usize,
    temp_slots: Vec<Option<TempSlot>>,
    result_tex: Option<glow::Texture>,
    target: Size2D,
    final_size: Size2D,
    bytes: i64,
    limit: i32,
    raw_tex: glow::Texture,
    cnn_sampler: glow::Sampler,
    pbos: [Option<glow::Buffer>; 2],
    pbo_idx: usize,
    pbo_bytes: usize,
    vao: glow::VertexArray,
    imports: Vec<(SharedFrame, glow::Texture)>,
    detector: Option<duplicate::Detector>,
    detection_failed: bool,
    cpu_storage: Size2D,
    allocated: Size2D,
    dirty: bool,
    rebuild: bool,

    pub error: Option<String>,
    pub gpu_failed: bool,
    pub rendered: u64,
    pub chain: Vec<Step>,
    pub bypass_chain: bool,
    strength: i32,
    pub split: f32,

    pub(crate) osd_scale: f32,
    osd: OsdRenderer,
    help_tex: Option<OsdTexture>,
    toast_tex: Option<OsdTexture>,
    hud_tex: Option<OsdTexture>,
}

impl Renderer {
    pub unsafe fn new(gl: glow::Context) -> Result<Self, String> {
        let limit = gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE);
        gl.clear_color(0.018, 0.021, 0.032, 1.0);
        let vao = gl
            .create_vertex_array()
            .map_err(|e| format!("无法创建 VAO: {e}"))?;
        let raw_tex = gl
            .create_texture()
            .map_err(|e| format!("无法创建纹理: {e}"))?;
        gl.bind_texture(glow::TEXTURE_2D, Some(raw_tex));
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::LINEAR as i32,
        );
        // Same-size convolution taps are at texel centres. Sample them directly,
        // leaving the source's linear filtering intact for upscaling and display.
        let cnn_sampler = gl
            .create_sampler()
            .map_err(|e| format!("无法创建采样器: {e}"))?;
        for (key, value) in [
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
            (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
        ] {
            gl.sampler_parameter_i32(cnn_sampler, key, value as i32);
        }
        let pbo0 = gl.create_buffer().ok();
        let pbo1 = gl.create_buffer().ok();
        let mrt_fbo = gl
            .create_framebuffer()
            .map_err(|e| format!("无法创建 MRT 帧缓冲: {e}"))?;

        Ok(Self {
            gl,
            programs: std::array::from_fn(|_| None),
            pass_programs: HashMap::new(),
            osd_program: None,
            buffers: Vec::new(),
            mrt_fbo,
            mrt_attachments: 0,
            temp_slots: (0..16).map(|_| None).collect(),
            result_tex: None,
            target: Size2D::new(0, 0),
            final_size: Size2D::new(0, 0),
            bytes: 0,
            limit,
            raw_tex,
            cnn_sampler,
            pbos: [pbo0, pbo1],
            pbo_idx: 0,
            pbo_bytes: 0,
            vao,
            imports: Vec::new(),
            detector: None,
            detection_failed: false,
            cpu_storage: Size2D::new(0, 0),
            allocated: Size2D::new(0, 0),
            dirty: true,
            rebuild: true,
            error: None,
            gpu_failed: false,
            rendered: 0,
            chain: Vec::new(),
            bypass_chain: false,
            strength: 100,
            split: 0.0,
            osd_scale: 1.0,
            osd: OsdRenderer::new(),
            help_tex: None,
            toast_tex: None,
            hud_tex: None,
        })
    }

    pub fn using_gpu_capture(&self, shared: &Option<SharedFrame>) -> bool {
        !self.imports.is_empty() && shared.is_some()
    }

    // Keep a small LRU for rotating swapchains. The last entry is the active
    // texture. Each entry retains its DMA-BUF file for as long as it is imported.
    unsafe fn dma_texture(&mut self, gpu: &SharedFrame) -> Option<glow::Texture> {
        const MAX_IMPORTS: usize = 4;
        if let Some((active, tex)) = self.imports.last() {
            if Arc::ptr_eq(active, gpu) {
                return Some(*tex);
            }
        }
        self.dirty = true;
        let tex = if let Some(i) = self
            .imports
            .iter()
            .position(|(old, _)| old.same_storage(gpu))
        {
            self.imports.remove(i).1
        } else {
            self.gl.active_texture(glow::TEXTURE0);
            let tex = gpu.import_texture(&self.gl)?;
            if self.imports.len() == MAX_IMPORTS {
                let (_frame, old) = self.imports.remove(0);
                self.gl.delete_texture(old);
            }
            tex
        };
        self.imports.push((Arc::clone(gpu), tex));
        Some(tex)
    }

    unsafe fn clear_imports(&mut self) {
        self.clear_detector();
        for (_frame, tex) in self.imports.drain(..) {
            self.gl.delete_texture(tex);
        }
    }

    pub fn reset_chain(&mut self) {
        self.rebuild = true;
        self.dirty = true;
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn set_strength(&mut self, strength: i32) {
        // At zero strength we may have cached only the original, even on a static scene.
        if (self.strength == 0) != (strength == 0) {
            self.mark_dirty();
        }
        self.strength = strength;
    }

    pub fn set_toast_text(&mut self, text: Option<&str>) {
        unsafe {
            if let Some(old) = self.toast_tex.take() {
                self.gl.delete_texture(old.tex);
            }
            if let Some(t) = text {
                if let Some(bmp) = self.osd.render_notice(t) {
                    self.toast_tex = self.upload_osd(&bmp);
                }
            }
        }
    }

    pub fn toggle_help(&mut self) {
        if self.help_tex.is_some() {
            self.close_help();
        } else if let Some(bmp) = self.osd.render_help() {
            self.help_tex = unsafe { self.upload_osd(&bmp) };
        }
    }

    pub fn close_help(&mut self) {
        if let Some(old) = self.help_tex.take() {
            unsafe { self.gl.delete_texture(old.tex) };
        }
    }

    pub fn set_perf_hud(&mut self, data: Option<&PerfHudData<'_>>) {
        unsafe {
            match data {
                None => {
                    if let Some(old) = self.hud_tex.take() {
                        self.gl.delete_texture(old.tex);
                    }
                }
                Some(d) => {
                    if let Some(bmp) = self.osd.render_perf_hud(d) {
                        if let Some(ref existing) = self.hud_tex {
                            if existing.width == bmp.width && existing.height == bmp.height {
                                self.gl.bind_texture(glow::TEXTURE_2D, Some(existing.tex));
                                self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
                                self.gl.tex_sub_image_2d(
                                    glow::TEXTURE_2D,
                                    0,
                                    0,
                                    0,
                                    bmp.width as i32,
                                    bmp.height as i32,
                                    glow::RGBA,
                                    glow::UNSIGNED_BYTE,
                                    glow::PixelUnpackData::Slice(Some(&bmp.rgba)),
                                );
                                return;
                            }
                        }
                        if let Some(old) = self.hud_tex.take() {
                            self.gl.delete_texture(old.tex);
                        }
                        self.hud_tex = self.upload_osd(&bmp);
                    }
                }
            }
        }
    }

    unsafe fn upload_osd(&self, bmp: &OsdBitmap) -> Option<OsdTexture> {
        let tex = self.gl.create_texture().ok()?;
        self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::LINEAR as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::LINEAR as i32,
        );
        self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
        self.gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            bmp.width as i32,
            bmp.height as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&bmp.rgba)),
        );
        Some(OsdTexture {
            tex,
            width: bmp.width,
            height: bmp.height,
        })
    }

    fn fits(&self, s: Size2D) -> bool {
        !s.is_empty()
            && (s.width as i32) <= self.limit
            && (s.height as i32) <= self.limit
            && (s.width as i64) * (s.height as i64) <= 33_554_432
    }

    unsafe fn get_buffer(
        &mut self,
        s: Size2D,
        half: bool,
        input: glow::Texture,
        skip: glow::Texture,
    ) -> Option<(glow::Framebuffer, glow::Texture, Size2D)> {
        let format = if half { glow::RGBA16F } else { glow::RGBA8 };
        for b in &self.buffers {
            if b.size == s && b.format == format && b.tex != input && b.tex != skip {
                return Some((b.fbo, b.tex, b.size));
            }
        }
        self.bytes += (s.width as i64) * (s.height as i64) * if half { 8 } else { 4 };
        if self.bytes > 768 * 1024 * 1024 || !self.fits(s) {
            self.error = Some("滤镜链需要过大的纹理，请降低中间分辨率或减少放大次数".into());
            return None;
        }
        let tex = match self.gl.create_texture() {
            Ok(t) => t,
            Err(_) => {
                self.error = Some("无法分配滤镜纹理".into());
                return None;
            }
        };
        self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::LINEAR as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::LINEAR as i32,
        );
        let pixel_type = if half {
            glow::HALF_FLOAT
        } else {
            glow::UNSIGNED_BYTE
        };
        self.gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            format as i32,
            s.width as i32,
            s.height as i32,
            0,
            glow::RGBA,
            pixel_type,
            glow::PixelUnpackData::Slice(None),
        );

        let fbo = match self.gl.create_framebuffer() {
            Ok(f) => f,
            Err(_) => {
                self.gl.delete_texture(tex);
                self.error = Some("无法创建帧缓冲".into());
                return None;
            }
        };
        self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        self.gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(tex),
            0,
        );
        if self.gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl.delete_framebuffer(fbo);
            self.gl.delete_texture(tex);
            self.error = Some("无法分配滤镜纹理".into());
            return None;
        }
        self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);

        self.buffers.push(FboBuffer {
            fbo,
            tex,
            size: s,
            format,
        });
        Some((fbo, tex, s))
    }

    unsafe fn ensure_temp_slot(&mut self, slot: usize, s: Size2D) -> Option<glow::Texture> {
        if slot >= self.temp_slots.len() {
            self.temp_slots.resize_with(slot + 1, || None);
        }
        if let Some(ref existing) = self.temp_slots[slot] {
            if existing.size == s {
                return Some(existing.tex);
            }
            let old_bytes = (existing.size.width as i64) * (existing.size.height as i64) * 8;
            self.bytes = (self.bytes - old_bytes).max(0);
            self.gl.delete_texture(existing.tex);
            self.temp_slots[slot] = None;
        }

        let add_bytes = (s.width as i64) * (s.height as i64) * 8;
        if self.bytes + add_bytes > 768 * 1024 * 1024 || !self.fits(s) {
            self.error = Some("滤镜链需要过大的中间纹理池，请降低中间分辨率或改用轻量模型".into());
            return None;
        }
        let tex = match self.gl.create_texture() {
            Ok(t) => t,
            Err(_) => {
                self.error = Some("无法分配神经网络特征纹理".into());
                return None;
            }
        };
        self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::LINEAR as i32,
        );
        self.gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::LINEAR as i32,
        );
        self.gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA16F as i32,
            s.width as i32,
            s.height as i32,
            0,
            glow::RGBA,
            glow::HALF_FLOAT,
            glow::PixelUnpackData::Slice(None),
        );
        self.bytes += add_bytes;
        self.temp_slots[slot] = Some(TempSlot { tex, size: s });
        Some(tex)
    }

    unsafe fn clear_buffers(&mut self) {
        for b in self.buffers.drain(..) {
            self.gl.delete_framebuffer(b.fbo);
            self.gl.delete_texture(b.tex);
        }
        for slot in &mut self.temp_slots {
            if let Some(t) = slot.take() {
                self.gl.delete_texture(t.tex);
            }
        }
        self.bytes = 0;
    }

    unsafe fn compile_program(
        &self,
        vs_src: &str,
        fs_src: &str,
    ) -> Result<glow::Program, String> {
        let program = self
            .gl
            .create_program()
            .map_err(|e| format!("create_program: {e}"))?;
        let vs = self
            .gl
            .create_shader(glow::VERTEX_SHADER)
            .map_err(|e| format!("create_shader vs: {e}"))?;
        self.gl.shader_source(vs, vs_src);
        self.gl.compile_shader(vs);
        if !self.gl.get_shader_compile_status(vs) {
            let log = self.gl.get_shader_info_log(vs);
            self.gl.delete_shader(vs);
            self.gl.delete_program(program);
            return Err(format!("Vertex shader compile error: {log}"));
        }

        let fs = self
            .gl
            .create_shader(glow::FRAGMENT_SHADER)
            .map_err(|e| format!("create_shader fs: {e}"))?;
        self.gl.shader_source(fs, fs_src);
        self.gl.compile_shader(fs);
        if !self.gl.get_shader_compile_status(fs) {
            let log = self.gl.get_shader_info_log(fs);
            self.gl.delete_shader(vs);
            self.gl.delete_shader(fs);
            self.gl.delete_program(program);
            return Err(format!("Fragment shader compile error: {log}"));
        }

        self.gl.attach_shader(program, vs);
        self.gl.attach_shader(program, fs);
        self.gl.link_program(program);
        self.gl.detach_shader(program, vs);
        self.gl.detach_shader(program, fs);
        self.gl.delete_shader(vs);
        self.gl.delete_shader(fs);

        if !self.gl.get_program_link_status(program) {
            let log = self.gl.get_program_info_log(program);
            self.gl.delete_program(program);
            return Err(format!("Shader link error: {log}"));
        }
        Ok(program)
    }

    unsafe fn program(&mut self, i: usize) -> Option<glow::Program> {
        if self.programs[i].is_none() {
            let body = match i {
                18 => DISPLAY_SHADER,
                16 => SHUFFLE,
                _ => CNN[i],
            };
            let fs_src = format!("{LEGACY_HEADER}{body}");
            match self.compile_program(VERTEX, &fs_src) {
                Ok(p) => self.programs[i] = Some(p),
                Err(e) => {
                    eprintln!("Sumi shader error [{i}]: {e}");
                    self.error = Some(e);
                    return None;
                }
            }
        }
        let p = self.programs[i]?;
        self.gl.use_program(Some(p));
        if let Some(loc) = self.gl.get_uniform_location(p, "src") {
            self.gl.uniform_1_i32(Some(&loc), 0);
        }
        if let Some(loc) = self.gl.get_uniform_location(p, "original") {
            self.gl.uniform_1_i32(Some(&loc), 1);
        }
        Some(p)
    }

    unsafe fn pass_program(&mut self, pass: &ShaderPass) -> Option<glow::Program> {
        if !self.pass_programs.contains_key(pass.id) {
            let fs_src = assemble_pass_glsl(pass, false);
            match self.compile_program(VERTEX, &fs_src) {
                Ok(p) => {
                    self.pass_programs.insert(pass.id.to_string(), p);
                }
                Err(e) => {
                    eprintln!("Sumi pass shader error [{}]: {e}", pass.id);
                    self.error = Some(e);
                    return None;
                }
            }
        }
        self.pass_programs.get(pass.id).copied()
    }

    unsafe fn osd_program(&mut self) -> Option<glow::Program> {
        if self.osd_program.is_none() {
            if let Ok(p) = self.compile_program(OSD_VERTEX, OSD_FRAGMENT) {
                self.osd_program = Some(p);
            }
        }
        self.osd_program
    }

    unsafe fn bind_image(&self, tex: glow::Texture) {
        self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    }

    pub fn physical_area(&self, canvas: Size2D, source_size: Size2D) -> RectI {
        if source_size.is_empty() || canvas.is_empty() {
            return RectI::default();
        }
        let mut s = source_size;
        let mut integer = false;
        if !self.bypass_chain {
            for step in &self.chain {
                if step.enabled {
                    s = step.output(s, canvas);
                    if step.scalable() || step.is_double() {
                        integer = step.scalable() && step.scaling_type == 4;
                    }
                    if s.width > 32768 || s.height > 32768 {
                        return RectI {
                            x: 0,
                            y: 0,
                            width: canvas.width as i32,
                            height: canvas.height as i32,
                        };
                    }
                }
            }
        }
        if !integer || s.width > canvas.width || s.height > canvas.height {
            let scale = (canvas.width as f64 / s.width as f64)
                .min(canvas.height as f64 / s.height as f64);
            s.width = (s.width as f64 * scale).round().max(1.0) as u32;
            s.height = (s.height as f64 * scale).round().max(1.0) as u32;
        }
        RectI {
            x: ((canvas.width as i32 - s.width as i32) / 2).max(0),
            y: ((canvas.height as i32 - s.height as i32) / 2).max(0),
            width: s.width as i32,
            height: s.height as i32,
        }
    }

    pub unsafe fn paint(
        &mut self,
        canvas: Size2D,
        frame: &CpuFrame,
        shared: &mut Option<SharedFrame>,
        toast_alpha: f32,
        show_hud: bool,
        hud_corner: HudCorner,
    ) {
        if self.error.is_some() {
            return;
        }
        let src_size = shared
            .as_ref()
            .map(|g| g.size)
            .unwrap_or_else(|| frame.size());
        if src_size.is_empty() || canvas.is_empty() {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
            self.draw_osd(canvas, toast_alpha, show_hud, hud_corner);
            return;
        }

        self.gl.bind_vertex_array(Some(self.vao));

        if self.allocated != src_size {
            self.allocated = src_size;
            if !self.fits(self.allocated) {
                self.error = Some("输入图像超出尺寸上限".into());
                return;
            }
            self.reset_chain();
        }

        if canvas != self.target {
            self.target = canvas;
            self.reset_chain();
        }

        let input_tex = if let Some(gpu) = shared.as_ref() {
            let Some(tex) = self.dma_texture(gpu) else {
                eprintln!("Sumi: DMA-BUF import unavailable, falling back to CPU capture");
                *shared = None;
                self.gpu_failed = true;
                return;
            };
            tex
        } else {
            if !self.imports.is_empty() {
                self.clear_imports();
                self.dirty = true;
            }
            self.raw_tex
        };

        if self.dirty {
            // The pool may recycle the previous result during this paint.
            self.result_tex = None;
            self.gl.active_texture(glow::TEXTURE0);
            self.bind_image(input_tex);
            if shared.is_none() {
                self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
                if self.cpu_storage != self.allocated {
                    self.gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RGBA8 as i32,
                        self.allocated.width as i32,
                        self.allocated.height as i32,
                        0,
                        glow::BGRA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(None),
                    );
                    self.cpu_storage = self.allocated;
                    self.pbo_bytes = 0;
                }
                let expected = (self.allocated.width as usize) * (self.allocated.height as usize) * 4;
                if frame.bgra.len() >= expected {
                    if let Some(pbo) = self.pbos[self.pbo_idx] {
                        self.pbo_idx ^= 1;
                        self.gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, Some(pbo));
                        // Orphan previous buffer storage to avoid GPU/CPU sync stall
                        self.gl.buffer_data_size(
                            glow::PIXEL_UNPACK_BUFFER,
                            expected as i32,
                            glow::STREAM_DRAW,
                        );
                        self.gl.buffer_sub_data_u8_slice(
                            glow::PIXEL_UNPACK_BUFFER,
                            0,
                            &frame.bgra[..expected],
                        );
                        self.gl.tex_sub_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            0,
                            0,
                            self.allocated.width as i32,
                            self.allocated.height as i32,
                            glow::BGRA,
                            glow::UNSIGNED_BYTE,
                            glow::PixelUnpackData::BufferOffset(0),
                        );
                        self.gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
                        self.pbo_bytes = expected;
                    } else {
                        self.gl.tex_sub_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            0,
                            0,
                            self.allocated.width as i32,
                            self.allocated.height as i32,
                            glow::BGRA,
                            glow::UNSIGNED_BYTE,
                            glow::PixelUnpackData::Slice(Some(&frame.bgra[..expected])),
                        );
                    }
                }
            }

            let mut result = input_tex;
            self.final_size = self.allocated;
            if self.rebuild {
                self.clear_buffers();
                self.rebuild = false;
            }

            let chain_snapshot = if self.bypass_chain || self.strength == 0 {
                Vec::new()
            } else {
                self.chain.clone()
            };
            for s in &chain_snapshot {
                if !s.enabled {
                    continue;
                }
                let base = result;
                let step_in_size = self.final_size;
                let out = s.output(step_in_size, self.target);

                if s.kind <= KIND_SOFT {
                    // Legacy Anime4K-S 4/5-pass single-output pipeline
                    let passes = if s.is_double() { 5 } else { 4 };
                    for i in 0..passes {
                        let hidden = i + 1 < passes;
                        let sz = if hidden { step_in_size } else { out };
                        let Some((fbo, tex, bsize)) = self.get_buffer(sz, hidden, result, base) else {
                            return;
                        };
                        self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                        self.gl
                            .viewport(0, 0, bsize.width as i32, bsize.height as i32);
                        self.gl.active_texture(glow::TEXTURE1);
                        self.bind_image(base);
                        self.gl.active_texture(glow::TEXTURE0);
                        self.bind_image(result);

                        let prog_idx = if i == 4 { 16 } else { s.kind * 4 + i };
                        let Some(p) = self.program(prog_idx) else {
                            return;
                        };
                        if let Some(loc) = self.gl.get_uniform_location(p, "strength") {
                            self.gl.uniform_1_f32(Some(&loc), 1.0);
                        }
                        self.gl.bind_sampler(0, Some(self.cnn_sampler));
                        self.gl.draw_arrays(glow::TRIANGLES, 0, 3);
                        self.gl.bind_sampler(0, None);
                        result = tex;
                    }
                } else {
                    // Unified multi-pass MRT shader graph (all neural & analytical Magpie effects)
                    let graph = effect_graph(s.kind);
                    let mut step_out_tex = base;
                    for pass in graph {
                        let pass_sz = match pass.size {
                            PassSize::Input => step_in_size,
                            PassSize::Output => out,
                        };

                        if pass.outputs.is_empty() {
                            let Some((fbo, tex, bsize)) = self.get_buffer(pass_sz, false, result, base) else {
                                return;
                            };
                            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                            self.gl
                                .viewport(0, 0, bsize.width as i32, bsize.height as i32);
                            step_out_tex = tex;
                        } else {
                            let mut out_texs = Vec::with_capacity(pass.outputs.len());
                            for &slot_idx in pass.outputs {
                                let Some(tex) = self.ensure_temp_slot(slot_idx as usize, pass_sz) else {
                                    return;
                                };
                                out_texs.push(tex);
                            }
                            self.gl
                                .bind_framebuffer(glow::FRAMEBUFFER, Some(self.mrt_fbo));
                            let mut draw_bufs = Vec::with_capacity(out_texs.len());
                            for (ai, tex) in out_texs.iter().enumerate() {
                                let att = glow::COLOR_ATTACHMENT0 + ai as u32;
                                self.gl.framebuffer_texture_2d(
                                    glow::FRAMEBUFFER,
                                    att,
                                    glow::TEXTURE_2D,
                                    Some(*tex),
                                    0,
                                );
                                draw_bufs.push(att);
                            }
                            for ai in out_texs.len()..self.mrt_attachments {
                                let att = glow::COLOR_ATTACHMENT0 + ai as u32;
                                self.gl.framebuffer_texture_2d(
                                    glow::FRAMEBUFFER,
                                    att,
                                    glow::TEXTURE_2D,
                                    None,
                                    0,
                                );
                            }
                            self.mrt_attachments = out_texs.len();
                            self.gl.draw_buffers(&draw_bufs);
                            if self.gl.check_framebuffer_status(glow::FRAMEBUFFER)
                                != glow::FRAMEBUFFER_COMPLETE
                            {
                                self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                                self.error = Some("MRT 帧缓冲不完整，请检查 GPU 驱动支持".into());
                                return;
                            }
                            self.gl
                                .viewport(0, 0, pass_sz.width as i32, pass_sz.height as i32);
                        }

                        let Some(p) = self.pass_program(pass) else {
                            return;
                        };
                        self.gl.use_program(Some(p));

                        for (ti, &slot_ref) in pass.inputs.iter().enumerate() {
                            let tex = match slot_ref {
                                SlotRef::Input => base,
                                SlotRef::Temp(idx) => {
                                    match self.temp_slots.get(idx as usize).and_then(|o| o.as_ref()) {
                                        Some(t) => t.tex,
                                        None => base,
                                    }
                                }
                            };
                            self.gl.active_texture(glow::TEXTURE0 + ti as u32);
                            self.bind_image(tex);
                            if let Some(&uname) = TEX_UNIFORMS.get(ti) {
                                if let Some(loc) = self.gl.get_uniform_location(p, uname) {
                                    self.gl.uniform_1_i32(Some(&loc), ti as i32);
                                }
                            }
                        }

                        if let Some(loc) = self.gl.get_uniform_location(p, "u_srcSize") {
                            self.gl.uniform_2_f32(
                                Some(&loc),
                                step_in_size.width as f32,
                                step_in_size.height as f32,
                            );
                        }
                        if let Some(loc) = self.gl.get_uniform_location(p, "u_dstSize") {
                            self.gl.uniform_2_f32(
                                Some(&loc),
                                pass_sz.width as f32,
                                pass_sz.height as f32,
                            );
                        }
                        for spec in s.specs() {
                            if let Some(loc) = self.gl.get_uniform_location(p, spec.key) {
                                self.gl.uniform_1_f32(Some(&loc), s.val(spec) as f32);
                            }
                        }

                        self.gl.draw_arrays(glow::TRIANGLES, 0, 3);
                    }
                    result = step_out_tex;
                }
                self.final_size = out;
            }
            self.result_tex = Some(result);
            self.dirty = false;
            self.rendered += 1;
        }

        let Some(result_tex) = self.result_tex else {
            return;
        };

        self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        self.gl.active_texture(glow::TEXTURE1);
        self.bind_image(input_tex);
        self.gl.active_texture(glow::TEXTURE0);
        self.bind_image(result_tex);

        let r = self.physical_area(canvas, src_size);
        // The opaque display pass overwrites the viewport. Only letterboxing
        // needs a clear, after the off-screen work is finished.
        if r.width != canvas.width as i32 || r.height != canvas.height as i32 {
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        self.gl.viewport(
            r.x,
            canvas.height as i32 - r.y - r.height,
            r.width,
            r.height,
        );
        let Some(p) = self.program(18) else {
            return;
        };
        let eff_strength = if self.bypass_chain {
            1.0
        } else {
            self.strength as f32 / 100.0
        };
        let eff_split = if self.bypass_chain { 0.0 } else { self.split };
        if let Some(loc) = self.gl.get_uniform_location(p, "strength") {
            self.gl.uniform_1_f32(Some(&loc), eff_strength);
        }
        if let Some(loc) = self.gl.get_uniform_location(p, "split") {
            self.gl.uniform_1_f32(Some(&loc), eff_split);
        }
        self.gl.draw_arrays(glow::TRIANGLES, 0, 3);
        self.gl.use_program(None);
        self.gl.bind_vertex_array(None);

        self.draw_osd(canvas, toast_alpha, show_hud, hud_corner);
    }

    unsafe fn draw_osd(
        &mut self,
        canvas: Size2D,
        toast_alpha: f32,
        show_hud: bool,
        hud_corner: HudCorner,
    ) {
        if toast_alpha <= 0.01 && !show_hud && self.help_tex.is_none() {
            return;
        }
        let Some(prog) = self.osd_program() else {
            return;
        };
        self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        self.gl
            .viewport(0, 0, canvas.width as i32, canvas.height as i32);
        self.gl.enable(glow::BLEND);
        self.gl
            .blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        self.gl.bind_vertex_array(Some(self.vao));
        self.gl.use_program(Some(prog));
        self.gl.active_texture(glow::TEXTURE0);
        if let Some(loc) = self.gl.get_uniform_location(prog, "osdTex") {
            self.gl.uniform_1_i32(Some(&loc), 0);
        }
        if let Some(loc) = self.gl.get_uniform_location(prog, "viewport") {
            self.gl
                .uniform_2_f32(Some(&loc), canvas.width as f32, canvas.height as f32);
        }

        let draw = |texture: &OsdTexture, rect: overlay::Rect, alpha: f32| {
            let [x, y, w, h] = rect;
            if w <= 0.0 || h <= 0.0 {
                return;
            }
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture.tex));
            if let Some(loc) = self.gl.get_uniform_location(prog, "rect") {
                self.gl.uniform_4_f32(Some(&loc), x, y, w, h);
            }
            if let Some(loc) = self.gl.get_uniform_location(prog, "alpha") {
                self.gl.uniform_1_f32(Some(&loc), alpha);
            }
            self.gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        };
        if let Some(help) = &self.help_tex {
            let (cw, ch) = (canvas.width as f32, canvas.height as f32);
            let margin = (16.0 * self.osd_scale).min(cw.min(ch) * 0.05);
            let (tw, th) = (help.width as f32, help.height as f32);
            let scale = self.osd_scale.min((cw - 2.0 * margin) / tw)
                .min((ch - 2.0 * margin) / th);
            let (w, h) = ((tw * scale).floor(), (th * scale).floor());
            draw(help, [((cw - w) * 0.5).floor(), ((ch - h) * 0.5).floor(), w, h], 1.0);
        } else {
            let hud = self.hud_tex.as_ref().filter(|_| show_hud);
            let toast = self.toast_tex.as_ref().filter(|_| toast_alpha > 0.01);
            let size = |t: &OsdTexture| Size2D::new(t.width, t.height);
            let (card, notice) = overlay::layout(
                canvas, self.osd_scale, hud_corner, hud.map(size), toast.map(size),
            );
            for (texture, rect, alpha) in [(hud, card, 1.0), (toast, notice, toast_alpha)] {
                if let (Some(texture), Some(rect)) = (texture, rect) {
                    draw(texture, rect, alpha);
                }
            }
        }

        self.gl.use_program(None);
        self.gl.bind_vertex_array(None);
        self.gl.disable(glow::BLEND);
    }

    pub unsafe fn grab_framebuffer(&self, canvas: Size2D) -> Vec<u8> {
        let w = canvas.width as usize;
        let h = canvas.height as usize;
        let mut raw = vec![0u8; w * h * 4];
        self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
        self.gl.read_pixels(
            0,
            0,
            canvas.width as i32,
            canvas.height as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut raw)),
        );
        // Flip vertically (OpenGL bottom-left -> top-left)
        let row_bytes = w * 4;
        let mut flipped = vec![0u8; raw.len()];
        for y in 0..h {
            let src_start = (h - 1 - y) * row_bytes;
            let dst_start = y * row_bytes;
            flipped[dst_start..dst_start + row_bytes]
                .copy_from_slice(&raw[src_start..src_start + row_bytes]);
        }
        flipped
    }

    pub unsafe fn cleanup(&mut self) {
        for p in &mut self.programs {
            if let Some(prog) = p.take() {
                self.gl.delete_program(prog);
            }
        }
        for (_, prog) in self.pass_programs.drain() {
            self.gl.delete_program(prog);
        }
        if let Some(p) = self.osd_program.take() {
            self.gl.delete_program(p);
        }
        self.clear_buffers();
        self.gl.delete_framebuffer(self.mrt_fbo);
        self.clear_imports();
        self.close_help();
        if let Some(t) = self.toast_tex.take() {
            self.gl.delete_texture(t.tex);
        }
        if let Some(t) = self.hud_tex.take() {
            self.gl.delete_texture(t.tex);
        }
        self.gl.delete_vertex_array(self.vao);
        self.gl.delete_sampler(self.cnn_sampler);
        self.gl.delete_texture(self.raw_tex);
        for pbo in &mut self.pbos {
            if let Some(b) = pbo.take() {
                self.gl.delete_buffer(b);
            }
        }
    }
}
