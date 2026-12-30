use crate::chain::Size2D;
use crate::x11_ffi::*;
use glow::HasContext;
use std::ffi::{c_void, CStr};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::sync::Arc;

/// Keep the exported DMA-BUF open for the lifetime of its EGL import.
pub struct GpuFrame {
    file: File,
    storage: Option<(u64, u64)>,
    pub size: Size2D,
    pub pitch: u32,
    pub offset: u32,
    pub modifier: u64,
    pub depth: u8,
}

pub type SharedFrame = Arc<GpuFrame>;

impl GpuFrame {
    pub(crate) fn new(
        file: File,
        size: Size2D,
        pitch: u32,
        offset: u32,
        modifier: u64,
        depth: u8,
    ) -> Self {
        // A DRI3 export gets a fresh fd even when the same swapchain buffer
        // comes around again. Keep the fd alive so its inode can't be recycled.
        let storage = file
            .metadata()
            .ok()
            .filter(|m| m.ino() != 0)
            .map(|m| (m.dev(), m.ino()));
        Self {
            file,
            storage,
            size,
            pitch,
            offset,
            modifier,
            depth,
        }
    }

    pub(crate) fn same_storage(&self, other: &Self) -> bool {
        self.storage.is_some()
            && self.storage == other.storage
            && self.size == other.size
            && self.pitch == other.pitch
            && self.offset == other.offset
            && self.modifier == other.modifier
            && self.depth == other.depth
    }

    /// Import this DMA-BUF as an OpenGL texture using EGL_EXT_image_dma_buf_import
    /// and GL_EXT_EGL_image_storage (with GL_OES_EGL_image fallback).
    pub unsafe fn import_texture(&self, gl: &glow::Context) -> Option<glow::Texture> {
        let display = eglGetCurrentDisplay();
        if display == EGL_NO_DISPLAY {
            eprintln!("Sumi: DMA-BUF skipped (no current EGLDisplay, likely GLX context)");
            return None;
        }
        let gl_exts = gl.supported_extensions();
        let has_storage = gl_exts.contains("GL_EXT_EGL_image_storage");
        let has_oes = gl_exts.contains("GL_OES_EGL_image");
        if !has_storage && !has_oes {
            eprintln!("Sumi: DMA-BUF skipped (missing GL_EXT_EGL_image_storage and GL_OES_EGL_image)");
            return None;
        }
        let ext_ptr = eglQueryString(display, EGL_EXTENSIONS);
        if ext_ptr.is_null() {
            return None;
        }
        let extensions = CStr::from_ptr(ext_ptr).to_string_lossy();
        if !extensions.contains("EGL_EXT_image_dma_buf_import") {
            eprintln!("Sumi: DMA-BUF skipped (missing EGL_EXT_image_dma_buf_import)");
            return None;
        }

        type BindStorageFn = unsafe extern "C" fn(u32, *const c_void, *const i32);
        type BindOesFn = unsafe extern "C" fn(u32, *const c_void);
        type CreateImageFn = unsafe extern "C" fn(
            EGLDisplay,
            EGLContext,
            EGLenum,
            EGLClientBuffer,
            *const EGLint,
        ) -> EGLImageKHR;
        type DestroyImageFn = unsafe extern "C" fn(EGLDisplay, EGLImageKHR) -> EGLBoolean;

        let create_ptr = eglGetProcAddress(c"eglCreateImageKHR".as_ptr());
        let destroy_ptr = eglGetProcAddress(c"eglDestroyImageKHR".as_ptr());
        if create_ptr.is_null() || destroy_ptr.is_null() {
            return None;
        }
        let storage_ptr = if has_storage {
            eglGetProcAddress(c"glEGLImageTargetTexStorageEXT".as_ptr())
        } else {
            std::ptr::null()
        };
        let oes_ptr = if has_oes {
            eglGetProcAddress(c"glEGLImageTargetTexture2DOES".as_ptr())
        } else {
            std::ptr::null()
        };
        if storage_ptr.is_null() && oes_ptr.is_null() {
            return None;
        }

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
            self.file.as_raw_fd() as EGLint,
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
                eprintln!(
                    "Sumi: DMA-BUF skipped (non-linear modifier 0x{:x} without modifier extension)",
                    self.modifier
                );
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
            eprintln!(
                "Sumi: eglCreateImageKHR failed ({}x{}, pitch={}, modifier=0x{:x})",
                self.size.width, self.size.height, self.pitch, self.modifier
            );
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

        let mut ok = false;
        if !storage_ptr.is_null() {
            let bind_storage: BindStorageFn = std::mem::transmute(storage_ptr);
            bind_storage(glow::TEXTURE_2D, img, std::ptr::null());
            ok = gl.get_error() == glow::NO_ERROR;
        }
        if !ok && !oes_ptr.is_null() {
            let bind_oes: BindOesFn = std::mem::transmute(oes_ptr);
            bind_oes(glow::TEXTURE_2D, img);
            ok = gl.get_error() == glow::NO_ERROR;
        }

        destroy(display, img);
        if !ok {
            gl.delete_texture(tex);
            eprintln!(
                "Sumi: GL EGLImage bind failed ({}x{}, modifier=0x{:x})",
                self.size.width, self.size.height, self.modifier
            );
            return None;
        }
        // Set sampler parameters AFTER binding EGLImage storage so driver cannot reset them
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
        Some(tex)
    }
}
