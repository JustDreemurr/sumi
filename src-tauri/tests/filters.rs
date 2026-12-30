use glutin::config::{Api, ConfigSurfaceTypes, ConfigTemplateBuilder};
use glutin::context::{ContextApi, ContextAttributesBuilder, Version};
use glutin::display::{Display, DisplayApiPreference};
use glutin::prelude::*;
use glutin::surface::{PbufferSurface, SurfaceAttributesBuilder};
use raw_window_handle::{RawDisplayHandle, XlibDisplayHandle};
use std::ffi::CString;
use sumi_lib::capture::CpuFrame;
use sumi_lib::chain::{
    Size2D, Step, EFFECT_IDS, KIND_ARTCNN, KIND_ARTCNN_DN, KIND_ARTCNN_DS, KIND_CAS_SCALING,
    KIND_CRT_GEOM, KIND_SSIM_DOWNSCALER,
};
use sumi_lib::render::{HudCorner, Renderer};

#[test]
#[ignore = "requires EGL with OpenGL 3.3 (run under xvfb-run)"]
fn all_filters_render_flat_tones_and_color_edges() {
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
        println!(
            "OpenGL renderer: {}",
            glow::HasContext::get_parameter_string(&gl, glow::RENDERER)
        );
        let mut renderer = Renderer::new(gl).unwrap();
        for (kind, name) in EFFECT_IDS.iter().enumerate() {
            let n = if kind == KIND_SSIM_DOWNSCALER {
                128
            } else {
                32
            };
            for use_cas in [false, true] {
                if use_cas && !matches!(kind, KIND_ARTCNN | KIND_ARTCNN_DS | KIND_ARTCNN_DN) {
                    continue;
                }
                renderer.chain = vec![Step::new(kind)];
                if use_cas {
                    let mut cas = Step::new(KIND_CAS_SCALING);
                    cas.params.insert("sharpness".into(), 0.2);
                    renderer.chain.push(cas);
                }
                renderer.reset_chain();
                for gray in [0u8, 32, 128, 224, 255] {
                    let frame = CpuFrame {
                        width: n,
                        height: n,
                        bgra: [gray, gray, gray, 255].repeat((n * n) as usize),
                    };
                    renderer.mark_dirty();
                    renderer.paint(target, &frame, &mut None, 0.0, false, HudCorner::TopLeft);
                    assert_eq!(renderer.error, None);
                    let image = renderer.grab_framebuffer(target);
                    // CRT deliberately applies scanlines, a mask and corner shading.
                    if kind == KIND_CRT_GEOM {
                        if gray == 255 {
                            assert!(image.chunks_exact(4).any(|p| p[0] > 100));
                        }
                        continue;
                    }
                    // Include all four pixel-shuffle phases of neural upscalers.
                    // Allow a small rounding error from the half-float feature maps.
                    let rgb = image.chunks_exact(4).flat_map(|p| &p[..3]).copied();
                    let min = rgb.clone().min().unwrap();
                    let max = rgb.max().unwrap();
                    assert!(
                        max - min <= 3 && min.abs_diff(gray) <= 5 && max.abs_diff(gray) <= 5,
                        "kind={kind} cas={use_cas} gray={gray} output={min}..{max}"
                    );
                }

                // Change the source without resetting the graph to catch stale frames,
                // channel swaps and inverted output. The two colors have equal EASU luma.
                let mut frame = CpuFrame {
                    width: n,
                    height: n,
                    bgra: Vec::new(),
                };
                for y in 0..n {
                    for x in 0..n {
                        frame.bgra.extend_from_slice(if x > y {
                            &[40, 80, 210, 255]
                        } else {
                            &[180, 100, 30, 255]
                        });
                    }
                }
                renderer.mark_dirty();
                renderer.paint(target, &frame, &mut None, 0., false, HudCorner::TopLeft);
                assert_eq!(renderer.error, None, "{name}");
                let image = renderer.grab_framebuffer(target);
                let pixel = |x: usize, y: usize| &image[(y * 64 + x) * 4..][..3];
                let red = pixel(48, 12);
                let blue = pixel(12, 48);
                assert!(
                    red[0] > red[2] && blue[0] < blue[2],
                    "{name}: {red:?} {blue:?}"
                );
            }
            if matches!(kind, KIND_ARTCNN | KIND_ARTCNN_DS | KIND_ARTCNN_DN) {
                // The two frames have the same BT.709 luma to within 0.001 / 255.
                // Recombining saturated chroma must not change the CNN prediction.
                renderer.chain = vec![Step::new(kind)];
                renderer.reset_chain();
                let mut render_edge = |gray: bool| {
                    let mut bgra = Vec::with_capacity(32 * 32 * 4);
                    for _ in 0..32 {
                        for x in 0..32 {
                            bgra.extend_from_slice(&match (gray, x < 16) {
                                (true, true) => [54, 54, 54, 255],
                                (true, false) => [173, 173, 173, 255],
                                (false, true) => [0, 0, 254, 255],
                                (false, false) => [4, 240, 5, 255],
                            });
                        }
                    }
                    let frame = CpuFrame {
                        width: 32,
                        height: 32,
                        bgra,
                    };
                    renderer.mark_dirty();
                    renderer.paint(target, &frame, &mut None, 0.0, false, HudCorner::TopLeft);
                    assert_eq!(renderer.error, None);
                    renderer.grab_framebuffer(target)
                };
                let gray = render_edge(true);
                let color = render_edge(false);
                for (g, c) in gray.chunks_exact(4).zip(color.chunks_exact(4)) {
                    let y = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
                    assert!(
                        (y - g[0] as f32).abs() <= 2.0,
                        "kind={kind} RGB={c:?} Y={y} gray={g:?}"
                    );
                }
            }
        }
        renderer.cleanup();
    }
}

#[test]
#[ignore = "requires glslangValidator"]
fn all_preview_passes_compile_as_glsl_es() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    for kind in 0..EFFECT_IDS.len() {
        for pass in sumi_lib::shaders::wire_graph_for_kind(kind) {
            let mut src = String::from("#version 300 es\nprecision highp float;\nprecision highp int;\nin vec2 uv;\nuniform vec2 u_srcSize;\nuniform vec2 u_dstSize;\n");
            for i in 0..pass.inputs.len() {
                src.push_str(&format!("uniform highp sampler2D u_t{i};\n"));
            }
            for i in 0..pass.outputs.len().max(1) {
                src.push_str(&format!("layout(location = {i}) out vec4 u_o{i};\n"));
            }
            src.push_str(&pass.glsl);
            let mut child = Command::new("glslangValidator")
                .args(["--stdin", "-S", "frag"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(src.as_bytes())
                .unwrap();
            let output = child.wait_with_output().unwrap();
            assert!(
                output.status.success(),
                "{}: {}",
                pass.id,
                String::from_utf8_lossy(&output.stdout)
            );
        }
    }
}
