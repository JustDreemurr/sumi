use glutin::config::{Api, ConfigSurfaceTypes, ConfigTemplateBuilder};
use glutin::context::{ContextApi, ContextAttributesBuilder, Version};
use glutin::display::{Display, DisplayApiPreference};
use glutin::prelude::*;
use glutin::surface::{PbufferSurface, SurfaceAttributesBuilder};
use raw_window_handle::{RawDisplayHandle, XlibDisplayHandle};
use std::ffi::CString;
use sumi_lib::capture::CpuFrame;
use sumi_lib::chain::{
    Size2D, Step, KIND_ARTCNN, KIND_ARTCNN_DN, KIND_ARTCNN_DS, KIND_CAS_SCALING,
};
use sumi_lib::render::{HudCorner, Renderer};

#[test]
#[ignore = "requires EGL with OpenGL 3.3 (run under xvfb-run)"]
fn artcnn_keeps_flat_tones_uniform() {
    let side = 64;
    let target = Size2D::new(side, side);
    let handle = RawDisplayHandle::Xlib(XlibDisplayHandle::new(None, 0));
    let template = ConfigTemplateBuilder::new()
        .with_api(Api::OPENGL)
        .with_surface_type(ConfigSurfaceTypes::PBUFFER)
        .build();
    let attrs = ContextAttributesBuilder::new()
        .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
        .build(None);
    let surface_attrs = SurfaceAttributesBuilder::<PbufferSurface>::new()
        .build(side.try_into().unwrap(), side.try_into().unwrap());
    unsafe {
        let display = Display::new(handle, DisplayApiPreference::Egl).unwrap();
        let config = display.find_configs(template).unwrap().next().unwrap();
        let context = display.create_context(&config, &attrs).unwrap();
        let surface = display
            .create_pbuffer_surface(&config, &surface_attrs)
            .unwrap();
        let _current = context.make_current(&surface).unwrap();
        let gl = glow::Context::from_loader_function(|s| {
            display.get_proc_address(&CString::new(s).unwrap())
        });
        let mut renderer = Renderer::new(gl).unwrap();
        for kind in [KIND_ARTCNN_DN, KIND_ARTCNN_DS, KIND_ARTCNN] {
            for use_cas in [false, true] {
                renderer.chain = vec![Step::new(kind)];
                if use_cas {
                    let mut cas = Step::new(KIND_CAS_SCALING);
                    cas.params.insert("sharpness".into(), 0.2);
                    renderer.chain.push(cas);
                }
                renderer.reset_chain();
                for gray in [0u8, 32, 128, 224, 255] {
                    let frame = CpuFrame {
                        width: 32,
                        height: 32,
                        bgra: [gray, gray, gray, 255].repeat(32 * 32),
                    };
                    renderer.mark_dirty();
                    renderer.paint(target, &frame, &mut None, 0.0, false, HudCorner::TopLeft);
                    assert_eq!(renderer.error, None);
                    let image = renderer.grab_framebuffer(target);
                    // All four pixel-shuffle phases should reproduce the flat tone.
                    // Allow a small rounding error from the half-float feature maps.
                    let rgb = image.chunks_exact(4).flat_map(|p| &p[..3]).copied();
                    let min = rgb.clone().min().unwrap();
                    let max = rgb.max().unwrap();
                    assert!(
                        max - min <= 3 && min.abs_diff(gray) <= 5 && max.abs_diff(gray) <= 5,
                        "kind={kind} cas={use_cas} gray={gray} output={min}..{max}"
                    );
                }
            }
        }
        renderer.cleanup();
    }
}
