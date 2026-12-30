//! XDamage includes repeated presents and reused DMA-BUFs, so neither events
//! nor file descriptors alone say whether the image changed.
use super::{Renderer, SharedFrame, Size2D, VERTEX};
use glow::HasContext;

const COMPARE: &str = r#"#version 330 core
uniform sampler2D currentFrame;
uniform sampler2D previousFrame;
uniform ivec2 grid;
out vec4 color;
void main() {
    ivec2 p = ivec2(gl_FragCoord.xy);
    if (grid.x == 0) {
        color = texelFetch(currentFrame, p, 0);
        return;
    }
    ivec2 size = textureSize(currentFrame, 0);
    for (int y = p.y; y < size.y; y += grid.y) {
        for (int x = p.x; x < size.x; x += grid.x) {
            ivec2 pos = ivec2(x,y);
            if (any(notEqual(texelFetch(currentFrame, pos, 0).rgb,
                             texelFetch(previousFrame, pos, 0).rgb))) {
                color = vec4(1.);
                return;
            }
        }
    }
    discard;
}
"#;

/// Magpie FrameSourceBase's dynamic schedule. Always accept unchecked frames.
/// The final skipped frame becomes the next comparison reference.
struct Detection {
    checks: u8,
    skip: u8,
    next_skip: u8,
}

impl Default for Detection {
    fn default() -> Self {
        Self { checks: 16, skip: 0, next_skip: 1 }
    }
}

impl Detection {
    fn advance(&mut self, duplicate: bool) {
        if duplicate {
            *self = Self::default();
        } else if self.skip > 0 {
            self.skip -= 1;
            if self.skip == 0 {
                self.checks = (78 - 4 * self.next_skip) / 7;
            }
        } else {
            self.checks -= 1;
            if self.checks == 0 {
                self.skip = self.next_skip;
                self.next_skip = (self.next_skip + 1).min(16);
            }
        }
    }
}

pub(super) struct Detector {
    reference: glow::Texture,
    fbo: glow::Framebuffer,
    query: glow::Query,
    program: glow::Program,
    size: Size2D,
    schedule: Detection,
}

impl Renderer {
    unsafe fn detector(&self) -> Option<Detector> {
        let gl = &self.gl;
        let program = self.compile_program(VERTEX, COMPARE).ok()?;
        let Ok(reference) = gl.create_texture() else {
            gl.delete_program(program);
            return None;
        };
        let Ok(fbo) = gl.create_framebuffer() else {
            gl.delete_texture(reference);
            gl.delete_program(program);
            return None;
        };
        let Ok(query) = gl.create_query() else {
            gl.delete_framebuffer(fbo);
            gl.delete_texture(reference);
            gl.delete_program(program);
            return None;
        };
        Some(Detector {
            program, reference, fbo, query, size: Size2D::new(0, 0), schedule: Detection::default(),
        })
    }

    pub(super) unsafe fn clear_detector(&mut self) {
        if let Some(d) = self.detector.take() {
            self.gl.delete_texture(d.reference);
            self.gl.delete_framebuffer(d.fbo);
            self.gl.delete_query(d.query);
            self.gl.delete_program(d.program);
        }
    }

    pub(crate) unsafe fn duplicate_dma(&mut self, gpu: &SharedFrame, canvas: Size2D) -> bool {
        if self.detection_failed || canvas.is_empty() || !self.fits(gpu.size) {
            return false;
        }
        let pending = self.dirty;
        let Some(input) = self.dma_texture(gpu) else {
            return false; // paint handles import failure and CPU fallback
        };
        if self.detector.is_none() {
            self.detector = self.detector();
        }
        let Some(d) = self.detector.as_mut() else {
            self.detection_failed = true;
            return false;
        };
        let gl = &self.gl;
        let _ = gl.get_error();
        let width = gpu.size.width as i32;
        let height = gpu.size.height as i32;
        let first = d.size != gpu.size;
        if first {
            d.size = gpu.size;
            d.schedule = Detection::default();
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(d.reference));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, width, height, 0,
                glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(d.fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D, Some(d.reference), 0);
            let complete = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            if !complete {
                self.clear_detector();
                self.detection_failed = true;
                return false;
            }
        }
        if d.schedule.skip > 1 {
            d.schedule.advance(false);
            return false;
        }
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(input));
        gl.bind_vertex_array(Some(self.vao));
        gl.use_program(Some(d.program));
        gl.uniform_1_i32(gl.get_uniform_location(d.program, "currentFrame").as_ref(), 0);
        gl.uniform_1_i32(gl.get_uniform_location(d.program, "previousFrame").as_ref(), 1);
        let grid = gl.get_uniform_location(d.program, "grid");
        gl.active_texture(glow::TEXTURE1);
        let mut duplicate = false;
        if !first && d.schedule.skip == 0 {
            // Cover all input pixels even when the window is smaller than the source.
            let w = width.min(canvas.width as i32);
            let h = height.min(canvas.height as i32);
            gl.bind_texture(glow::TEXTURE_2D, Some(d.reference));
            gl.uniform_2_i32(grid.as_ref(), w, h);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, w, h);
            gl.color_mask(false, false, false, false);
            gl.begin_query(glow::ANY_SAMPLES_PASSED, d.query);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.end_query(glow::ANY_SAMPLES_PASSED);
            gl.color_mask(true, true, true, true);
            duplicate = gl.get_query_parameter_u32(d.query, glow::QUERY_RESULT) == 0;
        }
        if !first {
            d.schedule.advance(duplicate);
        }
        if !duplicate && d.schedule.skip == 0 {
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(d.fbo));
            gl.viewport(0, 0, width, height);
            gl.uniform_2_i32(grid.as_ref(), 0, 0);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        gl.active_texture(glow::TEXTURE0);
        gl.use_program(None);
        gl.bind_vertex_array(None);
        if gl.get_error() != glow::NO_ERROR {
            self.clear_detector();
            self.detection_failed = true;
            return false;
        }
        if duplicate {
            // A swapchain rotation can change the input texture without changing content.
            self.dirty = pending;
            if self.bypass_chain || self.strength == 0 || !self.chain.iter().any(|s| s.enabled) {
                self.result_tex = Some(input);
            }
        }
        duplicate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_checks_recover_after_duplicates_and_bound_skips() {
        let mut d = Detection::default();
        for _ in 0..16 { d.advance(false); }
        assert_eq!((d.skip, d.next_skip), (1, 2));
        d.advance(false);
        assert_eq!((d.skip, d.checks), (0, 10));
        for _ in 0..1000 {
            d.advance(false);
            assert!(d.skip <= 16 && (d.checks > 0 || d.skip > 0));
        }
        assert_eq!(d.next_skip, 16);
        d.advance(true);
        assert_eq!((d.skip, d.checks, d.next_skip), (0, 16, 1));
    }
}
