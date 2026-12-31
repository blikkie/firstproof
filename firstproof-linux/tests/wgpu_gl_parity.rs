use std::ffi::c_void;

use firstproof_engine::{
    f32_to_f16, CurvePointRecord, EditSettings, ShaderUniformsRaw, UniformPackContext,
};
use firstproof_linux::renderer::{GlDarkroomRenderer, RenderGeometry, ViewportRenderer};
use firstproof_renderer::{WgpuDarkroomRenderer, WgpuRendererOptions};
use glow::HasContext;
use khronos_egl as egl;

const EGL_PLATFORM_SURFACELESS_MESA: egl::Enum = 0x31DD;

struct HeadlessEgl {
    egl_inst: egl::DynamicInstance<egl::EGL1_5>,
    display: egl::Display,
    context: egl::Context,
    fbo: glow::Framebuffer,
    rbo: glow::Renderbuffer,
    gl: glow::Context,
}

impl HeadlessEgl {
    fn new(width: i32, height: i32) -> Self {
        if std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_none() {
            std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
        }
        let egl_inst = unsafe {
            egl::DynamicInstance::<egl::EGL1_5>::load_required_from_filename("libEGL.so.1")
                .expect("load libEGL.so.1")
        };
        let display = unsafe {
            egl_inst
                .get_platform_display(
                    EGL_PLATFORM_SURFACELESS_MESA,
                    egl::DEFAULT_DISPLAY,
                    &[egl::ATTRIB_NONE],
                )
                .or_else(|_| egl_inst.get_display(egl::DEFAULT_DISPLAY).ok_or(egl::Error::BadDisplay))
                .expect("EGL display")
        };
        egl_inst.initialize(display).expect("eglInitialize");
        egl_inst.bind_api(egl::OPENGL_ES_API).expect("eglBindAPI");

        let cfg = egl_inst
            .choose_first_config(
                display,
                &[
                    egl::SURFACE_TYPE, egl::PBUFFER_BIT,
                    egl::RENDERABLE_TYPE, egl::OPENGL_ES3_BIT,
                    egl::RED_SIZE, 8,
                    egl::GREEN_SIZE, 8,
                    egl::BLUE_SIZE, 8,
                    egl::ALPHA_SIZE, 8,
                    egl::NONE,
                ],
            )
            .expect("choose config")
            .expect("matching ES3 config");
        let context = egl_inst
            .create_context(display, cfg, None, &[egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE])
            .expect("create ES3 context");
        egl_inst
            .make_current(display, None, None, Some(context))
            .expect("make_current");

        let gl = unsafe {
            glow::Context::from_loader_function(|name| match egl_inst.get_proc_address(name) {
                Some(p) => p as *const c_void,
                None => std::ptr::null(),
            })
        };
        let (fbo, rbo) = unsafe {
            let fbo = gl.create_framebuffer().expect("fbo");
            let rbo = gl.create_renderbuffer().expect("rbo");
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(rbo));
            gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, width, height);
            gl.framebuffer_renderbuffer(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::RENDERBUFFER,
                Some(rbo),
            );
            (fbo, rbo)
        };
        Self { egl_inst, display, context, fbo, rbo, gl }
    }

    fn renderer_gl(&self) -> glow::Context {
        unsafe {
            glow::Context::from_loader_function(|name| match self.egl_inst.get_proc_address(name) {
                Some(p) => p as *const c_void,
                None => std::ptr::null(),
            })
        }
    }
}

impl Drop for HeadlessEgl {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_renderbuffer(self.rbo);
            self.gl.delete_framebuffer(self.fbo);
        }
        let _ = self.egl_inst.make_current(self.display, None, None, None);
        let _ = self.egl_inst.destroy_context(self.display, self.context);
        let _ = self.egl_inst.terminate(self.display);
    }
}

fn max_channel_diff(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| x.abs_diff(y))
        .max()
        .unwrap_or(0)
}

#[test]
fn wgpu_and_gl_match_within_2_lsbs_across_wedge_curve_and_geometry() {
    let width = 21u32;
    let height = 8u32;
    let egl = HeadlessEgl::new(width as i32, height as i32);
    let mut gl_renderer =
        unsafe { GlDarkroomRenderer::new(egl.renderer_gl()) }.expect("GlDarkroomRenderer init");
    let mut wgpu_renderer = WgpuDarkroomRenderer::new(WgpuRendererOptions {
        prefer_fallback_adapter: true,
    })
    .expect("WgpuDarkroomRenderer init");

    // 1. 21-step Linear Rec.2020 grey wedge + exposure shift
    let mut raw_f16 = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let t = x as f32 / (width - 1) as f32;
            let linear = t.powf(2.2);
            let tint = if y < height / 2 { 1.0 } else { 0.8 };
            raw_f16.extend_from_slice(&[
                f32_to_f16(linear),
                f32_to_f16(linear * tint),
                f32_to_f16(linear * tint * tint),
                f32_to_f16(1.0),
            ]);
        }
    }

    ViewportRenderer::upload_raw_f16(&mut gl_renderer, width, height, &raw_f16).unwrap();
    ViewportRenderer::upload_raw_f16(&mut wgpu_renderer, width, height, &raw_f16).unwrap();

    let mut edits = EditSettings::default();
    edits.exposure = 0.65;
    edits.contrast = 0.2;
    edits.saturation = 0.15;
    edits.curves.master = vec![
        CurvePointRecord { x: 0.0, y: 0.0 },
        CurvePointRecord { x: 0.4, y: 0.52 },
        CurvePointRecord { x: 1.0, y: 1.0 },
    ];
    ViewportRenderer::upload_tone_curves(&mut gl_renderer, &edits).unwrap();
    ViewportRenderer::upload_tone_curves(&mut wgpu_renderer, &edits).unwrap();

    let mut ctx = UniformPackContext::with_edits(&edits, width as f32 / height as f32);
    ctx.is_linear_raw = true;
    ctx.edr_enabled = false;
    ctx.edr_headroom = 1.0;
    let u = ShaderUniformsRaw::pack(&ctx);

    let cases = [
        ("identity", RenderGeometry::default()),
        (
            "flip_x",
            RenderGeometry {
                flip: [1.0, 0.0],
                ..RenderGeometry::default()
            },
        ),
        (
            "rot_180",
            RenderGeometry {
                rotation_deg: 180,
                ..RenderGeometry::default()
            },
        ),
        (
            "rot_90_flip_y",
            RenderGeometry {
                flip: [0.0, 1.0],
                rotation_deg: 90,
                ..RenderGeometry::default()
            },
        ),
        (
            "rot_neg_90",
            RenderGeometry {
                rotation_deg: -90,
                ..RenderGeometry::default()
            },
        ),
    ];

    for (label, geom) in cases {
        gl_renderer.render(width as i32, height as i32, &u, &geom);
        let gl_px = gl_renderer.read_rgba8(width as i32, height as i32);
        let wgpu_px = wgpu_renderer
            .render_offscreen_rgba8(width, height, &u, &geom)
            .expect("wgpu render");
        let diff = max_channel_diff(&gl_px, &wgpu_px);
        assert!(
            diff <= 2,
            "case '{label}' exceeded 2/255 parity tolerance: max_diff={diff}"
        );
    }

    gl_renderer.destroy();
}

#[test]
fn wgpu_and_gl_match_on_neutral_sdr_jpeg_with_curve_and_soft_proof() {
    let width = 4u32;
    let height = 4u32;
    let egl = HeadlessEgl::new(width as i32, height as i32);
    let mut gl_renderer =
        unsafe { GlDarkroomRenderer::new(egl.renderer_gl()) }.expect("GlDarkroomRenderer init");
    let mut wgpu_renderer = WgpuDarkroomRenderer::new(WgpuRendererOptions {
        prefer_fallback_adapter: true,
    })
    .expect("WgpuDarkroomRenderer init");

    let sdr_px = [128u8, 128, 128, 255].repeat((width * height) as usize);
    ViewportRenderer::upload_rgba8(&mut gl_renderer, width, height, &sdr_px).unwrap();
    ViewportRenderer::upload_rgba8(&mut wgpu_renderer, width, height, &sdr_px).unwrap();

    let mut edits = EditSettings::default();
    edits.curves.master = vec![
        CurvePointRecord { x: 0.0, y: 0.0 },
        CurvePointRecord { x: 0.5, y: 0.8 },
        CurvePointRecord { x: 1.0, y: 1.0 },
    ];
    ViewportRenderer::upload_tone_curves(&mut gl_renderer, &edits).unwrap();
    ViewportRenderer::upload_tone_curves(&mut wgpu_renderer, &edits).unwrap();

    let mut ctx = UniformPackContext::with_edits(&edits, 1.0);
    ctx.is_linear_raw = false;
    ctx.edr_enabled = false;
    ctx.edr_headroom = 1.0;
    let u = ShaderUniformsRaw::pack(&ctx);
    let geom = RenderGeometry::default();

    gl_renderer.render(width as i32, height as i32, &u, &geom);
    let gl_px = gl_renderer.read_rgba8(width as i32, height as i32);
    let wgpu_px = wgpu_renderer
        .render_offscreen_rgba8(width, height, &u, &geom)
        .expect("wgpu render");
    assert!(
        gl_px[0] > 128 + 20 && wgpu_px[0] > 128 + 20,
        "neutral SDR JPEG with active master curve must lift mid-grey: gl={} wgpu={}",
        gl_px[0],
        wgpu_px[0]
    );
    let curve_diff = max_channel_diff(&gl_px, &wgpu_px);
    assert!(
        curve_diff <= 2,
        "neutral SDR curve parity exceeded 2/255: max_diff={curve_diff}"
    );

    // Also verify soft-proof LUT runs on otherwise neutral SDR JPEG and matches between GL & wgpu
    let size = 33u32;
    let mut rgba32f = Vec::with_capacity((size.pow(3) * 16) as usize);
    for b in 0..size {
        for g in 0..size {
            for r in 0..size {
                let rf = (r as f32 / (size - 1) as f32) * 0.5;
                let gf = g as f32 / (size - 1) as f32;
                let bf = b as f32 / (size - 1) as f32;
                for v in [rf, gf, bf, 1.0f32] {
                    rgba32f.extend_from_slice(&v.to_le_bytes());
                }
            }
        }
    }
    ViewportRenderer::upload_display_icc_lut(&mut gl_renderer, size, &rgba32f).unwrap();
    ViewportRenderer::upload_display_icc_lut(&mut wgpu_renderer, size, &rgba32f).unwrap();
    let red_px = [220u8, 40, 40, 255].repeat((width * height) as usize);
    ViewportRenderer::upload_rgba8(&mut gl_renderer, width, height, &red_px).unwrap();
    ViewportRenderer::upload_rgba8(&mut wgpu_renderer, width, height, &red_px).unwrap();

    let neutral_edits = EditSettings::default();
    let mut proof_ctx = UniformPackContext::with_edits(&neutral_edits, 1.0);
    proof_ctx.is_linear_raw = false;
    proof_ctx.edr_enabled = false;
    proof_ctx.edr_headroom = 1.0;
    let mut u_proof = ShaderUniformsRaw::pack(&proof_ctx);
    u_proof.soft_proof_enabled = 1;

    gl_renderer.render(width as i32, height as i32, &u_proof, &geom);
    let gl_proof = gl_renderer.read_rgba8(width as i32, height as i32);
    let wgpu_proof = wgpu_renderer
        .render_offscreen_rgba8(width, height, &u_proof, &geom)
        .expect("wgpu proof render");
    assert!(
        (gl_proof[0] as i32) + 35 < 220 && (wgpu_proof[0] as i32) + 35 < 220,
        "neutral SDR JPEG with soft-proof LUT must attenuate red: gl={} wgpu={}",
        gl_proof[0],
        wgpu_proof[0]
    );
    let proof_diff = max_channel_diff(&gl_proof, &wgpu_proof);
    assert!(
        proof_diff <= 2,
        "neutral SDR soft-proof parity exceeded 2/255: max_diff={proof_diff}"
    );

    gl_renderer.destroy();
}
