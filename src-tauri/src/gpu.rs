use crate::chain::Size2D;
use crate::x11_ffi::*;
use glow::HasContext;
use std::ffi::{c_void, CStr};
use std::os::unix::io::RawFd;
use std::sync::Arc;

/// A named XComposite pixmap can live across many presentations. Keep its
/// DMA-BUF open so that an OpenGL context can import the storage zero-copy.
pub struct GpuFrame {
    pub fd: RawFd,
    pub size: Size2D,
    pub pitch: u32,
    pub offset: u32,
    pub modifier: u64,
    pub depth: u8,
}

impl Drop for GpuFrame {
    fn drop(&mut self) {
        if self.fd >= 0 {
            unsafe {
                libc::close(self.fd);
            }
        }
    }
}

pub type SharedFrame = Arc<GpuFrame>;

impl GpuFrame {
    /// Import this DMA-BUF as an OpenGL texture using EGL_EXT_image_dma_buf_import
    /// and GL_EXT_EGL_image_storage.
    pub unsafe fn import_texture(&self, gl: &glow::Context) -> Option<glow::Texture> {
        let display = eglGetCurrentDisplay();
        if display == EGL_NO_DISPLAY {
            return None;
        }
        if !gl
            .supported_extensions()
            .contains("GL_EXT_EGL_image_storage")
        {
            return None;
        }
        let ext_ptr = eglQueryString(display, EGL_EXTENSIONS);
        if ext_ptr.is_null() {
            return None;
        }
        let extensions = CStr::from_ptr(ext_ptr).to_string_lossy();
        if !extensions.contains("EGL_EXT_image_dma_buf_import") {
            return None;
        }

        type BindImageFn = unsafe extern "C" fn(u32, *const c_void, *const i32);
        type CreateImageFn = unsafe extern "C" fn(
            EGLDisplay,
            EGLContext,
            EGLenum,
            EGLClientBuffer,
            *const EGLint,
        ) -> EGLImageKHR;
        type DestroyImageFn = unsafe extern "C" fn(EGLDisplay, EGLImageKHR) -> EGLBoolean;

        let bind_ptr = eglGetProcAddress(c"glEGLImageTargetTexStorageEXT".as_ptr());
        let create_ptr = eglGetProcAddress(c"eglCreateImageKHR".as_ptr());
        let destroy_ptr = eglGetProcAddress(c"eglDestroyImageKHR".as_ptr());
        if bind_ptr.is_null() || create_ptr.is_null() || destroy_ptr.is_null() {
            return None;
        }

        let bind: BindImageFn = std::mem::transmute(bind_ptr);
        let create: CreateImageFn = std::mem::transmute(create_ptr);
        let destroy: DestroyImageFn = std::mem::transmute(destroy_ptr);

        // DRM_FORMAT_ARGB8888 / DRM_FORMAT_XRGB8888
        let fourcc: EGLint = if self.depth == 32 {
            0x34325241
        } else {
            0x34325258
        };

        let mut attrs: [EGLint; 17] = [
            EGL_WIDTH,
            self.size.width as EGLint,
            EGL_HEIGHT,
            self.size.height as EGLint,
            EGL_LINUX_DRM_FOURCC_EXT,
            fourcc,
            EGL_DMA_BUF_PLANE0_FD_EXT,
            self.fd as EGLint,
            EGL_DMA_BUF_PLANE0_OFFSET_EXT,
            self.offset as EGLint,
            EGL_DMA_BUF_PLANE0_PITCH_EXT,
            self.pitch as EGLint,
            EGL_DMA_BUF_PLANE0_MODIFIER_LO_EXT,
            self.modifier as EGLint,
            EGL_DMA_BUF_PLANE0_MODIFIER_HI_EXT,
            (self.modifier >> 32) as EGLint,
            EGL_NONE,
        ];

        const DRM_FORMAT_MOD_INVALID: u64 = 0x00ff_ffff_ffff_ffff;
        if self.modifier == DRM_FORMAT_MOD_INVALID {
            attrs[12] = EGL_NONE;
        } else if !extensions.contains("EGL_EXT_image_dma_buf_import_modifiers") {
            if self.modifier != 0 {
                return None;
            }
            attrs[12] = EGL_NONE;
        }

        let img = create(
            display,
            EGL_NO_CONTEXT,
            EGL_LINUX_DMA_BUF_EXT,
            std::ptr::null_mut(),
            attrs.as_ptr(),
        );
        if img.is_null() {
            return None;
        }

        let _ = gl.get_error();
        let tex = match gl.create_texture() {
            Ok(t) => t,
            Err(_) => {
                destroy(display, img);
                return None;
            }
        };
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        bind(glow::TEXTURE_2D, img, std::ptr::null());
        let status = gl.get_error();
        destroy(display, img);
        if status != glow::NO_ERROR {
            gl.delete_texture(tex);
            return None;
        }
        Some(tex)
    }
}
