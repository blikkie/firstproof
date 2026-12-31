use firstproof_engine::{
    f16_to_f32, f32_to_f16, CurvePointRecord, EditSettings, ShaderUniformsRaw, UniformPackContext,
};
use firstproof_renderer::{
    RenderGeometry, ViewportRenderer, WgpuDarkroomRenderer, WgpuRendererOptions,
};

fn create_test_renderer() -> WgpuDarkroomRenderer {
    WgpuDarkroomRenderer::new(WgpuRendererOptions {
        prefer_fallback_adapter: true,
    })
    .expect("Vulkan software fallback (llvmpipe/lavapipe) renderer must initialize")
}

fn raw_uniforms(is_linear_raw: bool) -> ShaderUniformsRaw {
    let edits = EditSettings::default();
    let mut ctx = UniformPackContext::with_edits(&edits, 1.0);
    ctx.is_linear_raw = is_linear_raw;
    ctx.edr_enabled = false;
    ctx.edr_headroom = 1.0;
    ShaderUniformsRaw::pack(&ctx)
}

#[test]
fn grey_wedge_is_boundary_anchored_and_strictly_monotonic() {
    let mut renderer = create_test_renderer();
    let width = 21u32;
    let height = 4u32;
    let mut raw_f16 = Vec::with_capacity((width * height * 4) as usize);
    for _y in 0..height {
        for x in 0..width {
            let t = x as f32 / (width - 1) as f32;
            let linear = t.powf(2.2);
            let h = f32_to_f16(linear);
            raw_f16.extend_from_slice(&[h, h, h, f32_to_f16(1.0)]);
        }
    }
    renderer.upload_raw_f16(width, height, &raw_f16).unwrap();

    let u = raw_uniforms(true);
    let out = renderer
        .render_offscreen_rgba8(width, height, &u, &RenderGeometry::default())
        .unwrap();

    let row = &out[..width as usize * 4];
    let lumas: Vec<u8> = (0..width as usize).map(|x| row[x * 4]).collect();

    assert_eq!(lumas[0], 0, "black anchor must remain 0, got {lumas:?}");
    assert!(
        lumas[lumas.len() - 1] >= 200,
        "linear 1.0 under open-domain AgX should map brightly (>=200), got {lumas:?}"
    );
    for pair in lumas.windows(2) {
        assert!(
            pair[1] >= pair[0],
            "grey wedge must be monotonically non-decreasing: {lumas:?}"
        );
    }
    assert!(lumas[10] > 40 && lumas[10] < 210, "midtone unexpected: {lumas:?}");
}

#[test]
fn exposure_shifts_mid_grey_and_original_bypasses_sdr_edits() {
    let mut renderer = create_test_renderer();
    let mid_linear = f32_to_f16(0.18);
    let raw_px = [mid_linear, mid_linear, mid_linear, f32_to_f16(1.0)];
    renderer.upload_raw_f16(1, 1, &raw_px).unwrap();

    let mut u_base = raw_uniforms(true);
    let base = renderer
        .render_offscreen_rgba8(1, 1, &u_base, &RenderGeometry::default())
        .unwrap();

    u_base.exposure = 1.5;
    let bright = renderer
        .render_offscreen_rgba8(1, 1, &u_base, &RenderGeometry::default())
        .unwrap();

    u_base.exposure = -1.5;
    let dark = renderer
        .render_offscreen_rgba8(1, 1, &u_base, &RenderGeometry::default())
        .unwrap();

    assert!(bright[0] > base[0] + 15, "bright={} base={}", bright[0], base[0]);
    assert!(dark[0] + 15 < base[0], "dark={} base={}", dark[0], base[0]);

    // SDR is_original bypasses exposure edit identically
    let orig_px = [42u8, 128, 200, 255];
    renderer.upload_rgba8(1, 1, &orig_px).unwrap();
    let mut u_orig = raw_uniforms(false);
    u_orig.exposure = 3.0;
    u_orig.is_original = 1.0;
    let out = renderer
        .render_offscreen_rgba8(1, 1, &u_orig, &RenderGeometry::default())
        .unwrap();
    assert_eq!(out, orig_px);
}

#[test]
fn creative_lut3d_and_tone_curves_affect_output() {
    let mut renderer = create_test_renderer();
    let px = [200u8, 30, 40, 255];
    renderer.upload_rgba8(1, 1, &px).unwrap();

    // Swap R <-> B in a 2x2x2 LUT (red-fastest order)
    let mut swap_rb = Vec::with_capacity(8);
    for b in 0..2 {
        for g in 0..2 {
            for r in 0..2 {
                swap_rb.push([b as f32, g as f32, r as f32]);
            }
        }
    }
    renderer.upload_lut3d(2, &swap_rb).unwrap();

    let mut u = raw_uniforms(false);
    u.lut_enabled = 1;
    u.lut_intensity = 1.0;
    u.lut_size = 2.0;
    let swapped = renderer
        .render_offscreen_rgba8(1, 1, &u, &RenderGeometry::default())
        .unwrap();
    assert!(
        swapped[2] > swapped[0] + 80,
        "expected R<->B LUT swap, got {swapped:?}"
    );

    // Master curve boost lifts mid-grey output (evaluated on Linear Rec.2020 input)
    renderer.clear_lut3d().unwrap();
    let mid_lin = f32_to_f16(0.18);
    renderer
        .upload_raw_f16(1, 1, &[mid_lin, mid_lin, mid_lin, f32_to_f16(1.0)])
        .unwrap();
    let mut u_curve = raw_uniforms(true);
    let baseline = renderer
        .render_offscreen_rgba8(1, 1, &u_curve, &RenderGeometry::default())
        .unwrap();

    let mut edits = EditSettings::default();
    edits.curves.master = vec![
        CurvePointRecord { x: 0.0, y: 0.0 },
        CurvePointRecord { x: 0.5, y: 0.8 },
        CurvePointRecord { x: 1.0, y: 1.0 },
    ];
    renderer.upload_tone_curves(&edits).unwrap();
    u_curve.has_curves = 1;
    u_curve.has_master_curve = 1;
    let lifted = renderer
        .render_offscreen_rgba8(1, 1, &u_curve, &RenderGeometry::default())
        .unwrap();
    assert!(
        lifted[0] > baseline[0] + 25,
        "master curve should lift mid-grey: lifted={} baseline={}",
        lifted[0],
        baseline[0]
    );
}

#[test]
fn display_icc_lut_upload_and_clear_toggle_state() {
    let mut renderer = create_test_renderer();
    assert!(!renderer.has_display_icc_lut());

    // Upload 33^3 proof LUT (matching `proofSize = 33.0` in darkroom.wgsl) attenuating red by 50%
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
    renderer.upload_display_icc_lut(size, &rgba32f).unwrap();
    assert!(renderer.has_display_icc_lut());

    renderer
        .upload_raw_f16(
            1,
            1,
            &[
                f32_to_f16(0.8),
                f32_to_f16(0.05),
                f32_to_f16(0.05),
                f32_to_f16(1.0),
            ],
        )
        .unwrap();
    let mut u = raw_uniforms(true);
    u.soft_proof_enabled = 1;
    let proofed = renderer
        .render_offscreen_rgba8(1, 1, &u, &RenderGeometry::default())
        .unwrap();

    renderer.clear_display_icc_lut().unwrap();
    assert!(!renderer.has_display_icc_lut());
    u.soft_proof_enabled = 0;
    let unproofed = renderer
        .render_offscreen_rgba8(1, 1, &u, &RenderGeometry::default())
        .unwrap();

    assert!(
        (proofed[0] as i32) + 40 < unproofed[0] as i32,
        "expected proof LUT to attenuate red: proofed={proofed:?} unproofed={unproofed:?}"
    );
}

#[test]
fn geometry_transforms_and_intermediate_bypass() {
    let mut renderer = create_test_renderer();
    // 2x2 distinct quadrants: TL=Red, TR=Green, BL=Blue, BR=White
    let img: [u8; 16] = [
        255, 0, 0, 255, 0, 255, 0, 255, // top row
        0, 0, 255, 255, 255, 255, 255, 255, // bottom row
    ];
    renderer.upload_rgba8(2, 2, &img).unwrap();

    let u = raw_uniforms(false);
    let normal = renderer
        .render_offscreen_rgba8(2, 2, &u, &RenderGeometry::default())
        .unwrap();
    assert_eq!(&normal[0..4], &[255, 0, 0, 255], "TL must be red");
    assert_eq!(&normal[4..8], &[0, 255, 0, 255], "TR must be green");
    assert_eq!(&normal[8..12], &[0, 0, 255, 255], "BL must be blue");
    assert_eq!(&normal[12..16], &[255, 255, 255, 255], "BR must be white");

    let flipped = renderer
        .render_offscreen_rgba8(
            2,
            2,
            &u,
            &RenderGeometry {
                flip: [1.0, 0.0],
                ..RenderGeometry::default()
            },
        )
        .unwrap();
    assert_eq!(&flipped[0..4], &[0, 255, 0, 255], "flip X swaps TL to green");

    let mut u_inter = raw_uniforms(false);
    u_inter.is_intermediate = 1;
    let bypassed = renderer
        .render_offscreen_rgba8(
            2,
            2,
            &u_inter,
            &RenderGeometry {
                zoom_scale: 3.0,
                pan_offset: [0.6, -0.6],
                flip: [1.0, 1.0],
                rotation_deg: 90,
                fit_scale: [0.3, 0.3],
            },
        )
        .unwrap();
    assert_eq!(bypassed, normal, "is_intermediate must ignore non-identity geometry");
}

#[test]
fn hdr_rgba16f_offscreen_preserves_values_above_sdr_white() {
    let mut renderer = create_test_renderer();
    let bright = f32_to_f16(3.0);
    renderer
        .upload_raw_f16(1, 1, &[bright, bright, bright, f32_to_f16(1.0)])
        .unwrap();

    let mut u = raw_uniforms(true);
    u.edr_enabled = 1;
    u.edr_headroom = 2.0;

    let halfs = renderer
        .render_offscreen_rgba16f(1, 1, &u, &RenderGeometry::default())
        .unwrap();
    let r = f16_to_f32(halfs[0]);
    let g = f16_to_f32(halfs[1]);
    let b = f16_to_f32(halfs[2]);
    assert!(r > 1.0 && g > 1.0 && b > 1.0, "expected HDR > 1.0, got ({r}, {g}, {b})");
}

#[test]
fn neutral_sdr_jpeg_respects_curves_soft_proof_and_clipping_overlay() {
    let mut renderer = create_test_renderer();

    // 1. Untouched neutral SDR pixel still hits the fast-path verbatim
    let grey_px = [128u8, 128, 128, 255];
    renderer.upload_rgba8(1, 1, &grey_px).unwrap();
    let u_neutral = raw_uniforms(false);
    let untouched = renderer
        .render_offscreen_rgba8(1, 1, &u_neutral, &RenderGeometry::default())
        .unwrap();
    assert_eq!(untouched, grey_px, "neutral SDR JPEG must bypass unchanged");

    // 2. Active master tone curve on an otherwise neutral SDR JPEG lifts mid-grey
    let mut edits = EditSettings::default();
    edits.curves.master = vec![
        CurvePointRecord { x: 0.0, y: 0.0 },
        CurvePointRecord { x: 0.5, y: 0.8 },
        CurvePointRecord { x: 1.0, y: 1.0 },
    ];
    renderer.upload_tone_curves(&edits).unwrap();
    let mut u_curve = raw_uniforms(false);
    u_curve.has_curves = 1;
    u_curve.has_master_curve = 1;
    let curved = renderer
        .render_offscreen_rgba8(1, 1, &u_curve, &RenderGeometry::default())
        .unwrap();
    assert!(
        curved[0] > 128 + 20,
        "neutral SDR JPEG with active master curve should lift mid-grey: got {curved:?}"
    );

    // 3. Active 33^3 display/proof LUT attenuating red by 50% affects an otherwise neutral SDR JPEG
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
    renderer.upload_display_icc_lut(size, &rgba32f).unwrap();
    renderer.upload_rgba8(1, 1, &[220, 40, 40, 255]).unwrap();
    let mut u_proof = raw_uniforms(false);
    u_proof.soft_proof_enabled = 1;
    let proofed = renderer
        .render_offscreen_rgba8(1, 1, &u_proof, &RenderGeometry::default())
        .unwrap();
    assert!(
        (proofed[0] as i32) + 35 < 220,
        "neutral SDR JPEG with soft-proof LUT should attenuate red: got {proofed:?}"
    );
    renderer.clear_display_icc_lut().unwrap();

    // 4. Clipping overlay renders red highlight zebra stripes on a neutral clipped-white SDR JPEG
    let white_16x16 = vec![255u8; 16 * 16 * 4];
    renderer.upload_rgba8(16, 16, &white_16x16).unwrap();
    let mut u_clip = raw_uniforms(false);
    u_clip.clipping_overlay_active = 1;
    let clipped = renderer
        .render_offscreen_rgba8(16, 16, &u_clip, &RenderGeometry::default())
        .unwrap();
    let has_red_zebra = clipped
        .as_chunks::<4>()
        .0
        .iter()
        .any(|&[r, g, b, _]| r > 200 && g < 60 && b < 60);
    assert!(
        has_red_zebra,
        "neutral clipped-white SDR JPEG with clippingOverlayActive must show red highlight zebras"
    );
}
