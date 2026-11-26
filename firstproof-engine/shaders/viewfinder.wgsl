// Canonical Viewfinder Fragment Pipeline (Linear Rec.2020 Working Domain for Camera Preview)

struct ViewfinderUniforms {
    exposureEv: f32,
    contrastGain: f32,
    agxMode: i32,
    emulsion: i32,
    pushPullEv: f32,
    printMedia: i32,
    enlargerFilter: i32,
    paperGrade: f32,
    processDepth: f32,
    pad0: f32,
    focusPeaking: f32,
    loupeZoom: f32,
};

@group(0) @binding(0) var<uniform> vf_uniforms: ViewfinderUniforms;
@group(0) @binding(1) var u_viewfinder_texture: texture_2d<f32>;
@group(0) @binding(2) var u_viewfinder_sampler: sampler;

@fragment
fn viewfinderFragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var uv: vec2<f32> = in.texCoord;
    if (vf_uniforms.loupeZoom > 1.001) {
        let zoom: f32 = vf_uniforms.loupeZoom;
        uv = vec2<f32>(0.5, 0.5) + (uv - vec2<f32>(0.5, 0.5)) / zoom;
    }
    let k: f32 = vf_uniforms.pad0;
    if (k > 0.001) {
        let p: vec2<f32> = uv - vec2<f32>(0.5, 0.5);
        let r2: f32 = dot(p, p);
        // Anamorphic edge de-squeeze: neutralizes wide-angle perspective elongation
        // at perimeter while maintaining full-frame corner anchoring.
        let norm: f32 = 1.0 + k * 0.5;
        let scale: f32 = (1.0 + k * r2) / norm;
        uv = vec2<f32>(0.5, 0.5) + p * scale;
    }
    let cameraSample = textureSample(u_viewfinder_texture, u_viewfinder_sampler, uv);
    var displaySrgb: vec3<f32>;

    if (vf_uniforms.agxMode == 0) {
        // Intermediate / already-rendered proof texture:
        // Texture already has emulsion and tone mapping baked in.
        // Modulate exposure and contrast around 0.18 middle gray without double-tone-mapping.
        let linearSrgb = srgbGammaToLinear3(cameraSample.rgb) * exp2(vf_uniforms.exposureEv);
        var contrasted = linearSrgb;
        if (abs(vf_uniforms.contrastGain - 1.0) > 0.001) {
            contrasted = clamp((linearSrgb - vec3<f32>(0.18)) * vf_uniforms.contrastGain + vec3<f32>(0.18), vec3<f32>(0.0), vec3<f32>(1.0));
        } else {
            contrasted = clamp(linearSrgb, vec3<f32>(0.0), vec3<f32>(1.0));
        }
        displaySrgb = linearToSrgbGamma3(contrasted);
    } else {
        // Raw scene-referred stream: Full Photochemical Emulsion + AgX Filmic Pipeline
        let linearSrgb = srgbGammaToLinear3(cameraSample.rgb) * exp2(vf_uniforms.exposureEv);
        let rec2020 = LINEAR_SRGB_TO_REC2020 * linearSrgb;
        let emulRec2020 = applyRecordingEmulsion(rec2020, vf_uniforms.emulsion, vf_uniforms.pushPullEv, vf_uniforms.enlargerFilter);
        var linearOut: vec3<f32>;
        if (vf_uniforms.agxMode == 1) {
            // AgX Standard maps Rec.2020 -> Linear sRGB
            linearOut = agxToneMap(emulRec2020, vf_uniforms.contrastGain);
        } else {
            // AgX Vivid maps Rec.2020 -> Linear sRGB (Sobotka ASC-CDL Punchy)
            linearOut = agxToneMapVivid(emulRec2020, vf_uniforms.contrastGain);
        }
        let printOut = applyPrintMedia(linearOut, vf_uniforms.printMedia, vf_uniforms.enlargerFilter, vf_uniforms.paperGrade, vf_uniforms.processDepth);
        displaySrgb = linearToSrgbGamma3(printOut);
    }


    // Focus Peaking: High-acutance Laplacian 2nd-derivative sharpness detection overlay.
    // Measures true optical curvature (acutance) rather than broad contrast gradients.
    // Automatically suppressed during 100% Loupe Zoom to preserve clean optical magnification.
    let isLoupeActive: bool = vf_uniforms.loupeZoom > 1.001;
    if (vf_uniforms.focusPeaking > 0.001 && !isLoupeActive) {
        let step: vec2<f32> = vec2<f32>(0.0009259, 0.0006944); // ~1/1080, ~1/1440
        let s_l = textureSample(u_viewfinder_texture, u_viewfinder_sampler, uv - vec2<f32>(step.x, 0.0)).rgb;
        let s_r = textureSample(u_viewfinder_texture, u_viewfinder_sampler, uv + vec2<f32>(step.x, 0.0)).rgb;
        let s_b = textureSample(u_viewfinder_texture, u_viewfinder_sampler, uv - vec2<f32>(0.0, step.y)).rgb;
        let s_t = textureSample(u_viewfinder_texture, u_viewfinder_sampler, uv + vec2<f32>(0.0, step.y)).rgb;

        let y_c = dot(cameraSample.rgb, vec3<f32>(0.299, 0.587, 0.114));
        let y_l = dot(s_l, vec3<f32>(0.299, 0.587, 0.114));
        let y_r = dot(s_r, vec3<f32>(0.299, 0.587, 0.114));
        let y_b = dot(s_b, vec3<f32>(0.299, 0.587, 0.114));
        let y_t = dot(s_t, vec3<f32>(0.299, 0.587, 0.114));

        // Discrete 2nd-derivative Laplacian operator: measures true optical curvature (acutance).
        // Defocused blur ramps have zero curvature (Laplacian ~ 0). Sharp transitions spike.
        let laplacian: f32 = abs(4.0 * y_c - (y_l + y_r + y_b + y_t));

        // Calibrated threshold isolating true in-focus optical sharpness without triggering on soft contrast edges
        let threshold: f32 = 0.18;
        if (laplacian > threshold) {
            let peakAlpha = clamp((laplacian - threshold) * 4.0, 0.0, 0.60) * vf_uniforms.focusPeaking;
            let amberPeak = vec3<f32>(1.0, 0.702, 0.0);
            displaySrgb = mix(displaySrgb, amberPeak, peakAlpha);
        }
    }

    return vec4<f32>(clamp(displaySrgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
