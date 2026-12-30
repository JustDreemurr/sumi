use super::{Renderer, Size2D};
use glow::HasContext;

/// Owned by the GL thread until poll_screenshot returns Some.
pub(crate) struct Readback {
    buffer: glow::Buffer,
    fence: glow::Fence,
    size: Size2D,
    len: usize,
}

impl Renderer {
    /// Read the last filter's native output, independent of window decorations,
    /// split comparison, letterboxing and overlays. Filter row zero is the top
    /// of the source. Only the final on-screen display shader flips Y.
    pub(crate) unsafe fn begin_screenshot(&self) -> Result<Readback, String> {
        // A newer frame may already be pending when the key arrives. Keep
        // capturing the last completed output up to the next filter pass.
        let texture = self.result_tex.filter(|_| !self.final_size.is_empty())
            .ok_or("等待首帧完成后再截图")?;
        let size = self.final_size;
        let len = (size.width as usize).checked_mul(size.height as usize)
            .and_then(|n| n.checked_mul(3))
            .filter(|&n| n <= i32::MAX as usize)
            .ok_or("截图尺寸过大")?;
        let gl = &self.gl;
        let _ = gl.get_error();
        let buffer = gl.create_buffer()?;
        gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(buffer));
        gl.buffer_data_size(glow::PIXEL_PACK_BUFFER, len as i32, glow::STREAM_READ);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
        gl.get_tex_image(glow::TEXTURE_2D, 0, glow::RGB, glow::UNSIGNED_BYTE,
            glow::PixelPackData::BufferOffset(0));
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
        gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
        if gl.get_error() != glow::NO_ERROR {
            gl.delete_buffer(buffer);
            return Err("显卡无法读取滤镜输出".into());
        }
        match gl.fence_sync(glow::SYNC_GPU_COMMANDS_COMPLETE, 0) {
            Ok(fence) => {
                gl.flush();
                Ok(Readback { buffer, fence, size, len })
            }
            Err(err) => {
                gl.delete_buffer(buffer);
                Err(err)
            }
        }
    }

    pub(crate) unsafe fn poll_screenshot(
        &self, read: &Readback, closing: bool,
    ) -> Option<Result<(Size2D, Vec<u8>), String>> {
        let gl = &self.gl;
        if closing {
            gl.finish();
        }
        let state = gl.client_wait_sync(read.fence, 0, 0);
        if state == glow::TIMEOUT_EXPIRED && !closing {
            return None;
        }
        gl.delete_sync(read.fence);
        let result = if matches!(state, glow::ALREADY_SIGNALED | glow::CONDITION_SATISFIED) {
            let mut pixels = vec![0; read.len];
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(read.buffer));
            gl.get_buffer_sub_data(glow::PIXEL_PACK_BUFFER, 0, &mut pixels);
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
            if gl.get_error() == glow::NO_ERROR {
                Ok((read.size, pixels))
            } else {
                Err("读取截图数据失败".into())
            }
        } else {
            Err("等待截图数据失败".into())
        };
        gl.delete_buffer(read.buffer);
        Some(result)
    }
}
