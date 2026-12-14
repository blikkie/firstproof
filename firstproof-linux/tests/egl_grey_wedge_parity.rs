use std::ffi::{c_void, CString};

use firstproof_engine::{
    develop_pixel_pipeline, f16_to_f32, f32_to_f16, EditSettings, ShaderUniformsRaw,
    UniformPackContext,
};
use firstproof_linux::renderer::{GlDarkroomRenderer, RenderGeometry};
use glow::HasContext;
use khronos_egl as egl;

const EGL_PLATFORM_SURFACELESS_MESA: egl::Enum = 0x31DD;

struct HeadlessEglHarness {
    egl_inst: egl::DynamicInstance<egl::EGL1_5>,
    display: egl::Display,
    context: egl::Context,
    fbo: glow::Framebuffer,
    color_rbo: glow::Renderbuffer,
    gl: glow::Context,
}

impl HeadlessEglHarness {
    fn create_gl_context(&self) -> glow::Context {
        unsafe {
            glow::Context::from_loader_function(|name| {
                let Ok(_cstr) = CString::new(name) else {
                    return std::ptr::null();
                };
                match self.egl_inst.get_proc_address(name) {
                    Some(p) => p as *const c_void,
                    None => std::ptr::null(),
                }
            })
        }
    }

    fn new(width: i32, height: i32) -> Result<Self, String> {
        // Prefer Mesa llvmpipe software rasterizer when no hardware DRI node is accessible in headless CI.
        if std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_none() {
            std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
        }

        let egl_inst = unsafe {
            egl::DynamicInstance::<egl::EGL1_5>::load_required_from_filename("libEGL.so.1")
                .map_err(|e| format!("Failed to load libEGL.so.1: {e}"))?
        };

        let display = unsafe {
            egl_inst
                .get_platform_display(
                    EGL_PLATFORM_SURFACELESS_MESA,
                    egl::DEFAULT_DISPLAY,
                    &[egl::ATTRIB_NONE],
                )
                .or_else(|_| egl_inst.get_display(egl::DEFAULT_DISPLAY).ok_or(egl::Error::BadDisplay))
                .map_err(|e| format!("Failed to obtain EGL display: {e}"))?
        };

        egl_inst
            .initialize(display)
            .map_err(|e| format!("eglInitialize failed: {e}"))?;

        egl_inst
            .bind_api(egl::OPENGL_ES_API)
            .map_err(|e| format!("eglBindAPI(GLES) failed: {e}"))?;

        let cfg_attribs = [
            egl::SURFACE_TYPE,
            egl::PBUFFER_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_ES3_BIT,
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::NONE,
        ];
        let config = egl_inst
            .choose_first_config(display, &cfg_attribs)
            .map_err(|e| format!("eglChooseConfig failed: {e}"))?
            .ok_or_else(|| "No matching ES3 EGL config found".to_string())?;

        let ctx_attribs = [egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE];
        let context = egl_inst
            .create_context(display, config, None, &ctx_attribs)
            .map_err(|e| format!("eglCreateContext(GLES 3.0) failed: {e}"))?;

        egl_inst
            .make_current(display, None, None, Some(context))
            .map_err(|e| format!("eglMakeCurrent(surfaceless) failed: {e}"))?;

        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                let Ok(cstr) = CString::new(name) else {
                    return std::ptr::null();
                };
                match egl_inst.get_proc_address(name) {
                    Some(p) => p as *const c_void,
                    None => {
                        let _ = cstr;
                        std::ptr::null()
                    }
                }
            })
        };

        let (fbo, color_rbo) = unsafe {
            let fbo = gl.create_framebuffer()?;
            let rbo = gl.create_renderbuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(rbo));
            gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, width, height);
            gl.framebuffer_renderbuffer(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::RENDERBUFFER,
                Some(rbo),
            );
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                return Err(format!("Incomplete offscreen FBO status: 0x{status:X}"));
            }
            (fbo, rbo)
        };

        Ok(Self {
            egl_inst,
            display,
            context,
            fbo,
            color_rbo,
            gl,
        })
    }
}

impl Drop for HeadlessEglHarness {
    fn drop(&mut self) {
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl.delete_renderbuffer(self.color_rbo);
            self.gl.delete_framebuffer(self.fbo);
        }
        let _ = self
            .egl_inst
            .make_current(self.display, None, None, None);
        let _ = self.egl_inst.destroy_context(self.display, self.context);
        let _ = self.egl_inst.terminate(self.display);
    }
}

fn build_21_step_grey_wedge() -> Vec<f32> {
    let mut vals = Vec::with_capacity(21);
    vals.push(0.0);
    // Log-spaced scene-linear exposures from shadow floor (0.002) through 0.18 middle grey to 4.0 highlight headroom.
    let min_exp = 0.002_f32.ln();
    let max_exp = 4.0_f32.ln();
    for i in 1..21 {
        let t = (i - 1) as f32 / 19.0;
        vals.push((min_exp + t * (max_exp - min_exp)).exp());
    }
    vals
}

#[test]
fn egl_21_step_grey_wedge_neutral_parity_and_boundary_anchoring() {
    const W: i32 = 21;
    const H: i32 = 1;
    let harness = HeadlessEglHarness::new(W, H).expect("Mesa llvmpipe surfaceless EGL init");
    let mut renderer = unsafe { GlDarkroomRenderer::new(harness.create_gl_context()) }
        .expect("GlDarkroomRenderer init");

    let steps = build_21_step_grey_wedge();
    let mut raw_f16 = Vec::with_capacity(21 * 4);
    for &v in &steps {
        let h = f32_to_f16(v);
        raw_f16.extend_from_slice(&[h, h, h, f32_to_f16(1.0)]);
    }

    let edits = EditSettings::default();
    renderer.upload_raw_f16(W as u32, H as u32, &raw_f16);
    renderer.upload_tone_curves(&edits);

    let mut ctx = UniformPackContext::with_edits(&edits, W as f32 / H as f32);
    ctx.is_linear_raw = true;
    let uniforms = ShaderUniformsRaw::pack(&ctx);

    unsafe {
        harness.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(harness.fbo));
    }
    renderer.render(W, H, &uniforms, &RenderGeometry::default());
    let gpu_rgba = renderer.read_rgba8(W, H);

    // 1. Strict Boundary Anchoring: scene 0.0 must output exact [0, 0, 0] with zero digital floor lift.
    assert_eq!(
        &gpu_rgba[0..3],
        &[0, 0, 0],
        "Step 0 (0.0 linear) must remain strictly anchored at black [0, 0, 0]"
    );

    // 2. Monotonicity, Achromatic Neutrality & CPU/GPU Colorimetric Parity across all 21 steps.
    let mut prev_luma = 0u8;
    let mut max_diff = 0i32;
    for (idx, &v) in steps.iter().enumerate() {
        let quantized = f16_to_f32(f32_to_f16(v));
        let cpu = develop_pixel_pipeline(quantized, quantized, quantized, true, &edits, None, None);
        let base = idx * 4;
        let gpu = [gpu_rgba[base], gpu_rgba[base + 1], gpu_rgba[base + 2]];

        assert!(
            gpu[1] >= prev_luma,
            "Non-monotonic wedge at step {idx}: {} < {prev_luma}",
            gpu[1]
        );
        prev_luma = gpu[1];

        let rg_diff = (gpu[0] as i32 - gpu[1] as i32).abs();
        let gb_diff = (gpu[1] as i32 - gpu[2] as i32).abs();
        assert!(
            rg_diff <= 1 && gb_diff <= 1,
            "Neutrality drift at step {idx}: gpu={gpu:?}"
        );

        for c in 0..3 {
            let diff = (gpu[c] as i32 - cpu[c] as i32).abs();
            max_diff = max_diff.max(diff);
            assert!(
                diff <= 2,
                "Wedge parity drift at step {idx} ch {c}: gpu={} vs cpu={} (val={quantized})",
                gpu[c],
                cpu[c]
            );
        }
    }
    assert!(prev_luma > 200, "Top step should approach bright highlight tone, got {prev_luma}");
    assert!(max_diff <= 2);

    renderer.destroy();
}

#[test]
fn egl_develop_adjustments_and_original_toggle_parity() {
    const W: i32 = 4;
    const H: i32 = 1;
    let harness = HeadlessEglHarness::new(W, H).expect("Mesa llvmpipe EGL init");
    let mut renderer = unsafe { GlDarkroomRenderer::new(harness.create_gl_context()) }
        .expect("GlDarkroomRenderer init");

    // 4 chromatic Linear Rec.2020 test patches: skin-warm, foliage-green, sky-blue, 18% grey
    let patches: [[f32; 3]; 4] = [
        [0.45, 0.24, 0.16],
        [0.14, 0.34, 0.11],
        [0.12, 0.25, 0.55],
        [0.18, 0.18, 0.18],
    ];
    let mut raw_f16 = Vec::with_capacity(4 * 4);
    for p in patches {
        raw_f16.extend_from_slice(&[
            f32_to_f16(p[0]),
            f32_to_f16(p[1]),
            f32_to_f16(p[2]),
            f32_to_f16(1.0),
        ]);
    }
    renderer.upload_raw_f16(W as u32, H as u32, &raw_f16);

    let mut edits = EditSettings::default();
    edits.exposure = 0.85;
    edits.contrast = 0.22;
    edits.vibrance = 0.28;
    edits.temperature = 6200.0;
    renderer.upload_tone_curves(&edits);

    let mut ctx = UniformPackContext::with_edits(&edits, W as f32 / H as f32);
    ctx.is_linear_raw = true;
    let uniforms = ShaderUniformsRaw::pack(&ctx);

    unsafe {
        harness.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(harness.fbo));
    }
    renderer.render(W, H, &uniforms, &RenderGeometry::default());
    let gpu_edited = renderer.read_rgba8(W, H);

    for (idx, p) in patches.iter().enumerate() {
        let q = [
            f16_to_f32(f32_to_f16(p[0])),
            f16_to_f32(f32_to_f16(p[1])),
            f16_to_f32(f32_to_f16(p[2])),
        ];
        let cpu = develop_pixel_pipeline(q[0], q[1], q[2], true, &edits, None, None);
        let base = idx * 4;
        for c in 0..3 {
            let diff = (gpu_edited[base + c] as i32 - cpu[c] as i32).abs();
            assert!(
                diff <= 3,
                "Edited patch {idx} ch {c}: gpu={} vs cpu={}",
                gpu_edited[base + c],
                cpu[c]
            );
        }
    }

    // Compare-original (`\`) bypasses edits back to neutral default on GPU
    ctx.is_original = true;
    let orig_uniforms = ShaderUniformsRaw::pack(&ctx);
    renderer.render(W, H, &orig_uniforms, &RenderGeometry::default());
    let gpu_orig = renderer.read_rgba8(W, H);
    let neutral_edits = EditSettings::default();
    for (idx, p) in patches.iter().enumerate() {
        let q = [
            f16_to_f32(f32_to_f16(p[0])),
            f16_to_f32(f32_to_f16(p[1])),
            f16_to_f32(f32_to_f16(p[2])),
        ];
        let cpu = develop_pixel_pipeline(q[0], q[1], q[2], true, &neutral_edits, None, None);
        let base = idx * 4;
        for c in 0..3 {
            let diff = (gpu_orig[base + c] as i32 - cpu[c] as i32).abs();
            assert!(
                diff <= 2,
                "Original toggle patch {idx} ch {c}: gpu={} vs cpu={}",
                gpu_orig[base + c],
                cpu[c]
            );
        }
    }

    renderer.destroy();
}

#[test]
fn egl_intermediate_bypass_is_idempotent() {
    const W: i32 = 4;
    const H: i32 = 1;
    let harness = HeadlessEglHarness::new(W, H).expect("Mesa llvmpipe EGL init");
    let mut renderer = unsafe { GlDarkroomRenderer::new(harness.create_gl_context()) }
        .expect("GlDarkroomRenderer init");

    let rgba8: [u8; 16] = [
        0, 0, 0, 255, //
        64, 96, 128, 255, //
        180, 140, 100, 255, //
        255, 255, 255, 255, //
    ];
    renderer.upload_rgba8(W as u32, H as u32, &rgba8);

    let mut edits = EditSettings::default();
    edits.exposure = 3.0;
    edits.contrast = 0.8;
    edits.saturation = -0.8;
    let mut ctx = UniformPackContext::with_edits(&edits, W as f32 / H as f32);
    ctx.is_intermediate = true;
    let uniforms = ShaderUniformsRaw::pack(&ctx);

    unsafe {
        harness.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(harness.fbo));
    }
    renderer.render(
        W,
        H,
        &uniforms,
        &RenderGeometry {
            fit_scale: [0.5, 0.5],
            zoom_scale: 3.0,
            pan_offset: [0.25, -0.25],
            flip: [1.0, 1.0],
            rotation_deg: 90,
        },
    );
    let out = renderer.read_rgba8(W, H);
    for (i, (&got, &expected)) in out.iter().zip(rgba8.iter()).enumerate() {
        let diff = (got as i32 - expected as i32).abs();
        assert!(
            diff <= 1,
            "Intermediate bypass must be idempotent at byte {i}: got {got}, expected {expected}"
        );
    }

    renderer.destroy();
}
