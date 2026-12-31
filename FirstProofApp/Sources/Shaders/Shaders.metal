// AUTO-GENERATED from canonical WGSL by firstproof-engine (Story 4.8)
// DO NOT EDIT DIRECTLY. Edit firstproof-engine/shaders/*.wgsl instead.

// language: metal1.0
#include <metal_stdlib>
#include <simd/simd.h>

using metal::uint;

struct ShaderUniforms {
    float exposure;
    float temperature;
    float tint;
    float contrast;
    float highlights;
    float shadows;
    float whites;
    float blacks;
    float vibrance;
    float saturation;
    float deepBlue;
    float foliage;
    float straightenAngle;
    float aspectRatio;
    int lensCorrectionEnabled;
    int distortionModel;
    float k1_;
    float k2_;
    float k3_;
    float k4_;
    float isOriginal;
    int isLinearRaw;
    int lutEnabled;
    float lutIntensity;
    float lutSize;
    float sharpeningAmount;
    float sharpeningRadius;
    float sharpeningMasking;
    float noiseReduction;
    float baselineSharpness;
    float cropLeft;
    float cropTop;
    float cropRight;
    float cropBottom;
    float perspectiveVertical;
    float perspectiveHorizontal;
    int cropConstrain;
    int cropModeActive;
    int hasCurves;
    int hasMasterCurve;
    int hasRgbCurves;
    float edrHeadroom;
    int edrEnabled;
    int hasGainMap;
    float gainMapMin;
    float gainMapMax;
    float gainMapGamma;
    float gainMapCapacityMax;
    int emulsionArchetype;
    int emulsionFormat;
    float emulsionExposure;
    int emulsionGrainMode;
    float grainScale;
    float grainSize;
    float grainAmount;
    int isIntermediate;
    float splitToningShadowHue;
    float splitToningShadowSat;
    float splitToningHighlightHue;
    float splitToningHighlightSat;
    float splitToningBalance;
    int printMediaMode;
    int enlargerFilterMode;
    float printPaperGrade;
    float printBaseWarmth;
    float printProcessDepth;
    int halationMode;
    int rotation;
    float asShotTemperature;
    float asShotTint;
    int hasTca;
    float tcaVr;
    float tcaVb;
    float tcaBr;
    float tcaBb;
    float tcaCr;
    float tcaCb;
    float defringeAmount;
    int tcaCorrectionEnabled;
    int clippingOverlayActive;
    int vignettingCorrectionEnabled;
    int hasVignetting;
    float vignettingK1_;
    float vignettingK2_;
    float vignettingK3_;
    float vignettingK4_;
    int softProofEnabled;
    int gamutWarningEnabled;
    int proofIntent;
    float pad0_;
    float pad1_;
    float pad2_;
};
struct VertexOutput {
    metal::float4 position;
    metal::float2 texCoord;
    char _pad2[8];
};
struct VertexInput {
    metal::float2 position;
    metal::float2 texCoord;
};
struct type_4 {
    VertexInput inner[4];
};
struct VertexQuad {
    type_4 vertices;
};
struct type_7 {
    metal::float2 inner[7];
};
struct type_8 {
    float inner[7];
};
struct type_9 {
    metal::float3 inner[24];
};
struct type_10 {
    metal::float2 inner[16];
};
struct type_11 {
    float inner[16];
};
struct GeometryCoordinates {
    metal::float2 uv;
    metal::float2 uvRed;
    metal::float2 uvBlue;
};
struct type_13 {
    metal::float2 inner[12];
};
struct type_19 {
    metal::float4 inner[16];
};
constant metal::float3x3 LINEAR_SRGB_TO_REC2020_ = metal::float3x3(metal::float3(0.6274041, 0.0690972, 0.0163914), metal::float3(0.3292821, 0.9195411, 0.0880133), metal::float3(0.0433138, 0.0113617, 0.8955953));
constant metal::float3x3 REC2020_TO_LINEAR_SRGB = metal::float3x3(metal::float3(1.660491, -0.1245505, -0.0181508), metal::float3(-0.5876411, 1.1328999, -0.1005789), metal::float3(-0.0728499, -0.0083494, 1.1187297));
constant metal::float3x3 LINEAR_SRGB_TO_DISPLAY_P3_ = metal::float3x3(metal::float3(0.8224621, 0.0331941, 0.0170827), metal::float3(0.177538, 0.9668058, 0.0723974), metal::float3(0.0, 0.0, 0.9105199));
constant metal::float3x3 AGX_INSET_MATRIX = metal::float3x3(metal::float3(0.8566272, 0.13731897, 0.11189821), metal::float3(0.09512124, 0.761242, 0.07679942), metal::float3(0.04825161, 0.10143904, 0.81130236));
constant metal::float3x3 AGX_OUTSET_MATRIX = metal::float3x3(metal::float3(1.1271005, -0.1413298, -0.1413298), metal::float3(-0.1106066, 1.1578237, -0.1106066), metal::float3(-0.0164939, -0.0164939, 1.2519364));
constant float AGX_MIN_EV = -10.0;
constant float AGX_MAX_EV = 6.5;
constant float AGX_EV_RANGE = 16.5;
constant float AGX_GAMMA = 2.2;
constant float AGX_MID_GRAY_NORM = 0.6060606;
constant float AGX_CUSP_BRILLIANCE_STRENGTH = 0.8;
constant float AGX_CUSP_SHOULDER_MIDPOINT = 1.0;
constant float AGX_VIVID_CONTRAST_POWER = 1.2;
constant float AGX_VIVID_SATURATION = 1.15;
constant type_7 DCP_KNOTS_STANDARD = type_7 {{metal::float2(0.0, 0.0), metal::float2(0.02, 0.008), metal::float2(0.05, 0.028), metal::float2(0.18, 0.19), metal::float2(0.5, 0.54), metal::float2(0.8, 0.84), metal::float2(1.0, 1.0)}};
constant type_8 DCP_TANGENTS_STANDARD = type_8 {{0.4, 0.5333, 0.9564, 1.17, 1.0469, 0.9, 0.8}};
constant type_7 DCP_KNOTS_PORTRAIT = type_7 {{metal::float2(0.0, 0.0), metal::float2(0.02, 0.01), metal::float2(0.05, 0.035), metal::float2(0.18, 0.185), metal::float2(0.5, 0.51), metal::float2(0.8, 0.82), metal::float2(1.0, 1.0)}};
constant type_8 DCP_TANGENTS_PORTRAIT = type_8 {{0.5, 0.6667, 0.9936, 1.0847, 1.0245, 0.9667, 0.9}};
constant type_7 DCP_KNOTS_LANDSCAPE = type_7 {{metal::float2(0.0, 0.0), metal::float2(0.02, 0.006), metal::float2(0.05, 0.022), metal::float2(0.18, 0.2), metal::float2(0.5, 0.56), metal::float2(0.8, 0.86), metal::float2(1.0, 1.0)}};
constant type_8 DCP_TANGENTS_LANDSCAPE = type_8 {{0.3, 0.4167, 0.9513, 1.2471, 1.0625, 0.85, 0.7}};
constant type_7 DCP_KNOTS_VIVID = type_7 {{metal::float2(0.0, 0.0), metal::float2(0.02, 0.004), metal::float2(0.05, 0.018), metal::float2(0.18, 0.21), metal::float2(0.5, 0.58), metal::float2(0.8, 0.88), metal::float2(1.0, 1.0)}};
constant type_8 DCP_TANGENTS_VIVID = type_8 {{0.2, 0.3333, 0.9718, 1.3166, 1.0781, 0.8, 0.6}};
constant type_9 DCP_HSM_STANDARD = type_9 {{metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.03, 1.02), metal::float3(0.0, 1.05, 1.03), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(1.5, 1.06, 0.99), metal::float3(2.0, 1.1, 0.98), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0)}};
constant type_9 DCP_HSM_PORTRAIT = type_9 {{metal::float3(1.5, 0.96, 1.02), metal::float3(2.0, 0.94, 1.03), metal::float3(0.0, 0.96, 1.03), metal::float3(0.0, 0.94, 1.04), metal::float3(-1.5, 0.96, 1.02), metal::float3(-2.0, 0.94, 1.03), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0)}};
constant type_9 DCP_HSM_LANDSCAPE = type_9 {{metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(2.5, 1.15, 0.97), metal::float3(3.5, 1.22, 0.95), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.05, 1.0), metal::float3(0.0, 1.05, 1.0), metal::float3(0.0, 1.05, 1.0), metal::float3(0.0, 1.05, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0), metal::float3(0.0, 1.0, 1.0)}};
constant type_9 DCP_HSM_VIVID = type_9 {{metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(2.0, 1.25, 0.96), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02), metal::float3(0.0, 1.15, 1.02)}};
constant type_10 FERMAT_DISK = type_10 {{metal::float2(0.1768, 0.0), metal::float2(-0.2258, 0.2068), metal::float2(0.0346, -0.3938), metal::float2(0.2846, 0.3712), metal::float2(-0.5222, -0.0924), metal::float2(0.4947, -0.3147), metal::float2(-0.1655, 0.6155), metal::float2(-0.3156, -0.6076), metal::float2(0.6846, 0.25), metal::float2(-0.7123, 0.294), metal::float2(0.3434, -0.7337), metal::float2(0.2537, 0.8089), metal::float2(-0.7647, -0.4432), metal::float2(0.8971, -0.1972), metal::float2(-0.5475, 0.7788), metal::float2(-0.1265, -0.9761)}};
constant type_11 FERMAT_WEIGHTS = type_11 {{0.6428, 0.4651, 0.3722, 0.3106, 0.2656, 0.2309, 0.2032, 0.1806, 0.1617, 0.1457, 0.132, 0.1201, 0.1097, 0.1006, 0.0926, 0.0854}};

GeometryCoordinates transformGeometryChannels(
    metal::float2 uv,
    ShaderUniforms uniforms
) {
    GeometryCoordinates coords = {};
    bool local_73 = {};
    metal::float2 uvc = {};
    float autoCropScale = 1.0;
    bool local_74 = {};
    int i_2 = 0;
    metal::float2 g = {};
    float r_corr = {};
    metal::float2 centered = {};
    metal::float2 geom = {};
    float r_corr_1 = {};
    metal::float2 geom_r = {};
    metal::float2 geom_b = {};
    bool local_75 = {};
    if (!((uniforms.isOriginal >= 0.5))) {
        local_73 = uniforms.isIntermediate == 1;
    } else {
        local_73 = true;
    }
    bool _e13 = local_73;
    if (_e13) {
        coords.uv = uv;
        coords.uvRed = uv;
        coords.uvBlue = uv;
        GeometryCoordinates _e17 = coords;
        return _e17;
    }
    float cropL = metal::clamp(uniforms.cropLeft, 0.0, 0.99);
    float cropT = metal::clamp(uniforms.cropTop, 0.0, 0.99);
    float cropR = metal::clamp(uniforms.cropRight, cropL + 0.01, 1.0);
    float cropB = metal::clamp(uniforms.cropBottom, cropT + 0.01, 1.0);
    uvc = uv;
    if (uniforms.cropModeActive == 0) {
        uvc.x = cropL + (uv.x * (cropR - cropL));
        uvc.y = cropT + (uv.y * (cropB - cropT));
    }
    float A = metal::max(uniforms.aspectRatio, 0.01);
    float angle = uniforms.straightenAngle;
    float cosA = metal::cos(angle);
    float sinA = metal::sin(angle);
    float cV = uniforms.perspectiveVertical * 0.005;
    float cH = uniforms.perspectiveHorizontal * 0.005;
    if (!((uniforms.cropConstrain != 0))) {
        local_74 = uniforms.lensCorrectionEnabled != 0;
    } else {
        local_74 = true;
    }
    bool _e74 = local_74;
    if (_e74) {
        type_13 testPoints = type_13 {{metal::float2(A, 1.0), metal::float2(-(A), 1.0), metal::float2(A, -1.0), metal::float2(-(A), -1.0), metal::float2(A, 0.0), metal::float2(-(A), 0.0), metal::float2(0.0, 1.0), metal::float2(0.0, -1.0), metal::float2(A, 0.5), metal::float2(-(A), 0.5), metal::float2(A, -0.5), metal::float2(-(A), -0.5)}};
        uint2 loop_bound = uint2(4294967295u);
        bool loop_init = true;
        while(true) {
            if (metal::all(loop_bound == uint2(0u))) { break; }
            loop_bound -= uint2(loop_bound.y == 0u, 1u);
            if (!loop_init) {
                int _e192 = i_2;
                i_2 = as_type<int>(as_type<uint>(_e192) + as_type<uint>(1));
            }
            loop_init = false;
            int _e109 = i_2;
            if (_e109 < 12) {
            } else {
                break;
            }
            {
                int _e112 = i_2;
                metal::float2 p_3 = testPoints.inner[_e112];
                metal::float2 r = metal::float2((testPoints.inner[_e112].x * cosA) - (testPoints.inner[_e112].y * sinA), (testPoints.inner[_e112].x * sinA) + (testPoints.inner[_e112].y * cosA));
                float denom = metal::max((1.0 + (cV * r.y)) + (cH * r.x), 0.1);
                g = r / metal::float2(denom);
                if (uniforms.lensCorrectionEnabled != 0) {
                    metal::float2 _e140 = g;
                    metal::float2 _e141 = g;
                    float r2_ = metal::dot(_e140, _e141);
                    float rad = metal::sqrt(r2_);
                    if (rad > 0.0001) {
                        r_corr = rad;
                        if (uniforms.distortionModel == 0) {
                            r_corr = rad * ((1.0 + (uniforms.k1_ * r2_)) + (uniforms.k2_ * (r2_ * r2_)));
                        } else {
                            if (uniforms.distortionModel == 1) {
                                float a = uniforms.k1_;
                                float b = uniforms.k2_;
                                float c_10 = uniforms.k3_;
                                float d = 1.0 - ((a + b) + c_10);
                                r_corr = (((a * (r2_ * r2_)) + (b * (r2_ * rad))) + (c_10 * r2_)) + (d * rad);
                            }
                        }
                        metal::float2 _e178 = g;
                        float _e179 = r_corr;
                        g = _e178 * (_e179 / rad);
                    }
                }
                float _e183 = g.x;
                float _e187 = g.y;
                float req = metal::max(metal::abs(_e183) / A, metal::abs(_e187));
                float _e190 = autoCropScale;
                if (req > _e190) {
                    autoCropScale = req;
                }
            }
        }
    }
    metal::float2 _e195 = uvc;
    centered = (_e195 - metal::float2(0.5, 0.5)) * 2.0;
    float _e205 = centered.x;
    centered.x = _e205 * A;
    metal::float2 _e207 = centered;
    float _e208 = autoCropScale;
    centered = _e207 / metal::float2(_e208);
    float _e212 = centered.x;
    float _e215 = centered.y;
    float _e219 = centered.x;
    float _e222 = centered.y;
    metal::float2 rot = metal::float2((_e212 * cosA) - (_e215 * sinA), (_e219 * sinA) + (_e222 * cosA));
    float denom_1 = metal::max((1.0 + (cV * rot.y)) + (cH * rot.x), 0.1);
    geom = rot / metal::float2(denom_1);
    if (uniforms.lensCorrectionEnabled != 0) {
        metal::float2 _e241 = geom;
        metal::float2 _e242 = geom;
        float r2_1 = metal::dot(_e241, _e242);
        float r_1 = metal::sqrt(r2_1);
        if (r_1 > 0.0001) {
            r_corr_1 = r_1;
            if (uniforms.distortionModel == 0) {
                r_corr_1 = r_1 * ((1.0 + (uniforms.k1_ * r2_1)) + (uniforms.k2_ * (r2_1 * r2_1)));
            } else {
                if (uniforms.distortionModel == 1) {
                    float a_1 = uniforms.k1_;
                    float b_1 = uniforms.k2_;
                    float c_11 = uniforms.k3_;
                    float d_1 = 1.0 - ((a_1 + b_1) + c_11);
                    r_corr_1 = (((a_1 * (r2_1 * r2_1)) + (b_1 * (r2_1 * r_1))) + (c_11 * r2_1)) + (d_1 * r_1);
                }
            }
            metal::float2 _e279 = geom;
            float _e280 = r_corr_1;
            geom = _e279 * (_e280 / r_1);
        }
    }
    metal::float2 _e283 = geom;
    geom_r = _e283;
    metal::float2 _e285 = geom;
    geom_b = _e285;
    if (uniforms.tcaCorrectionEnabled != 0) {
        local_75 = uniforms.hasTca != 0;
    } else {
        local_75 = false;
    }
    bool _e296 = local_75;
    if (_e296) {
        metal::float2 _e297 = geom;
        metal::float2 _e298 = geom;
        float r2_2 = metal::dot(_e297, _e298);
        float r4_ = r2_2 * r2_2;
        float scale_r = (uniforms.tcaVr + (uniforms.tcaBr * r2_2)) + (uniforms.tcaCr * r4_);
        float scale_b = (uniforms.tcaVb + (uniforms.tcaBb * r2_2)) + (uniforms.tcaCb * r4_);
        metal::float2 _e315 = geom;
        geom_r = _e315 * scale_r;
        metal::float2 _e317 = geom;
        geom_b = _e317 * scale_b;
    }
    float denomA = 2.0 * A;
    float _e323 = geom.x;
    float _e328 = geom.y;
    coords.uv = metal::float2((_e323 / denomA) + 0.5, (_e328 * 0.5) + 0.5);
    float _e336 = geom_r.x;
    float _e341 = geom_r.y;
    coords.uvRed = metal::float2((_e336 / denomA) + 0.5, (_e341 * 0.5) + 0.5);
    float _e349 = geom_b.x;
    float _e354 = geom_b.y;
    coords.uvBlue = metal::float2((_e349 / denomA) + 0.5, (_e354 * 0.5) + 0.5);
    GeometryCoordinates _e360 = coords;
    return _e360;
}

metal::float2 transformGeometry(
    metal::float2 uv_1,
    ShaderUniforms uniforms_1
) {
    GeometryCoordinates _e2 = transformGeometryChannels(uv_1, uniforms_1);
    return _e2.uv;
}

metal::float3 applyDetailAndSharpening(
    metal::float3 color,
    float y_c,
    float y_l_1,
    float y_r_1,
    float y_t_1,
    float y_b_1,
    float y_tl_1,
    float y_tr_1,
    float y_bl_1,
    float y_br_1,
    float amount,
    float masking,
    float noiseReduction
) {
    bool local_76 = {};
    float w_edge = 1.0;
    if (amount <= 0.0) {
        local_76 = noiseReduction <= 0.0;
    } else {
        local_76 = false;
    }
    bool _e20 = local_76;
    if (_e20) {
        return color;
    }
    float y_neighbors_2 = (0.16666667 * (((y_l_1 + y_r_1) + y_t_1) + y_b_1)) + (0.083333336 * (((y_tl_1 + y_tr_1) + y_bl_1) + y_br_1));
    float delta_y = y_c - y_neighbors_2;
    float gx = (((y_tr_1 + (2.0 * y_r_1)) + y_br_1) - ((y_tl_1 + (2.0 * y_l_1)) + y_bl_1)) * 0.125;
    float gy = (((y_bl_1 + (2.0 * y_b_1)) + y_br_1) - ((y_tl_1 + (2.0 * y_t_1)) + y_tr_1)) * 0.125;
    float grad_mag = metal::sqrt((gx * gx) + (gy * gy));
    if (masking > 0.0) {
        float m = metal::clamp(masking / 100.0, 0.0, 1.0);
        float threshold = metal::pow(m, 1.5) * 0.08;
        w_edge = metal::smoothstep(0.0, metal::max(threshold, 0.0001), grad_mag);
    }
    float sharp_gain = (amount / 100.0) * 1.5;
    float _e80 = w_edge;
    float sharp_term = (sharp_gain * _e80) * delta_y;
    float _e85 = w_edge;
    float nr_term = ((noiseReduction / 100.0) * (1.0 - _e85)) * delta_y;
    float delta_adj = metal::max(sharp_term - nr_term, -0.75 * y_c);
    return metal::max(color + metal::float3(delta_adj), metal::float3(0.0));
}

metal::float3 applyDefringe(
    metal::float3 color_1,
    float y_c_1,
    float y_max_neighbor,
    float defringeAmount
) {
    bool local_77 = {};
    float hue = {};
    if (defringeAmount <= 0.0) {
        return color_1;
    }
    float excess_b = color_1.z - color_1.y;
    float excess_r = color_1.x - color_1.y;
    if (!((excess_b <= 0.0))) {
        local_77 = excess_r <= 0.0;
    } else {
        local_77 = true;
    }
    bool _e20 = local_77;
    if (_e20) {
        return color_1;
    }
    float u_1 = ((2.0 * color_1.x) - color_1.y) - color_1.z;
    float v_1 = 1.7320508 * (color_1.y - color_1.z);
    hue = metal::atan2(v_1, u_1) * 57.29578;
    float _e37 = hue;
    if (_e37 < 0.0) {
        float _e40 = hue;
        hue = _e40 + 360.0;
    }
    float _e43 = hue;
    float _e47 = hue;
    float w_hue = metal::smoothstep(250.0, 270.0, _e43) * (1.0 - metal::smoothstep(330.0, 350.0, _e47));
    if (w_hue <= 0.001) {
        return color_1;
    }
    float edge_contrast = y_max_neighbor - y_c_1;
    float w_edge_1 = metal::smoothstep(0.04, 0.25, edge_contrast);
    float w_highlight = metal::smoothstep(0.04, 0.25, y_max_neighbor);
    float w_fringe = ((w_hue * w_edge_1) * w_highlight) * (defringeAmount / 100.0);
    if (w_fringe <= 0.001) {
        return color_1;
    }
    float r_adj = color_1.x - (w_fringe * excess_r);
    float b_adj = color_1.z - (w_fringe * excess_b);
    return metal::float3(r_adj, color_1.y, b_adj);
}

float proceduralGrainNoise(
    float u,
    float v
) {
    metal::float2 p_4 = 50.0 * metal::fract((metal::float2(u, v) * 0.3183099) + metal::float2(0.71, 0.113));
    return -1.0 + (2.0 * metal::fract((p_4.x * p_4.y) * (p_4.x + p_4.y)));
}

float clusteredGrainNoise(
    metal::float2 p
) {
    metal::float2 i_7 = metal::floor(p);
    metal::float2 f = metal::fract(p);
    metal::float2 u_2 = (f * f) * (metal::float2(3.0) - (2.0 * f));
    float _e12 = proceduralGrainNoise(i_7.x, i_7.y);
    float _e17 = proceduralGrainNoise(i_7.x + 1.0, i_7.y);
    float _e22 = proceduralGrainNoise(i_7.x, i_7.y + 1.0);
    float _e29 = proceduralGrainNoise(i_7.x + 1.0, i_7.y + 1.0);
    return metal::mix(metal::mix(_e12, _e17, u_2.x), metal::mix(_e22, _e29, u_2.x), u_2.y);
}

float evalGrainProcNoise(
    metal::float2 pos,
    float s,
    bool is_instant
) {
    if (is_instant) {
        float s_inst = metal::max(s * 1.5, 1.25);
        float _e9 = clusteredGrainNoise(pos / metal::float2(s_inst));
        float _e18 = clusteredGrainNoise((pos / metal::float2(s_inst * 1.8)) + metal::float2(17.3, 31.7));
        return metal::clamp(((0.6 * _e9) + (0.4 * _e18)) * 1.35, -1.0, 1.0);
    } else {
        float s_phys = metal::max(s * 1.65, 1.25);
        float _e35 = clusteredGrainNoise(pos / metal::float2(s_phys));
        float _e44 = clusteredGrainNoise((pos / metal::float2(s_phys * 0.62)) + metal::float2(37.7, 53.3));
        return metal::clamp(((0.7 * _e35) + (0.3 * _e44)) * 1.4, -1.0, 1.0);
    }
}

float evalGrainEta(
    float proc_val,
    float sensor_seed,
    int grain_mode,
    bool is_instant_1
) {
    if (grain_mode == 0) {
        return 0.0;
    }
    float n_sensor = metal::abs(sensor_seed);
    if (is_instant_1) {
        float w_proc = 1.0 - (0.25 * n_sensor);
        return metal::clamp((w_proc * proc_val) + (0.25 * sensor_seed), -1.0, 1.0);
    } else {
        float w_proc_1 = 1.0 - (0.35 * n_sensor);
        return metal::clamp((w_proc_1 * proc_val) + (0.45 * sensor_seed), -1.0, 1.0);
    }
}

metal::float3 applyStochasticEmulsionGrain(
    metal::float3 color_2,
    float y_c_2,
    float y_l_2,
    float y_r_2,
    float y_t_2,
    float y_b_2,
    float y_tl_2,
    float y_tr_2,
    float y_bl_2,
    float y_br_2,
    metal::float2 p_1,
    int grain_mode_1,
    float cluster_size,
    float grain_amount,
    int archetype
) {
    bool local_78 = {};
    bool local_79 = {};
    if (grain_mode_1 == 0) {
        return color_2;
    }
    float amount_1 = metal::clamp(grain_amount, 0.0, 2.0);
    if (amount_1 < 0.001) {
        return color_2;
    }
    float y_lowpass = (0.16666667 * (((y_l_2 + y_r_2) + y_t_2) + y_b_2)) + (0.083333336 * (((y_tl_2 + y_tr_2) + y_bl_2) + y_br_2));
    float delta_sensor = y_c_2 - y_lowpass;
    float gx_1 = (((y_tr_2 + (2.0 * y_r_2)) + y_br_2) - ((y_tl_2 + (2.0 * y_l_2)) + y_bl_2)) * 0.125;
    float gy_1 = (((y_bl_2 + (2.0 * y_b_2)) + y_br_2) - ((y_tl_2 + (2.0 * y_t_2)) + y_tr_2)) * 0.125;
    float grad_mag_1 = metal::sqrt((gx_1 * gx_1) + (gy_1 * gy_1));
    float edge_suppress = 1.0 / (1.0 + (35.0 * grad_mag_1));
    float delta_noise = delta_sensor * edge_suppress;
    float denom_2 = metal::max(metal::sqrt(metal::max(y_c_2, 0.0)), 0.05);
    float sensor_seed_1 = metal::clamp((delta_noise / denom_2) * 20.0, -1.0, 1.0);
    bool is_instant_2 = archetype == 7;
    float s_2 = metal::max(cluster_size, 0.25);
    float _e82 = evalGrainProcNoise(p_1, s_2, is_instant_2);
    float _e83 = evalGrainEta(_e82, sensor_seed_1, grain_mode_1, is_instant_2);
    float y_clamped = metal::clamp(y_c_2, 0.0, 1.0);
    float nutting = (4.0 * y_clamped) * (1.0 - y_clamped);
    float y_pixel = metal::dot(color_2, metal::float3(0.2627, 0.678, 0.0593));
    if (!((archetype == 6))) {
        local_78 = archetype == 10;
    } else {
        local_78 = true;
    }
    bool _e105 = local_78;
    if (!(_e105)) {
        local_79 = archetype == 11;
    } else {
        local_79 = true;
    }
    bool is_monochrome = local_79;
    if (is_monochrome) {
        float delta_1 = ((_e83 * nutting) * 0.28) * amount_1;
        float y_res = metal::max(y_pixel * (1.0 + delta_1), 0.0);
        return metal::float3(y_res);
    } else {
        float _e127 = evalGrainProcNoise(p_1 + metal::float2(17.3, 31.7), s_2, is_instant_2);
        float _e132 = evalGrainProcNoise(p_1 + metal::float2(73.1, 19.9), s_2, is_instant_2);
        float _e137 = evalGrainProcNoise(p_1 + metal::float2(43.7, 89.3), s_2, is_instant_2);
        float _e138 = evalGrainEta(_e127, sensor_seed_1, grain_mode_1, is_instant_2);
        float _e139 = evalGrainEta(_e132, sensor_seed_1, grain_mode_1, is_instant_2);
        float _e140 = evalGrainEta(_e137, sensor_seed_1, grain_mode_1, is_instant_2);
        float eta_final_r = metal::mix(_e83, _e138, 0.25) * 1.264911;
        float eta_final_g = metal::mix(_e83, _e139, 0.25) * 1.264911;
        float eta_final_b = metal::mix(_e83, _e140, 0.25) * 1.264911;
        float scale_1 = (nutting * 0.28) * amount_1;
        float delta_r = eta_final_r * scale_1;
        float delta_g = eta_final_g * scale_1;
        float delta_b = eta_final_b * scale_1;
        float chroma_damp = 1.0 - (0.1 * nutting);
        float r_c = y_pixel + (chroma_damp * (color_2.x - y_pixel));
        float g_c = y_pixel + (chroma_damp * (color_2.y - y_pixel));
        float b_c = y_pixel + (chroma_damp * (color_2.z - y_pixel));
        float r_res = metal::max(r_c * (1.0 + delta_r), 0.0);
        float g_res = metal::max(g_c * (1.0 + delta_g), 0.0);
        float b_res = metal::max(b_c * (1.0 + delta_b), 0.0);
        return metal::float3(r_res, g_res, b_res);
    }
}

float float_mod(
    float x,
    float y
) {
    return x - (y * metal::floor(x / y));
}

float srgbGammaToLinear(
    float c_2
) {
    float cl = metal::clamp(c_2, 0.0, 1.0);
    if (cl <= 0.04045) {
        return cl / 12.92;
    } else {
        return metal::pow((cl + 0.055) / 1.055, 2.4);
    }
}

metal::float3 srgbGammaToLinear3_(
    metal::float3 c_3
) {
    float _e2 = srgbGammaToLinear(c_3.x);
    float _e4 = srgbGammaToLinear(c_3.y);
    float _e6 = srgbGammaToLinear(c_3.z);
    return metal::float3(_e2, _e4, _e6);
}

float linearToSrgbGamma(
    float c_4
) {
    float cl_1 = metal::clamp(c_4, 0.0, 1.0);
    if (cl_1 <= 0.0031308) {
        return 12.92 * cl_1;
    } else {
        return (1.055 * metal::pow(cl_1, 0.41666666)) - 0.055;
    }
}

metal::float3 linearToSrgbGamma3_(
    metal::float3 c_5
) {
    float _e2 = linearToSrgbGamma(c_5.x);
    float _e4 = linearToSrgbGamma(c_5.y);
    float _e6 = linearToSrgbGamma(c_5.z);
    return metal::float3(_e2, _e4, _e6);
}

metal::float3 rgb2hsv(
    metal::float3 c_6
) {
    float h = 0.0;
    float s_1 = 0.0;
    float maxV = metal::max(c_6.x, metal::max(c_6.y, c_6.z));
    float minV = metal::min(c_6.x, metal::min(c_6.y, c_6.z));
    float delta_2 = maxV - minV;
    if (delta_2 > 0.00001) {
        if (maxV == c_6.x) {
            h = (c_6.y - c_6.z) / delta_2;
            float _e22 = h;
            if (_e22 < 0.0) {
                float _e25 = h;
                h = _e25 + 6.0;
            }
        } else {
            if (maxV == c_6.y) {
                h = ((c_6.z - c_6.x) / delta_2) + 2.0;
            } else {
                h = ((c_6.x - c_6.y) / delta_2) + 4.0;
            }
        }
        float _e42 = h;
        h = _e42 * 60.0;
    }
    if (maxV > 0.00001) {
        s_1 = delta_2 / maxV;
    }
    float _e50 = h;
    float _e51 = s_1;
    return metal::float3(_e50, _e51, maxV);
}

metal::float3 hsv2rgb(
    metal::float3 c_7
) {
    metal::float3 rgb = metal::float3(0.0);
    float h_1 = c_7.x / 60.0;
    float s_3 = c_7.y;
    float v_2 = c_7.z;
    float C = v_2 * s_3;
    float _e8 = float_mod(h_1, 2.0);
    float X = C * (1.0 - metal::abs(_e8 - 1.0));
    float m_1 = v_2 - C;
    if (h_1 < 1.0) {
        rgb = metal::float3(C, X, 0.0);
    } else {
        if (h_1 < 2.0) {
            rgb = metal::float3(X, C, 0.0);
        } else {
            if (h_1 < 3.0) {
                rgb = metal::float3(0.0, C, X);
            } else {
                if (h_1 < 4.0) {
                    rgb = metal::float3(0.0, X, C);
                } else {
                    if (h_1 < 5.0) {
                        rgb = metal::float3(X, 0.0, C);
                    } else {
                        rgb = metal::float3(C, 0.0, X);
                    }
                }
            }
        }
    }
    metal::float3 _e41 = rgb;
    return _e41 + metal::float3(m_1);
}

float agxApplyCurveChannel(
    float x_1
) {
    float xc = metal::clamp(x_1, 0.0, 1.0);
    float curved = ((((((((((15.45672 * xc) - 40.02792) * xc) + 31.87076) * xc) - 6.84882) * xc) + 0.4286) * xc) + 0.12066) * xc;
    return metal::clamp(curved, 0.0, 1.0);
}

metal::float3 agxBaseRec2020Display(
    metal::float3 rec2020_color,
    float contrast_gain
) {
    metal::float3 cComp = {};
    metal::float3 norm = {};
    float minC = metal::min(rec2020_color.x, metal::min(rec2020_color.y, rec2020_color.z));
    cComp = rec2020_color;
    if (minC < 0.0) {
        cComp = rec2020_color - metal::float3(minC);
    }
    metal::float3 _e13 = cComp;
    metal::float3 inset = AGX_INSET_MATRIX * _e13;
    metal::float3 xRel = metal::max(inset / metal::float3(0.18), metal::float3(0.000001));
    metal::float3 logEncoded = (metal::log2(xRel) - metal::float3(-10.0)) / metal::float3(16.5);
    norm = metal::clamp(logEncoded, metal::float3(0.0), metal::float3(1.0));
    if (metal::abs(contrast_gain - 1.0) > 0.001) {
        metal::float3 _e41 = norm;
        norm = metal::clamp(metal::float3(0.6060606) + ((_e41 - metal::float3(0.6060606)) * contrast_gain), metal::float3(0.0), metal::float3(1.0));
    }
    float _e53 = norm.x;
    float _e54 = agxApplyCurveChannel(_e53);
    float _e56 = norm.y;
    float _e57 = agxApplyCurveChannel(_e56);
    float _e59 = norm.z;
    float _e60 = agxApplyCurveChannel(_e59);
    metal::float3 curved_1 = metal::float3(_e54, _e57, _e60);
    return metal::max(AGX_OUTSET_MATRIX * curved_1, metal::float3(0.0));
}

metal::float3 agxToneMap(
    metal::float3 rec2020_color_1,
    float contrast_gain_1
) {
    metal::float3 _e2 = agxBaseRec2020Display(rec2020_color_1, contrast_gain_1);
    metal::float3 rec2020Lin = metal::pow(_e2, metal::float3(2.2));
    return metal::clamp(REC2020_TO_LINEAR_SRGB * rec2020Lin, metal::float3(0.0), metal::float3(1.0));
}

metal::float3 agxApplyPowerOdds(
    metal::float3 c_8,
    float power
) {
    metal::float3 xc_1 = metal::clamp(c_8, metal::float3(0.0), metal::float3(1.0));
    metal::float3 xp = metal::pow(xc_1, metal::float3(power));
    metal::float3 omp = metal::pow(metal::float3(1.0) - xc_1, metal::float3(power));
    return xp / metal::max(xp + omp, metal::float3(0.000000000001));
}

metal::float3 agxToneMapVivid(
    metal::float3 rec2020_color_2,
    float contrast_gain_2
) {
    metal::float3 cComp_1 = {};
    float minC_1 = metal::min(rec2020_color_2.x, metal::min(rec2020_color_2.y, rec2020_color_2.z));
    cComp_1 = rec2020_color_2;
    if (minC_1 < 0.0) {
        cComp_1 = rec2020_color_2 - metal::float3(minC_1);
    }
    metal::float3 _e13 = cComp_1;
    metal::float3 srgbEst = metal::max(REC2020_TO_LINEAR_SRGB * _e13, metal::float3(0.0));
    float mSrgb = metal::max(srgbEst.x, metal::max(srgbEst.y, srgbEst.z));
    metal::float3 _e23 = cComp_1;
    float yRec = metal::dot(_e23, metal::float3(0.2627, 0.678, 0.0593));
    float cuspDeficit = metal::clamp(1.0 - (yRec / metal::max(mSrgb, 0.000001)), 0.0, 1.0);
    float cuspGate = mSrgb / (mSrgb + AGX_CUSP_SHOULDER_MIDPOINT);
    float brillianceGain = metal::exp((-0.8 * ((cuspDeficit * cuspDeficit) * cuspDeficit)) * cuspGate);
    metal::float3 _e46 = cComp_1;
    metal::float3 _e48 = agxToneMap(_e46 * brillianceGain, contrast_gain_2);
    metal::float3 dispSrgb = metal::pow(metal::max(_e48, metal::float3(0.0)), metal::float3(0.45454544));
    metal::float3 _e56 = agxApplyPowerOdds(dispSrgb, AGX_VIVID_CONTRAST_POWER);
    float luma = metal::dot(_e56, metal::float3(0.2126, 0.7152, 0.0722));
    metal::float3 cdlSat = metal::clamp(metal::float3(luma) + (AGX_VIVID_SATURATION * (_e56 - metal::float3(luma))), metal::float3(0.0), metal::float3(1.0));
    return metal::pow(cdlSat, metal::float3(2.2));
}

metal::float3 applyBilateralToneRecovery(
    metal::float3 color_3,
    float y_c_3,
    type_11 y_neighbors_1,
    float highlights,
    float shadows,
    float whites,
    float blacks
) {
    bool local_80 = {};
    bool local_81 = {};
    bool local_82 = {};
    float total_weight = 1.0;
    float weighted_ev_sum = {};
    int i_3 = 0;
    int i_4 = 4;
    int i_5 = 8;
    int i_6 = 12;
    float delta_ev = 0.0;
    if (highlights == 0.0) {
        local_80 = shadows == 0.0;
    } else {
        local_80 = false;
    }
    bool _e14 = local_80;
    if (_e14) {
        local_81 = whites == 0.0;
    } else {
        local_81 = false;
    }
    bool _e20 = local_81;
    if (_e20) {
        local_82 = blacks == 0.0;
    } else {
        local_82 = false;
    }
    bool _e26 = local_82;
    if (_e26) {
        return color_3;
    }
    if (y_c_3 <= 0.000001) {
        return color_3;
    }
    float ev_c = metal::log2(metal::max(y_c_3, 0.00001) / 0.18);
    weighted_ev_sum = ev_c;
    uint2 loop_bound_1 = uint2(4294967295u);
    bool loop_init_1 = true;
    while(true) {
        if (metal::all(loop_bound_1 == uint2(0u))) { break; }
        loop_bound_1 -= uint2(loop_bound_1.y == 0u, 1u);
        if (!loop_init_1) {
            int _e63 = i_3;
            i_3 = as_type<int>(as_type<uint>(_e63) + as_type<uint>(1));
        }
        loop_init_1 = false;
        int _e42 = i_3;
        if (_e42 < 4) {
        } else {
            break;
        }
        {
            int _e45 = i_3;
            float ev_i = metal::log2(metal::max(y_neighbors_1.inner[_e45], 0.00001) / 0.18);
            float d_ev = ev_i - ev_c;
            float w_r = metal::exp(-((d_ev * d_ev)) * 0.125);
            float w = 0.60653067 * w_r;
            float _e58 = total_weight;
            total_weight = _e58 + w;
            float _e60 = weighted_ev_sum;
            weighted_ev_sum = _e60 + (w * ev_i);
        }
    }
    uint2 loop_bound_2 = uint2(4294967295u);
    bool loop_init_2 = true;
    while(true) {
        if (metal::all(loop_bound_2 == uint2(0u))) { break; }
        loop_bound_2 -= uint2(loop_bound_2.y == 0u, 1u);
        if (!loop_init_2) {
            int _e89 = i_4;
            i_4 = as_type<int>(as_type<uint>(_e89) + as_type<uint>(1));
        }
        loop_init_2 = false;
        int _e68 = i_4;
        if (_e68 < 8) {
        } else {
            break;
        }
        {
            int _e71 = i_4;
            float ev_i_1 = metal::log2(metal::max(y_neighbors_1.inner[_e71], 0.00001) / 0.18);
            float d_ev_1 = ev_i_1 - ev_c;
            float w_r_1 = metal::exp(-((d_ev_1 * d_ev_1)) * 0.125);
            float w_1 = 0.36787945 * w_r_1;
            float _e84 = total_weight;
            total_weight = _e84 + w_1;
            float _e86 = weighted_ev_sum;
            weighted_ev_sum = _e86 + (w_1 * ev_i_1);
        }
    }
    uint2 loop_bound_3 = uint2(4294967295u);
    bool loop_init_3 = true;
    while(true) {
        if (metal::all(loop_bound_3 == uint2(0u))) { break; }
        loop_bound_3 -= uint2(loop_bound_3.y == 0u, 1u);
        if (!loop_init_3) {
            int _e115 = i_5;
            i_5 = as_type<int>(as_type<uint>(_e115) + as_type<uint>(1));
        }
        loop_init_3 = false;
        int _e94 = i_5;
        if (_e94 < 12) {
        } else {
            break;
        }
        {
            int _e97 = i_5;
            float ev_i_2 = metal::log2(metal::max(y_neighbors_1.inner[_e97], 0.00001) / 0.18);
            float d_ev_2 = ev_i_2 - ev_c;
            float w_r_2 = metal::exp(-((d_ev_2 * d_ev_2)) * 0.125);
            float w_2 = 0.60653067 * w_r_2;
            float _e110 = total_weight;
            total_weight = _e110 + w_2;
            float _e112 = weighted_ev_sum;
            weighted_ev_sum = _e112 + (w_2 * ev_i_2);
        }
    }
    uint2 loop_bound_4 = uint2(4294967295u);
    bool loop_init_4 = true;
    while(true) {
        if (metal::all(loop_bound_4 == uint2(0u))) { break; }
        loop_bound_4 -= uint2(loop_bound_4.y == 0u, 1u);
        if (!loop_init_4) {
            int _e141 = i_6;
            i_6 = as_type<int>(as_type<uint>(_e141) + as_type<uint>(1));
        }
        loop_init_4 = false;
        int _e120 = i_6;
        if (_e120 < 16) {
        } else {
            break;
        }
        {
            int _e123 = i_6;
            float ev_i_3 = metal::log2(metal::max(y_neighbors_1.inner[_e123], 0.00001) / 0.18);
            float d_ev_3 = ev_i_3 - ev_c;
            float w_r_3 = metal::exp(-((d_ev_3 * d_ev_3)) * 0.125);
            float w_3 = 0.36787945 * w_r_3;
            float _e136 = total_weight;
            total_weight = _e136 + w_3;
            float _e138 = weighted_ev_sum;
            weighted_ev_sum = _e138 + (w_3 * ev_i_3);
        }
    }
    float _e144 = weighted_ev_sum;
    float _e145 = total_weight;
    float ev_base = _e144 / _e145;
    if (blacks != 0.0) {
        float u_3 = metal::clamp((-(ev_base) - 1.0) / 3.0, 0.0, 1.0);
        float w_blacks = (u_3 * u_3) * (3.0 - (2.0 * u_3));
        float _e165 = delta_ev;
        delta_ev = _e165 + (((blacks / 100.0) * 1.2) * w_blacks);
    }
    if (shadows != 0.0) {
        float u_4 = metal::clamp(-(ev_base) / 3.0, 0.0, 1.0);
        float w_shadows = (u_4 * u_4) * (3.0 - (2.0 * u_4));
        float _e186 = delta_ev;
        delta_ev = _e186 + (((shadows / 100.0) * 2.25) * w_shadows);
    }
    if (highlights != 0.0) {
        float u_5 = metal::clamp(ev_base / 3.0, 0.0, 1.0);
        float w_highlights = (u_5 * u_5) * (3.0 - (2.0 * u_5));
        float _e206 = delta_ev;
        delta_ev = _e206 + (((highlights / 100.0) * 2.25) * w_highlights);
    }
    if (whites != 0.0) {
        float u_6 = metal::clamp((ev_base - 1.0) / 3.0, 0.0, 1.0);
        float w_whites = (u_6 * u_6) * (3.0 - (2.0 * u_6));
        float _e228 = delta_ev;
        delta_ev = _e228 + (((whites / 100.0) * 1.2) * w_whites);
    }
    float _e235 = delta_ev;
    if (_e235 == 0.0) {
        return color_3;
    }
    float detail = metal::clamp(ev_c - ev_base, -3.0, 3.0);
    float _e244 = delta_ev;
    float detail_boost = (0.35 * detail) * (metal::abs(_e244) / 2.25);
    float _e249 = delta_ev;
    float gain = metal::exp2(metal::clamp(_e249 + detail_boost, -6.0, 6.0));
    return color_3 * gain;
}

metal::float3 applyColorAdjustments(
    metal::float3 rgb_1,
    float vibrance,
    float saturation,
    float deepBlue,
    float foliage
) {
    bool local_83 = {};
    bool local_84 = {};
    bool local_85 = {};
    metal::float3 c_9 = {};
    float skinProtect = 1.0;
    float vibGain = {};
    if (vibrance == 0.0) {
        local_83 = saturation == 0.0;
    } else {
        local_83 = false;
    }
    bool _e12 = local_83;
    if (_e12) {
        local_84 = deepBlue == 0.0;
    } else {
        local_84 = false;
    }
    bool _e18 = local_84;
    if (_e18) {
        local_85 = foliage == 0.0;
    } else {
        local_85 = false;
    }
    bool _e24 = local_85;
    if (_e24) {
        return rgb_1;
    }
    c_9 = metal::max(rgb_1, metal::float3(0.0));
    float _e30 = c_9.x;
    float _e34 = c_9.y;
    float _e39 = c_9.z;
    float lum = ((0.2627 * _e30) + (0.678 * _e34)) + (0.0593 * _e39);
    if (saturation != 0.0) {
        float satGain = metal::max(1.0 + (saturation / 100.0), 0.0);
        metal::float3 _e52 = c_9;
        c_9 = metal::float3(lum) + ((_e52 - metal::float3(lum)) * satGain);
    }
    if (vibrance != 0.0) {
        float _e60 = c_9.x;
        float _e62 = c_9.y;
        float _e65 = c_9.z;
        float maxC = metal::max(metal::max(_e60, _e62), _e65);
        float _e68 = c_9.x;
        float _e70 = c_9.y;
        float _e73 = c_9.z;
        float minC_2 = metal::min(metal::min(_e68, _e70), _e73);
        float chroma = maxC - minC_2;
        float _e79 = c_9.x;
        float _e81 = c_9.y;
        float _e84 = c_9.z;
        float sum = (_e79 + _e81) + _e84;
        if (sum > 0.00001) {
            float _e89 = c_9.x;
            float rN = _e89 / sum;
            float _e92 = c_9.y;
            float gN = _e92 / sum;
            float bN = (1.0 - rN) - gN;
            float deltaCross = (gN + (0.35 * rN)) - 0.478;
            float dCross = deltaCross / 0.04;
            float dMel = (rN - 0.48) / 0.16;
            float d2_ = (dCross * dCross) + (dMel * dMel);
            float gauss = metal::exp(-0.5 * d2_);
            float uLum = metal::clamp((sum - 0.005) / 0.025, 0.0, 1.0);
            float wLum = (uLum * uLum) * (3.0 - (2.0 * uLum));
            float uRg = metal::clamp((rN - gN) / 0.05, 0.0, 1.0);
            float wRg = (uRg * uRg) * (3.0 - (2.0 * uRg));
            float uRb = metal::clamp((rN - bN) / 0.08, 0.0, 1.0);
            float wRb = (uRb * uRb) * (3.0 - (2.0 * uRb));
            float uGb = metal::clamp(((gN - bN) + 0.05) / 0.1, 0.0, 1.0);
            float wGb = (uGb * uGb) * (3.0 - (2.0 * uGb));
            float skinMetric = (((gauss * wLum) * wRg) * wRb) * wGb;
            skinProtect = 1.0 - (0.85 * skinMetric);
        }
        vibGain = (vibrance / 100.0) * 0.6;
        if (vibrance > 0.0) {
            float normChroma = metal::clamp(chroma / metal::max(lum, 0.0001), 0.0, 1.0);
            float _e193 = skinProtect;
            vibGain = (((vibrance / 100.0) * (1.0 - normChroma)) * 0.8) * _e193;
        }
        metal::float3 _e195 = c_9;
        metal::float3 _e196 = c_9;
        float _e199 = vibGain;
        c_9 = _e195 + ((_e196 - metal::float3(lum)) * _e199);
    }
    if (deepBlue != 0.0) {
        float _e205 = c_9.x;
        float _e207 = c_9.y;
        float maxWarm = metal::max(_e205, _e207);
        float _e210 = c_9.z;
        float skySignal = metal::max(_e210 - maxWarm, 0.0);
        if (skySignal > 0.0) {
            float x_3 = deepBlue / 100.0;
            float factor = metal::sign(x_3) * metal::pow(metal::abs(x_3), 1.6);
            float _e225 = c_9.x;
            c_9.x = _e225 - ((factor * skySignal) * 0.28);
            float _e232 = c_9.y;
            c_9.y = _e232 - ((factor * skySignal) * 0.18);
            float _e239 = c_9.z;
            c_9.z = _e239 - ((factor * skySignal) * 0.15);
        }
    }
    if (foliage != 0.0) {
        float _e247 = c_9.x;
        float _e249 = c_9.z;
        float maxRb = metal::max(_e247, _e249);
        float _e252 = c_9.y;
        float greenSignal = metal::max(_e252 - maxRb, 0.0);
        if (greenSignal > 0.0) {
            float x_4 = foliage / 100.0;
            float factor_1 = metal::sign(x_4) * metal::pow(metal::abs(x_4), 1.6);
            float _e267 = c_9.x;
            c_9.x = _e267 - ((factor_1 * greenSignal) * 0.3);
            float _e274 = c_9.z;
            c_9.z = _e274 - ((factor_1 * greenSignal) * 0.15);
            float _e281 = c_9.y;
            c_9.y = _e281 + ((factor_1 * greenSignal) * 0.1);
        }
    }
    metal::float3 _e286 = c_9;
    return metal::max(_e286, metal::float3(0.0));
}

metal::float3 applySplitToning(
    metal::float3 rgb_2,
    float shadowHue,
    float shadowSat,
    float highlightHue,
    float highlightSat,
    float balance
) {
    bool local_86 = {};
    metal::float3 delta = metal::float3(0.0);
    bool local_87 = {};
    bool local_88 = {};
    if (shadowSat <= 0.0) {
        local_86 = highlightSat <= 0.0;
    } else {
        local_86 = false;
    }
    bool _e13 = local_86;
    if (_e13) {
        return rgb_2;
    }
    float lum_1 = ((0.2627 * rgb_2.x) + (0.678 * rgb_2.y)) + (0.0593 * rgb_2.z);
    float yClamp = metal::clamp(lum_1, 0.0, 1.0);
    float t = metal::clamp(0.5 - ((balance / 100.0) * 0.25), 0.1, 0.9);
    if (shadowSat > 0.0) {
        local_87 = yClamp < t;
    } else {
        local_87 = false;
    }
    bool _e46 = local_87;
    if (_e46) {
        float u_s = (t - yClamp) / t;
        float w_s = ((u_s * u_s) * (3.0 - (2.0 * u_s))) * (shadowSat / 100.0);
        metal::float3 _e61 = hsv2rgb(metal::float3(shadowHue, 1.0, 1.0));
        float tLum = ((0.2627 * _e61.x) + (0.678 * _e61.y)) + (0.0593 * _e61.z);
        metal::float3 _e73 = delta;
        delta = _e73 + (metal::float3(w_s) * (_e61 - metal::float3(tLum)));
    }
    if (highlightSat > 0.0) {
        local_88 = yClamp > t;
    } else {
        local_88 = false;
    }
    bool _e85 = local_88;
    if (_e85) {
        float u_h = (yClamp - t) / (1.0 - t);
        float w_h = ((u_h * u_h) * (3.0 - (2.0 * u_h))) * (highlightSat / 100.0);
        metal::float3 _e102 = hsv2rgb(metal::float3(highlightHue, 1.0, 1.0));
        float tLum_1 = ((0.2627 * _e102.x) + (0.678 * _e102.y)) + (0.0593 * _e102.z);
        metal::float3 _e114 = delta;
        delta = _e114 + (metal::float3(w_h) * (_e102 - metal::float3(tLum_1)));
    }
    metal::float3 _e120 = delta;
    return metal::clamp(rgb_2 + _e120, metal::float3(0.0), metal::float3(1.0));
}

float applyPaperGrade(
    float val,
    float grade
) {
    float scale = 0.4;
    if (metal::abs(grade) < 0.001) {
        return val;
    }
    if (grade >= 0.0) {
        scale = 0.6;
    }
    float _e12 = scale;
    float alpha_1 = (grade / 2.0) * _e12;
    return metal::clamp(val + (((alpha_1 * val) * (1.0 - val)) * ((2.0 * val) - 1.0)), 0.0, 1.0);
}

metal::float3 applyBaseWarmth(
    metal::float3 rgb_3,
    float warmth
) {
    metal::float3 mult = metal::float3(1.0);
    if (metal::abs(warmth) < 0.001) {
        return rgb_3;
    }
    float lum_2 = ((0.2627 * rgb_3.x) + (0.678 * rgb_3.y)) + (0.0593 * rgb_3.z);
    float highlightWeight = metal::clamp(metal::pow(lum_2, 0.6), 0.0, 1.0);
    float factor_2 = (warmth / 100.0) * highlightWeight;
    if (factor_2 > 0.0) {
        mult = metal::float3(1.0, 1.0 - (factor_2 * 0.013849), 1.0 - (factor_2 * 0.051111));
    } else {
        float absF = -(factor_2);
        mult = metal::float3(1.0 - (absF * 0.033699), 1.0 - (absF * 0.031749), 1.0);
    }
    metal::float3 _e50 = mult;
    return metal::clamp(rgb_3 * _e50, metal::float3(0.0), metal::float3(1.0));
}

metal::float3 getEnlargerFilterWeights(
    int filterMode
) {
    if (filterMode == 1) {
        return metal::float3(0.35, 0.6, 0.05);
    }
    if (filterMode == 2) {
        return metal::float3(0.55, 0.42, 0.03);
    }
    if (filterMode == 3) {
        return metal::float3(0.85, 0.15, 0.0);
    }
    if (filterMode == 4) {
        return metal::float3(0.15, 0.8, 0.05);
    }
    if (filterMode == 5) {
        return metal::float3(0.0, 0.6, 0.4);
    }
    return metal::float3(0.2627, 0.678, 0.0593);
}

metal::float3 applyPrintMedia(
    metal::float3 rgb_4,
    int mediaMode,
    int filterMode_1,
    float paperGrade,
    float processDepth
) {
    float rOut = {};
    float gOut = {};
    float bOut = {};
    if (mediaMode == 0) {
        return rgb_4;
    }
    float depth = metal::clamp(processDepth / 100.0, 0.0, 1.0);
    if (mediaMode == 1) {
        float _e15 = applyPaperGrade(rgb_4.x, paperGrade);
        float _e17 = applyPaperGrade(rgb_4.y, paperGrade);
        float _e19 = applyPaperGrade(rgb_4.z, paperGrade);
        float uR = metal::clamp((_e15 - 0.7) / 0.3, 0.0, 1.0);
        float rP = _e15 - ((((0.045 * depth) * uR) * uR) * (3.0 - (2.0 * uR)));
        float uG = metal::clamp((_e17 - 0.7) / 0.3, 0.0, 1.0);
        float gP = _e17 - ((((0.045 * depth) * uG) * uG) * (3.0 - (2.0 * uG)));
        float uB = metal::clamp((_e19 - 0.7) / 0.3, 0.0, 1.0);
        float bP = _e19 - ((((0.045 * depth) * uB) * uB) * (3.0 - (2.0 * uB)));
        float lum_3 = ((0.2627 * rP) + (0.678 * gP)) + (0.0593 * bP);
        float satScale = 0.7 + (0.35 * depth);
        rOut = metal::clamp(lum_3 + ((rP - lum_3) * satScale), 0.0, 1.0);
        gOut = metal::clamp(lum_3 + ((gP - lum_3) * satScale), 0.0, 1.0);
        bOut = metal::clamp(lum_3 + ((bP - lum_3) * satScale), 0.0, 1.0);
        float dyeDensity = (0.04 * metal::max(1.0 - lum_3, 0.0)) * depth;
        float _e111 = rOut;
        rOut = metal::clamp(_e111 * (1.0 - (dyeDensity * 0.4)), 0.0, 1.0);
        float _e120 = gOut;
        gOut = metal::clamp(_e120 * (1.0 - (dyeDensity * 0.6)), 0.0, 1.0);
        float _e129 = bOut;
        bOut = metal::clamp(_e129 * (1.0 - (dyeDensity * 0.9)), 0.0, 1.0);
        float _e138 = rOut;
        float _e139 = gOut;
        float _e140 = bOut;
        return metal::float3(_e138, _e139, _e140);
    } else {
        if (mediaMode == 2) {
            float _e145 = applyPaperGrade(rgb_4.x, paperGrade);
            float _e147 = applyPaperGrade(rgb_4.y, paperGrade);
            float _e149 = applyPaperGrade(rgb_4.z, paperGrade);
            float shadowPow = 1.0 + (0.12 * depth);
            float rP_1 = metal::pow(_e145, shadowPow);
            float gP_1 = metal::pow(_e147, shadowPow);
            float bP_1 = metal::pow(_e149, shadowPow);
            float lum_4 = ((0.2627 * rP_1) + (0.678 * gP_1)) + (0.0593 * bP_1);
            float azoSat = 0.8 + (0.3 * depth);
            float rOut_1 = metal::clamp(lum_4 + ((rP_1 - lum_4) * azoSat), 0.0, 1.0);
            float gOut_1 = metal::clamp(lum_4 + ((gP_1 - lum_4) * azoSat), 0.0, 1.0);
            float bOut_1 = metal::clamp(lum_4 + ((bP_1 - lum_4) * azoSat), 0.0, 1.0);
            return metal::float3(rOut_1, gOut_1, bOut_1);
        } else {
            if (mediaMode == 3) {
                metal::float3 _e190 = getEnlargerFilterWeights(filterMode_1);
                float rawLum = metal::clamp(metal::dot(rgb_4, _e190), 0.0, 1.0);
                float _e195 = applyPaperGrade(rawLum, paperGrade);
                float dmaxGamma = 1.0 + (0.08 * depth);
                float silverToned = metal::pow(_e195, dmaxGamma);
                return metal::float3(silverToned);
            } else {
                if (mediaMode == 4) {
                    metal::float3 _e204 = getEnlargerFilterWeights(filterMode_1);
                    float rawLum_1 = metal::clamp(metal::dot(rgb_4, _e204), 0.0, 1.0);
                    float _e209 = applyPaperGrade(rawLum_1, paperGrade);
                    float shadowPow_1 = 1.0 + (0.1 * depth);
                    float silverDeep = metal::pow(_e209, shadowPow_1);
                    float midMask = (4.0 * _e209) * (1.0 - _e209);
                    float shadowMask = ((4.0 * _e209) * (1.0 - _e209)) * (1.0 - _e209);
                    float rTone = silverDeep + (depth * ((midMask * 0.025) + (shadowMask * 0.02)));
                    float gTone = silverDeep + (depth * ((midMask * 0.01) - (shadowMask * 0.012)));
                    float bTone = silverDeep + (depth * ((-(midMask) * 0.015) + (shadowMask * 0.025)));
                    metal::float3 toned = metal::clamp(metal::float3(rTone, gTone, bTone), metal::float3(0.0), metal::float3(1.0));
                    metal::float3 _e257 = applyBaseWarmth(toned, 5.0);
                    return _e257;
                } else {
                    if (mediaMode == 5) {
                        metal::float3 _e260 = getEnlargerFilterWeights(filterMode_1);
                        float rawLum_2 = metal::clamp(metal::dot(rgb_4, _e260), 0.0, 1.0);
                        float _e265 = applyPaperGrade(rawLum_2, paperGrade);
                        float ptScale = _e265 + ((((depth * 0.1) * _e265) * (1.0 - _e265)) * (1.0 - _e265));
                        float midWarmth = (4.0 * _e265) * (1.0 - _e265);
                        float rTone_1 = ptScale + ((depth * midWarmth) * 0.04);
                        float gTone_1 = ptScale + ((depth * midWarmth) * 0.024);
                        float bTone_1 = ptScale - ((depth * midWarmth) * 0.016);
                        metal::float3 toned_1 = metal::clamp(metal::float3(rTone_1, gTone_1, bTone_1), metal::float3(0.0), metal::float3(1.0));
                        metal::float3 _e301 = applyBaseWarmth(toned_1, 10.0 * depth);
                        return _e301;
                    } else {
                        if (mediaMode == 6) {
                            metal::float3 _e304 = getEnlargerFilterWeights(filterMode_1);
                            float rawLum_3 = metal::clamp(metal::dot(rgb_4, _e304), 0.0, 1.0);
                            float _e309 = applyPaperGrade(rawLum_3, paperGrade);
                            float density = 1.0 - _e309;
                            float rP_2 = _e309 * (1.0 - ((0.85 * depth) * density));
                            float gP_2 = _e309 * (1.0 - ((0.45 * depth) * density));
                            float bP_2 = _e309 * (1.0 - ((0.05 * depth) * density));
                            metal::float3 toned_2 = metal::clamp(metal::float3(rP_2, gP_2, bP_2), metal::float3(0.0), metal::float3(1.0));
                            metal::float3 _e338 = applyBaseWarmth(toned_2, 8.0 * depth);
                            return _e338;
                        } else {
                            if (mediaMode == 7) {
                                metal::float3 _e341 = getEnlargerFilterWeights(filterMode_1);
                                float rawLum_4 = metal::clamp(metal::dot(rgb_4, _e341), 0.0, 1.0);
                                float _e346 = applyPaperGrade(rawLum_4, paperGrade);
                                float c_12 = metal::clamp(_e346, 0.0, 1.0);
                                float sLum = metal::clamp((c_12 + (((0.22 * c_12) * (1.0 - c_12)) * ((2.0 * c_12) - 1.0))) + ((0.14 * c_12) * (1.0 - c_12)), 0.0, 1.0);
                                float ferro = metal::pow(sLum, 1.0 + (0.15 * depth));
                                float silver = metal::clamp((ferro * depth) + (_e346 * (1.0 - depth)), 0.0, 1.0);
                                return metal::float3(silver);
                            }
                        }
                    }
                }
            }
        }
    }
    return rgb_4;
}

float applyFilmCharacteristicCurve(
    float val_1,
    float gamma,
    float shoulder,
    float toe
) {
    float base = {};
    float v_3 = metal::clamp(val_1, 0.0, 2.0);
    base = v_3;
    if (metal::abs(gamma - 1.0) > 0.001) {
        float u_7 = metal::clamp(v_3 / (v_3 + 0.35), 0.0, 1.0);
        float gMod = (gamma - 1.0) * 0.4;
        base = metal::max(v_3 + (((gMod * u_7) * (1.0 - u_7)) * ((2.0 * u_7) - 1.0)), 0.0);
    }
    float _e35 = base;
    float tS = metal::clamp((_e35 - 0.65) / 0.35, 0.0, 1.0);
    float compS = (((shoulder * 0.12) * tS) * tS) * (3.0 - (2.0 * tS));
    float _e52 = base;
    float tT = metal::clamp(_e52 / 0.35, 0.0, 1.0);
    float compT = ((toe * 0.06) * (1.0 - tT)) * (1.0 - tT);
    float _e66 = base;
    return metal::max((_e66 - compS) - compT, 0.0);
}

metal::float3 applyDirChemicalCoupling(
    metal::float3 rgb_5,
    float c_rg,
    float c_rb,
    float c_gr,
    float c_gb,
    float c_br,
    float c_bg
) {
    float d_r = -((metal::log(metal::max(rgb_5.x, 0.0001)) * 0.4342945));
    float d_g = -((metal::log(metal::max(rgb_5.y, 0.0001)) * 0.4342945));
    float d_b = -((metal::log(metal::max(rgb_5.z, 0.0001)) * 0.4342945));
    float c_rr = (1.0 - c_rg) - c_rb;
    float c_gg = (1.0 - c_gr) - c_gb;
    float c_bb = (1.0 - c_br) - c_bg;
    float d_r_out = ((c_rr * d_r) + (c_rg * d_g)) + (c_rb * d_b);
    float d_g_out = ((c_gr * d_r) + (c_gg * d_g)) + (c_gb * d_b);
    float d_b_out = ((c_br * d_r) + (c_bg * d_g)) + (c_bb * d_b);
    return metal::clamp(metal::float3(metal::pow(10.0, -(d_r_out)), metal::pow(10.0, -(d_g_out)), metal::pow(10.0, -(d_b_out))), metal::float3(0.0), metal::float3(2.0));
}

float applyEmulsionSCurve(
    float x_2,
    float alpha,
    float beta
) {
    float c_13 = metal::clamp(x_2, 0.0, 1.0);
    float poly = (c_13 + (((alpha * c_13) * (1.0 - c_13)) * ((2.0 * c_13) - 1.0))) + ((beta * c_13) * (1.0 - c_13));
    return metal::clamp(poly, 0.0, 1.0);
}

metal::float3 applyRecordingEmulsion(
    metal::float3 rgb_6,
    int archetype_1,
    float pushPullEv,
    int filterMode_2
) {
    if (archetype_1 == 0) {
        return rgb_6;
    }
    float expGain = metal::pow(2.0, metal::clamp(pushPullEv, -2.0, 2.0));
    metal::float3 curRgb = metal::max(rgb_6 * expGain, metal::float3(0.0));
    if (archetype_1 == 1) {
        metal::float3 _e23 = applyDirChemicalCoupling(curRgb, -0.04, 0.02, -0.08, 0.02, 0.02, -0.05);
        float _e28 = applyFilmCharacteristicCurve(_e23.x, 0.92, 0.38, 0.04);
        float _e33 = applyFilmCharacteristicCurve(_e23.y, 0.9, 0.38, 0.06);
        float _e38 = applyFilmCharacteristicCurve(_e23.z, 0.88, 0.4, 0.12);
        return metal::float3(_e28, _e33, _e38);
    } else {
        if (archetype_1 == 2) {
            metal::float3 _e48 = applyDirChemicalCoupling(curRgb, -0.15, -0.08, -0.18, -0.08, -0.06, -0.12);
            float _e53 = applyFilmCharacteristicCurve(_e48.x, 1.1, 0.12, 0.14);
            float _e58 = applyFilmCharacteristicCurve(_e48.y, 1.12, 0.1, 0.14);
            float _e63 = applyFilmCharacteristicCurve(_e48.z, 1.11, 0.12, 0.16);
            return metal::float3(_e53, _e58, _e63);
        } else {
            if (archetype_1 == 3) {
                metal::float3 _e73 = applyDirChemicalCoupling(curRgb, -0.08, 0.06, -0.1, 0.04, 0.08, -0.04);
                float _e78 = applyFilmCharacteristicCurve(_e73.x, 1.05, 0.18, 0.08);
                float _e83 = applyFilmCharacteristicCurve(_e73.y, 1.06, 0.16, 0.1);
                float _e88 = applyFilmCharacteristicCurve(_e73.z, 1.08, 0.14, 0.14);
                return metal::float3(_e78, _e83, _e88);
            } else {
                if (archetype_1 == 4) {
                    metal::float3 _e98 = applyDirChemicalCoupling(curRgb, -0.02, 0.01, -0.03, 0.01, 0.01, -0.02);
                    float _e103 = applyFilmCharacteristicCurve(_e98.x, 0.82, 0.45, 0.08);
                    float _e108 = applyFilmCharacteristicCurve(_e98.y, 0.82, 0.45, 0.08);
                    float _e113 = applyFilmCharacteristicCurve(_e98.z, 0.82, 0.45, 0.08);
                    return metal::float3(_e103, _e108, _e113);
                } else {
                    if (archetype_1 == 5) {
                        metal::float3 _e123 = applyDirChemicalCoupling(curRgb, -0.02, 0.04, -0.06, 0.03, 0.04, -0.03);
                        float _e128 = applyFilmCharacteristicCurve(_e123.x, 1.12, 0.22, 0.05);
                        float _e133 = applyFilmCharacteristicCurve(_e123.y, 1.08, 0.22, 0.08);
                        float _e138 = applyFilmCharacteristicCurve(_e123.z, 0.98, 0.24, 0.16);
                        return metal::float3(_e128, _e133, _e138);
                    } else {
                        if (archetype_1 == 6) {
                            metal::float3 _e142 = getEnlargerFilterWeights(filterMode_2);
                            float panLum = metal::dot(curRgb, _e142);
                            float _e147 = applyFilmCharacteristicCurve(panLum, 1.08, 0.3, 0.25);
                            return metal::float3(_e147);
                        } else {
                            if (archetype_1 == 7) {
                                metal::float3 _e157 = applyDirChemicalCoupling(curRgb, -0.03, 0.02, -0.04, 0.03, 0.01, -0.03);
                                float _e162 = applyFilmCharacteristicCurve(_e157.x, 0.98, 0.35, 0.12);
                                float _e167 = applyFilmCharacteristicCurve(_e157.y, 0.98, 0.35, 0.12);
                                float _e172 = applyFilmCharacteristicCurve(_e157.z, 0.98, 0.35, 0.12);
                                return metal::float3(_e162, _e167, _e172);
                            } else {
                                if (archetype_1 == 8) {
                                    metal::float3 _e182 = applyDirChemicalCoupling(curRgb, -0.05, 0.01, -0.07, 0.02, 0.02, -0.04);
                                    float _e187 = applyFilmCharacteristicCurve(_e182.x, 0.96, 0.32, 0.08);
                                    float _e192 = applyFilmCharacteristicCurve(_e182.y, 0.94, 0.32, 0.03);
                                    float _e197 = applyFilmCharacteristicCurve(_e182.z, 0.92, 0.3, 0.1);
                                    return metal::float3(_e187, _e192, _e197);
                                } else {
                                    if (archetype_1 == 9) {
                                        metal::float3 _e207 = applyDirChemicalCoupling(curRgb, -0.06, 0.02, -0.14, 0.05, 0.04, -0.08);
                                        float _e212 = applyFilmCharacteristicCurve(_e207.x, 0.92, 0.36, 0.14);
                                        float _e217 = applyFilmCharacteristicCurve(_e207.y, 0.92, 0.36, 0.04);
                                        float _e222 = applyFilmCharacteristicCurve(_e207.z, 0.94, 0.34, 0.04);
                                        return metal::float3(_e212, _e217, _e222);
                                    } else {
                                        if (archetype_1 == 10) {
                                            metal::float3 _e226 = getEnlargerFilterWeights(filterMode_2);
                                            float panLum_1 = metal::dot(curRgb, _e226);
                                            float _e230 = applyEmulsionSCurve(panLum_1, 0.32, -0.08);
                                            return metal::float3(_e230);
                                        } else {
                                            if (archetype_1 == 11) {
                                                metal::float3 _e234 = getEnlargerFilterWeights(filterMode_2);
                                                float panLum_2 = metal::dot(curRgb, _e234);
                                                float _e238 = applyEmulsionSCurve(panLum_2, 0.18, 0.1);
                                                return metal::float3(_e238);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    return rgb_6;
}

float ign(
    metal::float2 p_2
) {
    metal::float3 ignCoeffs = metal::float3(0.06711056, 0.00583715, 52.982918);
    return metal::fract(ignCoeffs.z * metal::fract(metal::dot(p_2, ignCoeffs.xy)));
}

struct vertexShaderInput {
};
struct vertexShaderOutput {
    metal::float4 position [[position]];
    metal::float2 texCoord [[user(loc0), center_perspective]];
};
vertex vertexShaderOutput vertexShader(
  uint vertex_id [[vertex_id]]
, constant VertexQuad& quad_ [[buffer(0)]]
) {
    VertexOutput out = {};
    metal::float2 _e7 = quad_.vertices.inner[vertex_id].position;
    out.position = metal::float4(_e7, 0.0, 1.0);
    metal::float2 _e16 = quad_.vertices.inner[vertex_id].texCoord;
    out.texCoord = _e16;
    VertexOutput _e17 = out;
    const auto _tmp = _e17;
    return vertexShaderOutput { _tmp.position, _tmp.texCoord };
}


struct fragmentShaderInput {
    metal::float2 texCoord [[user(loc0), center_perspective]];
};
struct fragmentShaderOutput {
    metal::float4 member_1 [[color(0)]];
};
fragment fragmentShaderOutput fragmentShader(
  fragmentShaderInput varyings_1 [[stage_in]]
, metal::float4 position [[position]]
, constant ShaderUniforms& uniforms_2 [[buffer(1)]]
, metal::texture2d<float, metal::access::sample> u_texture [[texture(0)]]
, metal::sampler u_sampler [[sampler(0)]]
, metal::texture3d<float, metal::access::sample> u_lut_3d [[texture(1)]]
, metal::sampler u_lut_sampler [[sampler(1)]]
, metal::texture1d<float, metal::access::sample> u_curve_master_lut [[texture(2)]]
, metal::texture1d<float, metal::access::sample> u_curve_rgb_lut [[texture(3)]]
, metal::sampler u_curve_sampler [[sampler(2)]]
, metal::texture2d<float, metal::access::sample> u_gain_map [[texture(4)]]
, metal::sampler u_gain_map_sampler [[sampler(3)]]
, metal::texture3d<float, metal::access::sample> u_proof_lut [[texture(5)]]
, metal::sampler u_proof_sampler [[sampler(4)]]
) {
    const VertexOutput in = { position, varyings_1.texCoord };
    bool local = {};
    bool local_1 = {};
    bool local_2 = {};
    metal::float4 sampledColor = {};
    bool local_3 = {};
    bool local_4 = {};
    bool local_5 = {};
    bool local_6 = {};
    bool local_7 = {};
    bool local_8 = {};
    bool local_9 = {};
    bool local_10 = {};
    bool local_11 = {};
    bool local_12 = {};
    bool local_13 = {};
    bool local_14 = {};
    bool local_15 = {};
    bool local_16 = {};
    bool local_17 = {};
    bool local_18 = {};
    bool local_19 = {};
    bool local_20 = {};
    bool local_21 = {};
    bool local_22 = {};
    bool local_23 = {};
    bool local_24 = {};
    bool local_25 = {};
    bool local_26 = {};
    bool local_27 = {};
    bool local_28 = {};
    bool local_29 = {};
    bool local_30 = {};
    bool local_31 = {};
    bool local_32 = {};
    bool local_33 = {};
    bool local_34 = {};
    float editExposure = {};
    float editTemp = {};
    float editTint = {};
    float editContrast = {};
    float editHighlights = {};
    float editShadows = {};
    float editWhites = {};
    float editBlacks = {};
    float editVibrance = {};
    float editSaturation = {};
    float editDeepBlue = {};
    float editFoliage = {};
    float editSplitShadowSat = {};
    float editSplitHighlightSat = {};
    metal::float3 rec2020Color = {};
    float rScale = 1.0;
    float gScale = 1.0;
    float bScale = 1.0;
    float baseTemp = 5500.0;
    bool local_35 = {};
    float baseTint = 0.0;
    bool local_36 = {};
    bool local_37 = {};
    float vigGain = 1.0;
    float exposureGain = 1.0;
    bool local_38 = {};
    bool local_39 = {};
    bool local_40 = {};
    type_11 y_neighbors = type_11 {{0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0}};
    int i = 0;
    metal::float3 c = {};
    bool local_41 = {};
    bool local_42 = {};
    bool local_43 = {};
    float formatMag = 1.0;
    metal::float2 halationRadius = {};
    bool local_44 = {};
    float scatterAcc = 0.0;
    int i_1 = 0;
    metal::float3 c_1 = {};
    bool local_45 = {};
    float editSharpening = {};
    float editNoiseReduction = {};
    int editGrainMode = {};
    bool local_46 = {};
    bool local_47 = {};
    bool local_48 = {};
    float formatMag_1 = 1.0;
    bool local_49 = {};
    bool local_50 = {};
    float y_l = {};
    float y_r = {};
    float y_t = {};
    float y_b = {};
    float y_tl = {};
    float y_tr = {};
    float y_bl = {};
    float y_br = {};
    bool local_51 = {};
    bool local_52 = {};
    float gy_l = {};
    float gy_r = {};
    float gy_t = {};
    float gy_b = {};
    float gy_tl = {};
    float gy_tr = {};
    float gy_bl = {};
    float gy_br = {};
    float contrastGain = {};
    metal::float3 srgbLinearOut = {};
    bool local_53 = {};
    metal::float3 finalColor = {};
    bool local_54 = {};
    bool local_55 = {};
    bool local_56 = {};
    bool local_57 = {};
    bool local_58 = {};
    bool local_59 = {};
    bool local_60 = {};
    bool local_61 = {};
    bool local_62 = {};
    bool local_63 = {};
    bool local_64 = {};
    bool local_65 = {};
    bool local_66 = {};
    bool local_67 = {};
    bool local_68 = {};
    bool local_69 = {};
    bool local_70 = {};
    bool local_71 = {};
    bool local_72 = {};
    ShaderUniforms _e3 = uniforms_2;
    GeometryCoordinates _e4 = transformGeometryChannels(in.texCoord, _e3);
    metal::float2 uv_2 = _e4.uv;
    if (!((_e4.uv.x < 0.0))) {
        local = _e4.uv.x > 1.0;
    } else {
        local = true;
    }
    bool _e16 = local;
    if (!(_e16)) {
        local_1 = _e4.uv.y < 0.0;
    } else {
        local_1 = true;
    }
    bool _e24 = local_1;
    if (!(_e24)) {
        local_2 = _e4.uv.y > 1.0;
    } else {
        local_2 = true;
    }
    bool _e32 = local_2;
    if (_e32) {
        return fragmentShaderOutput { metal::float4(0.08, 0.08, 0.08, 1.0) };
    }
    int _e41 = uniforms_2.tcaCorrectionEnabled;
    if (_e41 != 0) {
        int _e48 = uniforms_2.hasTca;
        local_3 = _e48 != 0;
    } else {
        local_3 = false;
    }
    bool _e52 = local_3;
    if (_e52) {
        metal::float4 sampleG = u_texture.sample(u_sampler, uv_2);
        metal::float4 sampleR = u_texture.sample(u_sampler, _e4.uvRed);
        metal::float4 sampleB = u_texture.sample(u_sampler, _e4.uvBlue);
        sampledColor = metal::float4(sampleR.x, sampleG.y, sampleB.z, sampleG.w);
    } else {
        metal::float4 _e71 = u_texture.sample(u_sampler, uv_2);
        sampledColor = _e71;
    }
    int _e74 = uniforms_2.isIntermediate;
    if (_e74 == 1) {
        metal::float4 _e77 = sampledColor;
        return fragmentShaderOutput { _e77 };
    }
    float _e80 = uniforms_2.isOriginal;
    if (_e80 > 0.5) {
        int _e87 = uniforms_2.isLinearRaw;
        local_4 = _e87 == 0;
    } else {
        local_4 = false;
    }
    bool _e91 = local_4;
    if (_e91) {
        metal::float4 _e92 = sampledColor;
        return fragmentShaderOutput { _e92 };
    }
    float _e95 = uniforms_2.exposure;
    if (metal::abs(_e95) < 0.001) {
        float _e103 = uniforms_2.temperature;
        local_5 = metal::abs(_e103 - 5500.0) < 1.0;
    } else {
        local_5 = false;
    }
    bool _e110 = local_5;
    if (_e110) {
        float _e115 = uniforms_2.tint;
        local_6 = metal::abs(_e115) < 0.001;
    } else {
        local_6 = false;
    }
    bool _e120 = local_6;
    if (_e120) {
        float _e125 = uniforms_2.contrast;
        local_7 = metal::abs(_e125) < 0.001;
    } else {
        local_7 = false;
    }
    bool _e130 = local_7;
    if (_e130) {
        float _e135 = uniforms_2.highlights;
        local_8 = metal::abs(_e135) < 0.001;
    } else {
        local_8 = false;
    }
    bool _e140 = local_8;
    if (_e140) {
        float _e145 = uniforms_2.shadows;
        local_9 = metal::abs(_e145) < 0.001;
    } else {
        local_9 = false;
    }
    bool _e150 = local_9;
    if (_e150) {
        float _e155 = uniforms_2.whites;
        local_10 = metal::abs(_e155) < 0.001;
    } else {
        local_10 = false;
    }
    bool _e160 = local_10;
    if (_e160) {
        float _e165 = uniforms_2.blacks;
        local_11 = metal::abs(_e165) < 0.001;
    } else {
        local_11 = false;
    }
    bool _e170 = local_11;
    if (_e170) {
        float _e175 = uniforms_2.vibrance;
        local_12 = metal::abs(_e175) < 0.001;
    } else {
        local_12 = false;
    }
    bool _e180 = local_12;
    if (_e180) {
        float _e185 = uniforms_2.saturation;
        local_13 = metal::abs(_e185) < 0.001;
    } else {
        local_13 = false;
    }
    bool _e190 = local_13;
    if (_e190) {
        float _e195 = uniforms_2.deepBlue;
        local_14 = metal::abs(_e195) < 0.001;
    } else {
        local_14 = false;
    }
    bool _e200 = local_14;
    if (_e200) {
        float _e205 = uniforms_2.foliage;
        local_15 = metal::abs(_e205) < 0.001;
    } else {
        local_15 = false;
    }
    bool _e210 = local_15;
    if (_e210) {
        float _e215 = uniforms_2.splitToningShadowSat;
        local_16 = metal::abs(_e215) < 0.001;
    } else {
        local_16 = false;
    }
    bool _e220 = local_16;
    if (_e220) {
        float _e225 = uniforms_2.splitToningHighlightSat;
        local_17 = metal::abs(_e225) < 0.001;
    } else {
        local_17 = false;
    }
    bool _e230 = local_17;
    if (_e230) {
        int _e235 = uniforms_2.lutEnabled;
        local_18 = _e235 == 0;
    } else {
        local_18 = false;
    }
    bool _e239 = local_18;
    if (_e239) {
        int _e244 = uniforms_2.hasCurves;
        local_19 = _e244 == 0;
    } else {
        local_19 = false;
    }
    bool _e248 = local_19;
    if (_e248) {
        float _e253 = uniforms_2.sharpeningAmount;
        local_20 = _e253 == 0.0;
    } else {
        local_20 = false;
    }
    bool _e257 = local_20;
    if (_e257) {
        float _e262 = uniforms_2.noiseReduction;
        local_21 = _e262 == 0.0;
    } else {
        local_21 = false;
    }
    bool _e266 = local_21;
    if (_e266) {
        float _e271 = uniforms_2.defringeAmount;
        local_22 = _e271 == 0.0;
    } else {
        local_22 = false;
    }
    bool _e275 = local_22;
    if (_e275) {
        int _e280 = uniforms_2.emulsionArchetype;
        local_23 = _e280 == 0;
    } else {
        local_23 = false;
    }
    bool _e284 = local_23;
    if (_e284) {
        int _e289 = uniforms_2.halationMode;
        local_24 = _e289 == 0;
    } else {
        local_24 = false;
    }
    bool _e293 = local_24;
    if (_e293) {
        int _e298 = uniforms_2.emulsionGrainMode;
        local_25 = _e298 == 0;
    } else {
        local_25 = false;
    }
    bool _e302 = local_25;
    if (_e302) {
        int _e307 = uniforms_2.printMediaMode;
        local_26 = _e307 == 0;
    } else {
        local_26 = false;
    }
    bool _e311 = local_26;
    if (_e311) {
        int _e316 = uniforms_2.vignettingCorrectionEnabled;
        if (!((_e316 == 0))) {
            int _e324 = uniforms_2.hasVignetting;
            local_28 = _e324 == 0;
        } else {
            local_28 = true;
        }
        bool _e328 = local_28;
        local_27 = _e328;
    } else {
        local_27 = false;
    }
    bool isNeutralEdits = local_27;
    int _e333 = uniforms_2.isLinearRaw;
    if (_e333 == 0) {
        local_29 = isNeutralEdits;
    } else {
        local_29 = false;
    }
    bool _e339 = local_29;
    if (_e339) {
        int _e344 = uniforms_2.hasGainMap;
        local_30 = _e344 == 0;
    } else {
        local_30 = false;
    }
    bool _e348 = local_30;
    if (_e348) {
        int _e353 = uniforms_2.softProofEnabled;
        local_31 = _e353 == 0;
    } else {
        local_31 = false;
    }
    bool _e357 = local_31;
    if (_e357) {
        int _e362 = uniforms_2.clippingOverlayActive;
        local_32 = _e362 == 0;
    } else {
        local_32 = false;
    }
    bool _e366 = local_32;
    if (_e366) {
        int _e371 = uniforms_2.edrEnabled;
        if (!((_e371 == 0))) {
            float _e379 = uniforms_2.edrHeadroom;
            local_34 = _e379 <= 1.001;
        } else {
            local_34 = true;
        }
        bool _e383 = local_34;
        local_33 = _e383;
    } else {
        local_33 = false;
    }
    bool _e385 = local_33;
    if (_e385) {
        metal::float4 _e386 = sampledColor;
        return fragmentShaderOutput { _e386 };
    }
    float _e389 = uniforms_2.exposure;
    editExposure = _e389;
    float _e393 = uniforms_2.temperature;
    editTemp = _e393;
    float _e397 = uniforms_2.tint;
    editTint = _e397;
    float _e401 = uniforms_2.contrast;
    editContrast = _e401;
    float _e405 = uniforms_2.highlights;
    editHighlights = _e405;
    float _e409 = uniforms_2.shadows;
    editShadows = _e409;
    float _e413 = uniforms_2.whites;
    editWhites = _e413;
    float _e417 = uniforms_2.blacks;
    editBlacks = _e417;
    float _e421 = uniforms_2.vibrance;
    editVibrance = _e421;
    float _e425 = uniforms_2.saturation;
    editSaturation = _e425;
    float _e429 = uniforms_2.deepBlue;
    editDeepBlue = _e429;
    float _e433 = uniforms_2.foliage;
    editFoliage = _e433;
    float _e437 = uniforms_2.splitToningShadowSat;
    editSplitShadowSat = _e437;
    float _e441 = uniforms_2.splitToningHighlightSat;
    editSplitHighlightSat = _e441;
    float _e445 = uniforms_2.isOriginal;
    if (_e445 > 0.5) {
        editExposure = 0.0;
        editTemp = 5500.0;
        editTint = 0.0;
        editContrast = 0.0;
        editHighlights = 0.0;
        editShadows = 0.0;
        editWhites = 0.0;
        editBlacks = 0.0;
        editVibrance = 0.0;
        editSaturation = 0.0;
        editDeepBlue = 0.0;
        editFoliage = 0.0;
        editSplitShadowSat = 0.0;
        editSplitHighlightSat = 0.0;
    }
    int _e465 = uniforms_2.isLinearRaw;
    if (_e465 == 1) {
        metal::float4 _e468 = sampledColor;
        rec2020Color = _e468.xyz;
    } else {
        metal::float4 _e470 = sampledColor;
        metal::float3 _e472 = srgbGammaToLinear3_(_e470.xyz);
        rec2020Color = LINEAR_SRGB_TO_REC2020_ * _e472;
    }
    int _e485 = uniforms_2.isLinearRaw;
    if (_e485 == 1) {
        float _e492 = uniforms_2.asShotTemperature;
        local_35 = _e492 > 1000.0;
    } else {
        local_35 = false;
    }
    bool _e496 = local_35;
    if (_e496) {
        float _e499 = uniforms_2.asShotTemperature;
        baseTemp = _e499;
    }
    int _e504 = uniforms_2.isLinearRaw;
    if (_e504 == 1) {
        float _e509 = uniforms_2.asShotTint;
        baseTint = _e509;
    }
    float _e510 = editTemp;
    float _e511 = baseTemp;
    if (!((metal::abs(_e510 - _e511) >= 1.0))) {
        float _e519 = editTint;
        float _e520 = baseTint;
        local_36 = metal::abs(_e519 - _e520) >= 0.1;
    } else {
        local_36 = true;
    }
    bool _e526 = local_36;
    if (_e526) {
        float _e527 = editTemp;
        float _e528 = baseTemp;
        float tempNorm = metal::clamp(_e527 / _e528, 0.25, 4.0);
        rScale = metal::pow(tempNorm, 0.75);
        bScale = metal::pow(1.0 / tempNorm, 0.75);
        float _e539 = editTint;
        float _e540 = baseTint;
        float tintFactor = (_e539 - _e540) * 0.002;
        gScale = metal::max(1.0 - tintFactor, 0.01);
        float _e548 = rScale;
        rScale = metal::max(_e548 + (tintFactor * 0.5), 0.01);
        float _e554 = bScale;
        bScale = metal::max(_e554 + (tintFactor * 0.5), 0.01);
        float _e562 = rec2020Color.x;
        float _e563 = rScale;
        rec2020Color.x = _e562 * _e563;
        float _e567 = rec2020Color.y;
        float _e568 = gScale;
        rec2020Color.y = _e567 * _e568;
        float _e572 = rec2020Color.z;
        float _e573 = bScale;
        rec2020Color.z = _e572 * _e573;
    }
    int _e577 = uniforms_2.vignettingCorrectionEnabled;
    if (_e577 != 0) {
        int _e584 = uniforms_2.hasVignetting;
        local_37 = _e584 != 0;
    } else {
        local_37 = false;
    }
    bool _e588 = local_37;
    if (_e588) {
        float _e591 = uniforms_2.aspectRatio;
        float A_1 = metal::max(_e591, 0.01);
        float xc_2 = ((_e4.uv.x - 0.5) * 2.0) * A_1;
        float yc = (_e4.uv.y - 0.5) * 2.0;
        float r2_3 = ((xc_2 * xc_2) + (yc * yc)) / ((A_1 * A_1) + 1.0);
        float r4_1 = r2_3 * r2_3;
        float r6_ = r4_1 * r2_3;
        float r8_ = r4_1 * r4_1;
        float _e617 = uniforms_2.vignettingK1_;
        float _e623 = uniforms_2.vignettingK2_;
        float _e628 = uniforms_2.vignettingK3_;
        float _e633 = uniforms_2.vignettingK4_;
        float poly_1 = (((1.0 + (_e617 * r2_3)) + (_e623 * r4_1)) + (_e628 * r6_)) + (_e633 * r8_);
        if (poly_1 < 1.0) {
            vigGain = 1.0 / metal::max(poly_1, 0.05);
        } else {
            vigGain = poly_1;
        }
        metal::float3 _e644 = rec2020Color;
        float _e645 = vigGain;
        rec2020Color = _e644 * _e645;
    }
    float totalExposure = editExposure;
    if (totalExposure != 0.0) {
        exposureGain = metal::pow(2.0, totalExposure);
        metal::float3 _e654 = rec2020Color;
        float _e655 = exposureGain;
        rec2020Color = _e654 * _e655;
    }
    float _e657 = editHighlights;
    if (!((_e657 != 0.0))) {
        float _e663 = editShadows;
        local_38 = _e663 != 0.0;
    } else {
        local_38 = true;
    }
    bool _e667 = local_38;
    if (!(_e667)) {
        float _e671 = editWhites;
        local_39 = _e671 != 0.0;
    } else {
        local_39 = true;
    }
    bool _e675 = local_39;
    if (!(_e675)) {
        float _e679 = editBlacks;
        local_40 = _e679 != 0.0;
    } else {
        local_40 = true;
    }
    bool _e683 = local_40;
    if (_e683) {
        metal::float2 texDim = static_cast<metal::float2>(metal::uint2(u_texture.get_width(), u_texture.get_height()));
        metal::float2 texelSize = metal::float2(1.0) / texDim;
        float maxDim = metal::max(texDim.x, texDim.y);
        float rInner = metal::max(3.0, metal::rint(maxDim * 0.003));
        float rOuter = metal::max(24.0, metal::rint(maxDim * 0.024));
        metal::float2 stepInner = texelSize * rInner;
        metal::float2 stepOuter = texelSize * rOuter;
        metal::float3 _e705 = rec2020Color;
        float y_c_4 = metal::dot(_e705, metal::float3(0.2627, 0.678, 0.0593));
        float _e711 = rScale;
        float _e712 = gScale;
        float _e713 = bScale;
        float _e715 = exposureGain;
        metal::float3 wbExposureScale = metal::float3(_e711, _e712, _e713) * _e715;
        metal::float4 s_l = u_texture.sample(u_sampler, uv_2 + metal::float2(-(stepInner.x), 0.0));
        metal::float4 s_r = u_texture.sample(u_sampler, uv_2 + metal::float2(stepInner.x, 0.0));
        metal::float4 s_t = u_texture.sample(u_sampler, uv_2 + metal::float2(0.0, -(stepInner.y)));
        metal::float4 s_b = u_texture.sample(u_sampler, uv_2 + metal::float2(0.0, stepInner.y));
        metal::float4 s_tl = u_texture.sample(u_sampler, uv_2 + metal::float2(-(stepInner.x), -(stepInner.y)));
        metal::float4 s_tr = u_texture.sample(u_sampler, uv_2 + metal::float2(stepInner.x, -(stepInner.y)));
        metal::float4 s_bl = u_texture.sample(u_sampler, uv_2 + metal::float2(-(stepInner.x), stepInner.y));
        metal::float4 s_br = u_texture.sample(u_sampler, uv_2 + metal::float2(stepInner.x, stepInner.y));
        metal::float4 s_ol = u_texture.sample(u_sampler, uv_2 + metal::float2(-(stepOuter.x), 0.0));
        metal::float4 s_or = u_texture.sample(u_sampler, uv_2 + metal::float2(stepOuter.x, 0.0));
        metal::float4 s_ot = u_texture.sample(u_sampler, uv_2 + metal::float2(0.0, -(stepOuter.y)));
        metal::float4 s_ob = u_texture.sample(u_sampler, uv_2 + metal::float2(0.0, stepOuter.y));
        metal::float4 s_otl = u_texture.sample(u_sampler, uv_2 + metal::float2(-(stepOuter.x), -(stepOuter.y)));
        metal::float4 s_otr = u_texture.sample(u_sampler, uv_2 + metal::float2(stepOuter.x, -(stepOuter.y)));
        metal::float4 s_obl = u_texture.sample(u_sampler, uv_2 + metal::float2(-(stepOuter.x), stepOuter.y));
        metal::float4 s_obr = u_texture.sample(u_sampler, uv_2 + metal::float2(stepOuter.x, stepOuter.y));
        type_19 s_neighbors = type_19 {{s_l, s_r, s_t, s_b, s_tl, s_tr, s_bl, s_br, s_ol, s_or, s_ot, s_ob, s_otl, s_otr, s_obl, s_obr}};
        uint2 loop_bound_5 = uint2(4294967295u);
        bool loop_init_5 = true;
        while(true) {
            if (metal::all(loop_bound_5 == uint2(0u))) { break; }
            loop_bound_5 -= uint2(loop_bound_5.y == 0u, 1u);
            if (!loop_init_5) {
                int _e891 = i;
                i = as_type<int>(as_type<uint>(_e891) + as_type<uint>(1));
            }
            loop_init_5 = false;
            int _e862 = i;
            if (_e862 < 16) {
            } else {
                break;
            }
            {
                c = metal::float3 {};
                int _e869 = uniforms_2.isLinearRaw;
                if (_e869 == 1) {
                    int _e872 = i;
                    c = s_neighbors.inner[_e872].xyz;
                } else {
                    int _e875 = i;
                    metal::float3 _e878 = srgbGammaToLinear3_(s_neighbors.inner[_e875].xyz);
                    c = LINEAR_SRGB_TO_REC2020_ * _e878;
                }
                metal::float3 _e881 = c;
                c = _e881 * wbExposureScale;
                int _e883 = i;
                metal::float3 _e885 = c;
                y_neighbors.inner[_e883] = metal::dot(_e885, metal::float3(0.2627, 0.678, 0.0593));
            }
        }
        metal::float3 _e894 = rec2020Color;
        type_11 _e895 = y_neighbors;
        float _e896 = editHighlights;
        float _e897 = editShadows;
        float _e898 = editWhites;
        float _e899 = editBlacks;
        metal::float3 _e900 = applyBilateralToneRecovery(_e894, y_c_4, _e895, _e896, _e897, _e898, _e899);
        rec2020Color = _e900;
    }
    float _e903 = uniforms_2.isOriginal;
    if (_e903 < 0.5) {
        int _e910 = uniforms_2.emulsionArchetype;
        local_41 = _e910 != 0;
    } else {
        local_41 = false;
    }
    bool _e914 = local_41;
    if (_e914) {
        metal::float3 _e915 = rec2020Color;
        int _e918 = uniforms_2.emulsionArchetype;
        float _e921 = uniforms_2.emulsionExposure;
        int _e924 = uniforms_2.enlargerFilterMode;
        metal::float3 _e925 = applyRecordingEmulsion(_e915, _e918, _e921, _e924);
        rec2020Color = _e925;
    }
    float _e928 = uniforms_2.isOriginal;
    if (_e928 < 0.5) {
        int _e935 = uniforms_2.halationMode;
        local_42 = _e935 > 0;
    } else {
        local_42 = false;
    }
    bool _e939 = local_42;
    if (_e939) {
        int _e944 = uniforms_2.emulsionArchetype;
        local_43 = _e944 != 7;
    } else {
        local_43 = false;
    }
    bool _e948 = local_43;
    if (_e948) {
        int _e953 = uniforms_2.emulsionFormat;
        if (_e953 == 1) {
            formatMag = 0.48;
        } else {
            int _e959 = uniforms_2.emulsionFormat;
            if (_e959 == 2) {
                formatMag = 0.28;
            } else {
                int _e965 = uniforms_2.emulsionFormat;
                if (_e965 == 3) {
                    formatMag = 7.3;
                } else {
                    int _e971 = uniforms_2.emulsionFormat;
                    if (_e971 == 4) {
                        formatMag = 3.4;
                    }
                }
            }
        }
        float _e977 = uniforms_2.aspectRatio;
        float aspect = metal::max(_e977, 0.01);
        int _e983 = uniforms_2.rotation;
        if (!((_e983 == 90))) {
            int _e991 = uniforms_2.rotation;
            local_44 = _e991 == 270;
        } else {
            local_44 = true;
        }
        bool _e995 = local_44;
        if (_e995) {
            float _e998 = formatMag;
            float _e1000 = formatMag;
            halationRadius = metal::float2((0.012 * aspect) * _e998, 0.012 * _e1000);
        } else {
            float _e1006 = formatMag;
            float _e1008 = formatMag;
            halationRadius = metal::float2((0.012 / aspect) * _e1006, 0.012 * _e1008);
        }
        float _e1012 = rScale;
        float _e1013 = gScale;
        float _e1014 = bScale;
        float _e1016 = exposureGain;
        metal::float3 wbExposure = metal::float3(_e1012, _e1013, _e1014) * _e1016;
        float _e1020 = ign(in.position.xy);
        float jitter = _e1020 * 6.2831855;
        float cosJ = metal::cos(jitter);
        float sinJ = metal::sin(jitter);
        metal::float2x2 rot_1 = metal::float2x2(metal::float2(cosJ, sinJ), metal::float2(-(sinJ), cosJ));
        uint2 loop_bound_6 = uint2(4294967295u);
        bool loop_init_6 = true;
        while(true) {
            if (metal::all(loop_bound_6 == uint2(0u))) { break; }
            loop_bound_6 -= uint2(loop_bound_6.y == 0u, 1u);
            if (!loop_init_6) {
                int _e1080 = i_1;
                i_1 = as_type<int>(as_type<uint>(_e1080) + as_type<uint>(1));
            }
            loop_init_6 = false;
            int _e1033 = i_1;
            if (_e1033 < 16) {
            } else {
                break;
            }
            {
                int _e1037 = i_1;
                metal::float2 _e1040 = halationRadius;
                metal::float2 rotatedOffset = (rot_1 * FERMAT_DISK.inner[_e1037]) * _e1040;
                metal::float4 s_4 = u_texture.sample(u_sampler, uv_2 + rotatedOffset);
                c_1 = metal::float3 {};
                int _e1050 = uniforms_2.isLinearRaw;
                if (_e1050 == 1) {
                    c_1 = s_4.xyz;
                } else {
                    metal::float3 _e1055 = srgbGammaToLinear3_(s_4.xyz);
                    c_1 = LINEAR_SRGB_TO_REC2020_ * _e1055;
                }
                metal::float3 _e1058 = c_1;
                c_1 = _e1058 * wbExposure;
                metal::float3 _e1060 = c_1;
                float y_tap = metal::dot(_e1060, metal::float3(0.2627, 0.678, 0.0593));
                if (y_tap > 0.55) {
                    float diff = y_tap - 0.55;
                    float excess = (diff * diff) / (0.25 + diff);
                    float _e1074 = scatterAcc;
                    int _e1076 = i_1;
                    scatterAcc = _e1074 + (excess * FERMAT_WEIGHTS.inner[_e1076]);
                }
            }
        }
        float _e1083 = scatterAcc;
        float halo = _e1083 / 3.6187;
        if (halo > 0.00001) {
            int _e1090 = uniforms_2.halationMode;
            if (_e1090 == 1) {
                metal::float3 _e1093 = rec2020Color;
                rec2020Color = _e1093 + metal::float3(halo * 0.35);
            } else {
                int _e1100 = uniforms_2.halationMode;
                if (_e1100 == 2) {
                    metal::float3 _e1103 = rec2020Color;
                    rec2020Color = _e1103 + metal::float3(halo * 0.5, halo * 0.12, halo * 0.02);
                }
            }
        }
    }
    int _e1114 = uniforms_2.hasCurves;
    if (_e1114 != 0) {
        float _e1121 = uniforms_2.isOriginal;
        local_45 = _e1121 < 0.5;
    } else {
        local_45 = false;
    }
    bool _e1125 = local_45;
    if (_e1125) {
        int _e1128 = uniforms_2.hasMasterCurve;
        if (_e1128 != 0) {
            metal::float3 _e1131 = rec2020Color;
            metal::float3 cm = ((metal::clamp(_e1131, metal::float3(0.0), metal::float3(1.0)) * 255.0) + metal::float3(0.5)) / metal::float3(256.0);
            metal::float4 _e1148 = u_curve_master_lut.sample(u_curve_sampler, cm.x);
            metal::float4 _e1153 = u_curve_master_lut.sample(u_curve_sampler, cm.y);
            metal::float4 _e1158 = u_curve_master_lut.sample(u_curve_sampler, cm.z);
            rec2020Color = metal::float3(_e1148.x, _e1153.x, _e1158.x);
        }
        int _e1163 = uniforms_2.hasRgbCurves;
        if (_e1163 != 0) {
            metal::float3 _e1166 = rec2020Color;
            metal::float3 crgb = ((metal::clamp(_e1166, metal::float3(0.0), metal::float3(1.0)) * 255.0) + metal::float3(0.5)) / metal::float3(256.0);
            metal::float4 _e1183 = u_curve_rgb_lut.sample(u_curve_sampler, crgb.x);
            metal::float4 _e1188 = u_curve_rgb_lut.sample(u_curve_sampler, crgb.y);
            metal::float4 _e1193 = u_curve_rgb_lut.sample(u_curve_sampler, crgb.z);
            rec2020Color = metal::float3(_e1183.x, _e1188.y, _e1193.z);
        }
    }
    metal::float3 _e1196 = rec2020Color;
    float _e1197 = editVibrance;
    float _e1198 = editSaturation;
    float _e1199 = editDeepBlue;
    float _e1200 = editFoliage;
    metal::float3 _e1201 = applyColorAdjustments(_e1196, _e1197, _e1198, _e1199, _e1200);
    rec2020Color = _e1201;
    metal::float3 _e1202 = rec2020Color;
    float _e1205 = uniforms_2.splitToningShadowHue;
    float _e1206 = editSplitShadowSat;
    float _e1209 = uniforms_2.splitToningHighlightHue;
    float _e1210 = editSplitHighlightSat;
    float _e1213 = uniforms_2.splitToningBalance;
    metal::float3 _e1214 = applySplitToning(_e1202, _e1205, _e1206, _e1209, _e1210, _e1213);
    rec2020Color = _e1214;
    float _e1217 = uniforms_2.sharpeningAmount;
    editSharpening = _e1217;
    float _e1221 = uniforms_2.noiseReduction;
    editNoiseReduction = _e1221;
    int _e1225 = uniforms_2.emulsionGrainMode;
    editGrainMode = _e1225;
    float _e1229 = uniforms_2.isOriginal;
    if (_e1229 > 0.5) {
        editSharpening = 0.0;
        editNoiseReduction = 0.0;
        editGrainMode = 0;
    }
    float _e1235 = editSharpening;
    if (!((_e1235 > 0.0))) {
        float _e1241 = editNoiseReduction;
        local_46 = _e1241 > 0.0;
    } else {
        local_46 = true;
    }
    bool _e1245 = local_46;
    if (!(_e1245)) {
        int _e1249 = editGrainMode;
        local_47 = _e1249 != 0;
    } else {
        local_47 = true;
    }
    bool _e1253 = local_47;
    if (!(_e1253)) {
        float _e1259 = uniforms_2.defringeAmount;
        local_48 = _e1259 > 0.0;
    } else {
        local_48 = true;
    }
    bool _e1263 = local_48;
    if (_e1263) {
        int _e1268 = uniforms_2.emulsionFormat;
        if (_e1268 == 1) {
            formatMag_1 = 0.48;
        } else {
            int _e1274 = uniforms_2.emulsionFormat;
            if (_e1274 == 2) {
                formatMag_1 = 0.28;
            } else {
                int _e1280 = uniforms_2.emulsionFormat;
                if (_e1280 == 3) {
                    formatMag_1 = 7.3;
                } else {
                    int _e1286 = uniforms_2.emulsionFormat;
                    if (_e1286 == 4) {
                        formatMag_1 = 3.4;
                    }
                }
            }
        }
        metal::float2 texSize = static_cast<metal::float2>(metal::uint2(u_texture.get_width(), u_texture.get_height()));
        metal::float2 grainOffset = metal::float2(1.0) / texSize;
        metal::float2 pixelCoord = uv_2 * texSize;
        metal::float3 _e1297 = rec2020Color;
        float y_c_5 = metal::dot(_e1297, metal::float3(0.2627, 0.678, 0.0593));
        float _e1303 = rScale;
        float _e1304 = gScale;
        float _e1305 = bScale;
        float _e1307 = exposureGain;
        metal::float3 wbExposureScale_1 = metal::float3(_e1303, _e1304, _e1305) * _e1307;
        float _e1309 = editSharpening;
        if (!((_e1309 > 0.0))) {
            float _e1315 = editNoiseReduction;
            local_49 = _e1315 > 0.0;
        } else {
            local_49 = true;
        }
        bool _e1319 = local_49;
        if (!(_e1319)) {
            float _e1325 = uniforms_2.defringeAmount;
            local_50 = _e1325 > 0.0;
        } else {
            local_50 = true;
        }
        bool _e1329 = local_50;
        if (_e1329) {
            float _e1332 = uniforms_2.sharpeningRadius;
            float _e1335 = uniforms_2.baselineSharpness;
            float effectiveRadius = metal::max(_e1332 * _e1335, 0.5);
            metal::float2 sharpenOffset = grainOffset * effectiveRadius;
            metal::float4 leftSample = u_texture.sample(u_sampler, uv_2 - metal::float2(sharpenOffset.x, 0.0));
            metal::float4 rightSample = u_texture.sample(u_sampler, uv_2 + metal::float2(sharpenOffset.x, 0.0));
            metal::float4 topSample = u_texture.sample(u_sampler, uv_2 - metal::float2(0.0, sharpenOffset.y));
            metal::float4 bottomSample = u_texture.sample(u_sampler, uv_2 + metal::float2(0.0, sharpenOffset.y));
            metal::float4 tlSample = u_texture.sample(u_sampler, uv_2 - sharpenOffset);
            metal::float4 trSample = u_texture.sample(u_sampler, uv_2 + metal::float2(sharpenOffset.x, -(sharpenOffset.y)));
            metal::float4 blSample = u_texture.sample(u_sampler, uv_2 + metal::float2(-(sharpenOffset.x), sharpenOffset.y));
            metal::float4 brSample = u_texture.sample(u_sampler, uv_2 + sharpenOffset);
            int _e1402 = uniforms_2.isLinearRaw;
            if (_e1402 == 0) {
                metal::float3 _e1407 = srgbGammaToLinear3_(leftSample.xyz);
                y_l = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1407, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1416 = srgbGammaToLinear3_(rightSample.xyz);
                y_r = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1416, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1425 = srgbGammaToLinear3_(topSample.xyz);
                y_t = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1425, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1434 = srgbGammaToLinear3_(bottomSample.xyz);
                y_b = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1434, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1443 = srgbGammaToLinear3_(tlSample.xyz);
                y_tl = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1443, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1452 = srgbGammaToLinear3_(trSample.xyz);
                y_tr = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1452, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1461 = srgbGammaToLinear3_(blSample.xyz);
                y_bl = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1461, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1470 = srgbGammaToLinear3_(brSample.xyz);
                y_br = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1470, metal::float3(0.2627, 0.678, 0.0593));
            } else {
                y_l = metal::dot(leftSample.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                y_r = metal::dot(rightSample.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                y_t = metal::dot(topSample.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                y_b = metal::dot(bottomSample.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                y_tl = metal::dot(tlSample.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                y_tr = metal::dot(trSample.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                y_bl = metal::dot(blSample.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                y_br = metal::dot(brSample.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
            }
            float _e1533 = y_l;
            float _e1534 = y_r;
            float _e1536 = y_t;
            float _e1537 = y_b;
            float _e1540 = y_tl;
            float _e1541 = y_tr;
            float _e1543 = y_bl;
            float _e1544 = y_br;
            float y_max_neighbor_1 = metal::max(metal::max(metal::max(_e1533, _e1534), metal::max(_e1536, _e1537)), metal::max(metal::max(_e1540, _e1541), metal::max(_e1543, _e1544)));
            float _e1550 = uniforms_2.defringeAmount;
            if (_e1550 > 0.0) {
                float _e1557 = uniforms_2.isOriginal;
                local_51 = _e1557 < 0.5;
            } else {
                local_51 = false;
            }
            bool _e1561 = local_51;
            if (_e1561) {
                metal::float3 _e1562 = rec2020Color;
                float _e1565 = uniforms_2.defringeAmount;
                metal::float3 _e1566 = applyDefringe(_e1562, y_c_5, y_max_neighbor_1, _e1565);
                rec2020Color = _e1566;
            }
            float _e1567 = editSharpening;
            if (!((_e1567 > 0.0))) {
                float _e1573 = editNoiseReduction;
                local_52 = _e1573 > 0.0;
            } else {
                local_52 = true;
            }
            bool _e1577 = local_52;
            if (_e1577) {
                metal::float3 _e1578 = rec2020Color;
                float _e1579 = y_l;
                float _e1580 = y_r;
                float _e1581 = y_t;
                float _e1582 = y_b;
                float _e1583 = y_tl;
                float _e1584 = y_tr;
                float _e1585 = y_bl;
                float _e1586 = y_br;
                float _e1587 = editSharpening;
                float _e1590 = uniforms_2.sharpeningMasking;
                float _e1591 = editNoiseReduction;
                metal::float3 _e1592 = applyDetailAndSharpening(_e1578, y_c_5, _e1579, _e1580, _e1581, _e1582, _e1583, _e1584, _e1585, _e1586, _e1587, _e1590, _e1591);
                rec2020Color = _e1592;
            }
        }
        int _e1593 = editGrainMode;
        if (_e1593 != 0) {
            metal::float4 leftSample_1 = u_texture.sample(u_sampler, uv_2 - metal::float2(grainOffset.x, 0.0));
            metal::float4 rightSample_1 = u_texture.sample(u_sampler, uv_2 + metal::float2(grainOffset.x, 0.0));
            metal::float4 topSample_1 = u_texture.sample(u_sampler, uv_2 - metal::float2(0.0, grainOffset.y));
            metal::float4 bottomSample_1 = u_texture.sample(u_sampler, uv_2 + metal::float2(0.0, grainOffset.y));
            metal::float4 tlSample_1 = u_texture.sample(u_sampler, uv_2 - grainOffset);
            metal::float4 trSample_1 = u_texture.sample(u_sampler, uv_2 + metal::float2(grainOffset.x, -(grainOffset.y)));
            metal::float4 blSample_1 = u_texture.sample(u_sampler, uv_2 + metal::float2(-(grainOffset.x), grainOffset.y));
            metal::float4 brSample_1 = u_texture.sample(u_sampler, uv_2 + grainOffset);
            int _e1658 = uniforms_2.isLinearRaw;
            if (_e1658 == 0) {
                metal::float3 _e1663 = srgbGammaToLinear3_(leftSample_1.xyz);
                gy_l = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1663, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1672 = srgbGammaToLinear3_(rightSample_1.xyz);
                gy_r = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1672, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1681 = srgbGammaToLinear3_(topSample_1.xyz);
                gy_t = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1681, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1690 = srgbGammaToLinear3_(bottomSample_1.xyz);
                gy_b = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1690, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1699 = srgbGammaToLinear3_(tlSample_1.xyz);
                gy_tl = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1699, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1708 = srgbGammaToLinear3_(trSample_1.xyz);
                gy_tr = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1708, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1717 = srgbGammaToLinear3_(blSample_1.xyz);
                gy_bl = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1717, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e1726 = srgbGammaToLinear3_(brSample_1.xyz);
                gy_br = metal::dot(LINEAR_SRGB_TO_REC2020_ * _e1726, metal::float3(0.2627, 0.678, 0.0593));
            } else {
                gy_l = metal::dot(leftSample_1.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                gy_r = metal::dot(rightSample_1.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                gy_t = metal::dot(topSample_1.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                gy_b = metal::dot(bottomSample_1.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                gy_tl = metal::dot(tlSample_1.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                gy_tr = metal::dot(trSample_1.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                gy_bl = metal::dot(blSample_1.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
                gy_br = metal::dot(brSample_1.xyz * wbExposureScale_1, metal::float3(0.2627, 0.678, 0.0593));
            }
            float _e1789 = formatMag_1;
            float s_format = metal::sqrt(metal::max(_e1789, 0.1));
            float _e1795 = uniforms_2.grainSize;
            float clusterSize = metal::clamp(_e1795 * s_format, 0.5, 3.5);
            float _e1802 = uniforms_2.grainAmount;
            float _e1803 = formatMag_1;
            float effectiveAmount = _e1802 * metal::pow(metal::max(_e1803, 0.1), 0.25);
            metal::float3 _e1809 = rec2020Color;
            float _e1810 = gy_l;
            float _e1811 = gy_r;
            float _e1812 = gy_t;
            float _e1813 = gy_b;
            float _e1814 = gy_tl;
            float _e1815 = gy_tr;
            float _e1816 = gy_bl;
            float _e1817 = gy_br;
            int _e1818 = editGrainMode;
            int _e1821 = uniforms_2.emulsionArchetype;
            metal::float3 _e1822 = applyStochasticEmulsionGrain(_e1809, y_c_5, _e1810, _e1811, _e1812, _e1813, _e1814, _e1815, _e1816, _e1817, pixelCoord, _e1818, clusterSize, effectiveAmount, _e1821);
            rec2020Color = _e1822;
        }
    }
    float _e1823 = editContrast;
    contrastGain = 1.0 + (_e1823 / 100.0);
    float _e1829 = editContrast;
    if (_e1829 < 0.0) {
        float _e1832 = editContrast;
        contrastGain = 1.0 + ((_e1832 / 100.0) * 0.6);
    }
    int _e1842 = uniforms_2.isLinearRaw;
    if (_e1842 == 0) {
        metal::float3 _e1846 = rec2020Color;
        metal::float3 srgb = metal::max(REC2020_TO_LINEAR_SRGB * _e1846, metal::float3(0.0));
        float _e1851 = contrastGain;
        if (metal::abs(_e1851 - 1.0) > 0.001) {
            float _e1860 = contrastGain;
            srgbLinearOut = metal::clamp(((srgb - metal::float3(0.18)) * _e1860) + metal::float3(0.18), metal::float3(0.0), metal::float3(1.0));
        } else {
            srgbLinearOut = metal::clamp(srgb, metal::float3(0.0), metal::float3(1.0));
        }
    } else {
        metal::float3 _e1875 = rec2020Color;
        float _e1876 = contrastGain;
        metal::float3 _e1877 = agxToneMapVivid(_e1875, _e1876);
        srgbLinearOut = _e1877;
    }
    float _e1880 = uniforms_2.isOriginal;
    if (_e1880 < 0.5) {
        int _e1887 = uniforms_2.printMediaMode;
        local_53 = _e1887 != 0;
    } else {
        local_53 = false;
    }
    bool _e1891 = local_53;
    if (_e1891) {
        metal::float3 _e1892 = srgbLinearOut;
        int _e1895 = uniforms_2.printMediaMode;
        int _e1898 = uniforms_2.enlargerFilterMode;
        float _e1901 = uniforms_2.printPaperGrade;
        float _e1904 = uniforms_2.printProcessDepth;
        metal::float3 _e1905 = applyPrintMedia(_e1892, _e1895, _e1898, _e1901, _e1904);
        srgbLinearOut = _e1905;
    }
    metal::float3 _e1906 = srgbLinearOut;
    finalColor = _e1906;
    int _e1910 = uniforms_2.lutEnabled;
    if (_e1910 != 0) {
        float _e1917 = uniforms_2.lutIntensity;
        local_54 = _e1917 > 0.0;
    } else {
        local_54 = false;
    }
    bool _e1921 = local_54;
    if (_e1921) {
        float _e1926 = uniforms_2.isOriginal;
        local_55 = _e1926 < 0.5;
    } else {
        local_55 = false;
    }
    bool _e1930 = local_55;
    if (_e1930) {
        float _e1933 = uniforms_2.lutSize;
        float size = metal::max(_e1933, 2.0);
        metal::float3 _e1936 = finalColor;
        metal::float3 lutCoord = ((_e1936 * (size - 1.0)) + metal::float3(0.5)) / metal::float3(size);
        metal::float4 _e1947 = u_lut_3d.sample(u_lut_sampler, lutCoord);
        metal::float3 lutSample = _e1947.xyz;
        metal::float3 _e1949 = finalColor;
        float _e1952 = uniforms_2.lutIntensity;
        finalColor = metal::mix(_e1949, lutSample, metal::clamp(_e1952, 0.0, 1.0));
    }
    int _e1959 = uniforms_2.softProofEnabled;
    if (_e1959 != 0) {
        float _e1966 = uniforms_2.isOriginal;
        local_56 = _e1966 < 0.5;
    } else {
        local_56 = false;
    }
    bool _e1970 = local_56;
    if (_e1970) {
        metal::float3 _e1972 = finalColor;
        metal::float3 proofCoord = ((metal::clamp(_e1972, metal::float3(0.0), metal::float3(1.0)) * (33.0 - 1.0)) + metal::float3(0.5)) / metal::float3(33.0);
        metal::float4 proofSample = u_proof_lut.sample(u_proof_sampler, proofCoord);
        int _e1991 = uniforms_2.gamutWarningEnabled;
        if (_e1991 != 0) {
            local_57 = proofSample.w < 0.5;
        } else {
            local_57 = false;
        }
        bool _e2000 = local_57;
        if (_e2000) {
            float zebra = metal::fract((in.position.x + in.position.y) / 12.0);
            if (zebra < 0.5) {
                finalColor = metal::float3(0.0, 0.9, 1.0);
            } else {
                finalColor = metal::float3(0.0, 0.35, 0.5);
            }
        } else {
            finalColor = proofSample.xyz;
        }
    }
    int _e2022 = uniforms_2.edrEnabled;
    if (_e2022 != 0) {
        float _e2029 = uniforms_2.edrHeadroom;
        local_58 = _e2029 > 1.001;
    } else {
        local_58 = false;
    }
    bool _e2033 = local_58;
    if (_e2033) {
        float _e2036 = uniforms_2.edrHeadroom;
        float headroom = metal::clamp(_e2036, 1.0, 4.0);
        int _e2042 = uniforms_2.hasGainMap;
        if (_e2042 != 0) {
            metal::float4 _e2047 = u_gain_map.sample(u_gain_map_sampler, uv_2);
            float g_1 = _e2047.x;
            float _e2051 = uniforms_2.gainMapMin;
            float _e2054 = uniforms_2.gainMapMax;
            float _e2057 = uniforms_2.gainMapMin;
            float gainLog2_ = _e2051 + (g_1 * (_e2054 - _e2057));
            float _e2063 = uniforms_2.gainMapGamma;
            float gamma_1 = metal::max(_e2063, 0.01);
            float gainFactor = metal::pow(2.0, gainLog2_ / gamma_1);
            float _e2071 = uniforms_2.gainMapCapacityMax;
            float maxCap = metal::max(_e2071, 1.01);
            float weight = metal::clamp((headroom - 1.0) / (maxCap - 1.0), 0.0, 1.0);
            float effectiveGain = 1.0 + ((gainFactor - 1.0) * weight);
            metal::float3 _e2087 = finalColor;
            finalColor = _e2087 * effectiveGain;
        } else {
            int _e2091 = uniforms_2.isLinearRaw;
            if (_e2091 == 1) {
                metal::float3 _e2094 = rec2020Color;
                float sceneLum = metal::dot(_e2094, metal::float3(0.2627, 0.678, 0.0593));
                metal::float3 _e2100 = finalColor;
                float outLum = metal::dot(_e2100, metal::float3(0.2126, 0.7152, 0.0722));
                float highlightFactor = metal::smoothstep(0.85, 1.0, metal::max(outLum, metal::clamp(sceneLum - 0.15, 0.0, 1.0)));
                if (highlightFactor > 0.0) {
                    float edrBoost = 1.0 + ((headroom - 1.0) * metal::pow(highlightFactor, 1.5));
                    metal::float3 _e2124 = finalColor;
                    finalColor = _e2124 * edrBoost;
                }
            }
        }
        float _e2127 = finalColor.x;
        float _e2129 = finalColor.y;
        float _e2131 = finalColor.z;
        float peakC = metal::max(_e2127, metal::max(_e2129, _e2131));
        if (peakC > headroom) {
            float excess_1 = (peakC - headroom) / peakC;
            metal::float3 _e2137 = finalColor;
            finalColor = metal::mix(_e2137 * (headroom / peakC), metal::float3(headroom), metal::clamp(excess_1 * 1.5, 0.0, 1.0));
        } else {
            if (peakC > 1.0) {
                float desatThreshold = 1.0 + ((headroom - 1.0) * 0.8);
                if (peakC > desatThreshold) {
                    float t_1 = (peakC - desatThreshold) / metal::max(headroom - desatThreshold, 0.0001);
                    metal::float3 _e2161 = finalColor;
                    finalColor = metal::mix(_e2161, metal::float3(peakC), metal::clamp(t_1 * 0.4, 0.0, 0.4));
                }
            }
        }
        metal::float3 _e2170 = finalColor;
        finalColor = metal::max(LINEAR_SRGB_TO_DISPLAY_P3_ * _e2170, metal::float3(0.0));
        int _e2177 = uniforms_2.clippingOverlayActive;
        if (_e2177 != 0) {
            float _e2184 = uniforms_2.isOriginal;
            local_59 = _e2184 < 0.5;
        } else {
            local_59 = false;
        }
        bool _e2188 = local_59;
        if (_e2188) {
            int _e2191 = uniforms_2.isLinearRaw;
            if (_e2191 == 1) {
                float _e2197 = sampledColor.x;
                if (!((_e2197 >= 1.0))) {
                    float _e2204 = sampledColor.y;
                    local_61 = _e2204 >= 1.0;
                } else {
                    local_61 = true;
                }
                bool _e2208 = local_61;
                if (!(_e2208)) {
                    float _e2213 = sampledColor.z;
                    local_62 = _e2213 >= 1.0;
                } else {
                    local_62 = true;
                }
                bool _e2217 = local_62;
                local_60 = _e2217;
            } else {
                local_60 = false;
            }
            bool _e2219 = local_60;
            if (!(_e2219)) {
                float _e2224 = finalColor.x;
                float _e2226 = finalColor.y;
                float _e2228 = finalColor.z;
                local_63 = metal::max(_e2224, metal::max(_e2226, _e2228)) >= (headroom * 0.99);
            } else {
                local_63 = true;
            }
            bool _e2235 = local_63;
            if (!(_e2235)) {
                float _e2240 = rec2020Color.x;
                float _e2242 = rec2020Color.y;
                float _e2244 = rec2020Color.z;
                local_64 = metal::max(_e2240, metal::max(_e2242, _e2244)) >= 2.88;
            } else {
                local_64 = true;
            }
            bool isHighlightClip = local_64;
            metal::float3 _e2251 = rec2020Color;
            float sceneLum_1 = metal::dot(_e2251, metal::float3(0.2627, 0.678, 0.0593));
            if (!((sceneLum_1 <= 0.0007))) {
                float _e2263 = finalColor.x;
                float _e2265 = finalColor.y;
                float _e2267 = finalColor.z;
                local_65 = metal::max(_e2263, metal::max(_e2265, _e2267)) <= 0.0005;
            } else {
                local_65 = true;
            }
            bool isShadowClip = local_65;
            if (isHighlightClip) {
                float zebraHighlight = metal::fract((in.position.x + in.position.y) / 14.0);
                if (zebraHighlight < 0.5) {
                    float _e2285 = sampledColor.w;
                    return fragmentShaderOutput { metal::float4(1.0, 0.12, 0.12, _e2285) };
                }
            } else {
                if (isShadowClip) {
                    float zebraShadow = metal::fract((in.position.x - in.position.y) / 14.0);
                    if (zebraShadow < 0.5) {
                        float _e2301 = sampledColor.w;
                        return fragmentShaderOutput { metal::float4(0.05, 0.4, 1.0, _e2301) };
                    }
                }
            }
        }
        metal::float3 _e2306 = finalColor;
        float _e2308 = sampledColor.w;
        return fragmentShaderOutput { metal::float4(_e2306, _e2308) };
    } else {
        metal::float3 _e2310 = finalColor;
        metal::float3 _e2316 = linearToSrgbGamma3_(metal::clamp(_e2310, metal::float3(0.0), metal::float3(1.0)));
        int _e2319 = uniforms_2.clippingOverlayActive;
        if (_e2319 != 0) {
            float _e2326 = uniforms_2.isOriginal;
            local_66 = _e2326 < 0.5;
        } else {
            local_66 = false;
        }
        bool _e2330 = local_66;
        if (_e2330) {
            int _e2333 = uniforms_2.isLinearRaw;
            if (_e2333 == 1) {
                float _e2339 = sampledColor.x;
                if (!((_e2339 >= 1.0))) {
                    float _e2346 = sampledColor.y;
                    local_68 = _e2346 >= 1.0;
                } else {
                    local_68 = true;
                }
                bool _e2350 = local_68;
                if (!(_e2350)) {
                    float _e2355 = sampledColor.z;
                    local_69 = _e2355 >= 1.0;
                } else {
                    local_69 = true;
                }
                bool _e2359 = local_69;
                local_67 = _e2359;
            } else {
                local_67 = false;
            }
            bool _e2361 = local_67;
            if (!(_e2361)) {
                local_70 = metal::max(_e2316.x, metal::max(_e2316.y, _e2316.z)) >= 0.992;
            } else {
                local_70 = true;
            }
            bool _e2373 = local_70;
            if (!(_e2373)) {
                float _e2378 = rec2020Color.x;
                float _e2380 = rec2020Color.y;
                float _e2382 = rec2020Color.z;
                local_71 = metal::max(_e2378, metal::max(_e2380, _e2382)) >= 2.88;
            } else {
                local_71 = true;
            }
            bool isHighlightClip_1 = local_71;
            metal::float3 _e2389 = rec2020Color;
            float sceneLum_2 = metal::dot(_e2389, metal::float3(0.2627, 0.678, 0.0593));
            if (!((sceneLum_2 <= 0.0007))) {
                local_72 = metal::max(_e2316.x, metal::max(_e2316.y, _e2316.z)) <= 0.004;
            } else {
                local_72 = true;
            }
            bool isShadowClip_1 = local_72;
            if (isHighlightClip_1) {
                float zebraHighlight_1 = metal::fract((in.position.x + in.position.y) / 14.0);
                if (zebraHighlight_1 < 0.5) {
                    float _e2420 = sampledColor.w;
                    return fragmentShaderOutput { metal::float4(1.0, 0.12, 0.12, _e2420) };
                }
            } else {
                if (isShadowClip_1) {
                    float zebraShadow_1 = metal::fract((in.position.x - in.position.y) / 14.0);
                    if (zebraShadow_1 < 0.5) {
                        float _e2436 = sampledColor.w;
                        return fragmentShaderOutput { metal::float4(0.05, 0.4, 1.0, _e2436) };
                    }
                }
            }
        }
        float _e2443 = ign(in.position.xy);
        float dither = (_e2443 - 0.5) / 255.0;
        float _e2456 = sampledColor.w;
        return fragmentShaderOutput { metal::float4(metal::clamp(_e2316 + metal::float3(dither), metal::float3(0.0), metal::float3(1.0)), _e2456) };
    }
}
