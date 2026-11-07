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
    pad1: f32,
    pad2: f32,
};

@group(0) @binding(0) var<uniform> vf_uniforms: ViewfinderUniforms;
@group(0) @binding(1) var u_viewfinder_texture: texture_2d<f32>;
@group(0) @binding(2) var u_viewfinder_sampler: sampler;

@fragment
fn viewfinderFragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var uv: vec2<f32> = in.texCoord;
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
    let linearSrgb = srgbGammaToLinear3(cameraSample.rgb) * exp2(vf_uniforms.exposureEv);
    let rec2020 = LINEAR_SRGB_TO_REC2020 * linearSrgb;
    let emulRec2020 = applyRecordingEmulsion(rec2020, vf_uniforms.emulsion, vf_uniforms.pushPullEv, vf_uniforms.enlargerFilter);
    var linearOut: vec3<f32>;
    if (vf_uniforms.agxMode == 1) {
        // AgX Standard maps Rec.2020 -> Linear sRGB
        linearOut = agxToneMap(emulRec2020, vf_uniforms.contrastGain);
    } else if (vf_uniforms.agxMode == 2) {
        // AgX Vivid maps Rec.2020 -> Linear sRGB (Sobotka ASC-CDL Punchy)
        linearOut = agxToneMapVivid(emulRec2020, vf_uniforms.contrastGain);
    } else {
        // Unmapped clean sensor: Clamp Rec.2020 and transform to Linear sRGB
        let clamped = clamp(emulRec2020, vec3<f32>(0.0), vec3<f32>(1.0));
        linearOut = REC2020_TO_LINEAR_SRGB * clamped;
    }
    let printOut = applyPrintMedia(linearOut, vf_uniforms.printMedia, vf_uniforms.enlargerFilter, vf_uniforms.paperGrade, vf_uniforms.processDepth);
    let displaySrgb = linearToSrgbGamma3(printOut);
    return vec4<f32>(clamp(displaySrgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
