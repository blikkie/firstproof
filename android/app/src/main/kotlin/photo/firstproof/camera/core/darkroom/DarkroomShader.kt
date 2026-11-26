package photo.firstproof.camera.core.darkroom

// AUTO-GENERATED from canonical WGSL by firstproof-cli shaders
// DO NOT EDIT DIRECTLY. Edit firstproof-engine/shaders/*.wgsl instead.

import android.opengl.GLES30
import android.util.Log

/**
 * OpenGL ES 3.0 shader program evaluating the complete First Proof Darkroom pipeline:
 * Exposure, Contrast, Emulsion Archetypes, Push/Pull Exposure, Print Media Substrates,
 * Paper Grade, Process Depth, and AgX Filmic Tone Mapping at 60 fps in real-time on GPU.
 */
object DarkroomShader {

    private const val TAG = "DarkroomShader"

    const val SHADER_UNIFORM_BLOCK_NAME = "ViewfinderUniforms_block_0Fragment"
    const val SHADER_UNIFORM_SIZE_BYTES = 48

    const val VERTEX_SHADER_SOURCE = """#version 300 es
layout(location = 0) in vec4 aPosition;
layout(location = 1) in vec2 aTexCoord;

uniform vec2 uFitScale;
uniform float uZoomScale;
uniform vec2 uPanOffset;
uniform vec2 uFlip;

smooth out vec2 _vs2fs_location0;

void main() {
    vec2 pos = aPosition.xy * uFitScale * uZoomScale + uPanOffset;
    gl_Position = vec4(pos, 0.0, 1.0);
    vec2 uv = aTexCoord;
    if (uFlip.x > 0.5) { uv.x = 1.0 - uv.x; }
    if (uFlip.y > 0.5) { uv.y = 1.0 - uv.y; }
    _vs2fs_location0 = uv;
}
"""

    const val FRAGMENT_SHADER_SOURCE = """#version 300 es

precision highp float;
precision highp int;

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
    vec4 position;
    vec2 texCoord;
};
struct VertexInput {
    vec2 position;
    vec2 texCoord;
};
struct VertexQuad {
    VertexInput vertices[4];
};
struct ViewfinderUniforms {
    float exposureEv;
    float contrastGain;
    int agxMode;
    int emulsion;
    float pushPullEv;
    int printMedia;
    int enlargerFilter;
    float paperGrade;
    float processDepth;
    float pad0_;
    float focusPeaking;
    float loupeZoom;
};
const mat3x3 LINEAR_SRGB_TO_REC2020_ = mat3x3(vec3(0.6274041, 0.0690972, 0.0163914), vec3(0.3292821, 0.9195411, 0.0880133), vec3(0.0433138, 0.0113617, 0.8955953));
const mat3x3 REC2020_TO_LINEAR_SRGB = mat3x3(vec3(1.660491, -0.1245505, -0.0181508), vec3(-0.5876411, 1.1328999, -0.1005789), vec3(-0.0728499, -0.0083494, 1.1187297));
const mat3x3 LINEAR_SRGB_TO_DISPLAY_P3_ = mat3x3(vec3(0.8224621, 0.0331941, 0.0170827), vec3(0.177538, 0.9668058, 0.0723974), vec3(0.0, 0.0, 0.9105199));
const mat3x3 AGX_INSET_MATRIX = mat3x3(vec3(1.4096986, 0.13136263, 0.16151477), vec3(-0.4004796, 0.77151406, -0.06034984), vec3(-0.009218898, 0.09712328, 0.89883506));
const mat3x3 AGX_OUTSET_MATRIX = mat3x3(vec3(1.1271005, -0.1413298, -0.1413298), vec3(-0.1106066, 1.1578237, -0.1106066), vec3(-0.0164939, -0.0164939, 1.2519364));
const float AGX_MIN_EV = -10.0;
const float AGX_MAX_EV = 6.5;
const float AGX_EV_RANGE = 16.5;
const float AGX_GAMMA = 2.2;
const float AGX_MID_GRAY_NORM = 0.6060606;
const vec2 DCP_KNOTS_STANDARD[7] = vec2[7](vec2(0.0, 0.0), vec2(0.02, 0.008), vec2(0.05, 0.028), vec2(0.18, 0.19), vec2(0.5, 0.54), vec2(0.8, 0.84), vec2(1.0, 1.0));
const float DCP_TANGENTS_STANDARD[7] = float[7](0.4, 0.5333, 0.9564, 1.17, 1.0469, 0.9, 0.8);
const vec2 DCP_KNOTS_PORTRAIT[7] = vec2[7](vec2(0.0, 0.0), vec2(0.02, 0.01), vec2(0.05, 0.035), vec2(0.18, 0.185), vec2(0.5, 0.51), vec2(0.8, 0.82), vec2(1.0, 1.0));
const float DCP_TANGENTS_PORTRAIT[7] = float[7](0.5, 0.6667, 0.9936, 1.0847, 1.0245, 0.9667, 0.9);
const vec2 DCP_KNOTS_LANDSCAPE[7] = vec2[7](vec2(0.0, 0.0), vec2(0.02, 0.006), vec2(0.05, 0.022), vec2(0.18, 0.2), vec2(0.5, 0.56), vec2(0.8, 0.86), vec2(1.0, 1.0));
const float DCP_TANGENTS_LANDSCAPE[7] = float[7](0.3, 0.4167, 0.9513, 1.2471, 1.0625, 0.85, 0.7);
const vec2 DCP_KNOTS_VIVID[7] = vec2[7](vec2(0.0, 0.0), vec2(0.02, 0.004), vec2(0.05, 0.018), vec2(0.18, 0.21), vec2(0.5, 0.58), vec2(0.8, 0.88), vec2(1.0, 1.0));
const float DCP_TANGENTS_VIVID[7] = float[7](0.2, 0.3333, 0.9718, 1.3166, 1.0781, 0.8, 0.6);
const vec3 DCP_HSM_STANDARD[24] = vec3[24](vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.03, 1.02), vec3(0.0, 1.05, 1.03), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(1.5, 1.06, 0.99), vec3(2.0, 1.1, 0.98), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0));
const vec3 DCP_HSM_PORTRAIT[24] = vec3[24](vec3(1.5, 0.96, 1.02), vec3(2.0, 0.94, 1.03), vec3(0.0, 0.96, 1.03), vec3(0.0, 0.94, 1.04), vec3(-1.5, 0.96, 1.02), vec3(-2.0, 0.94, 1.03), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0));
const vec3 DCP_HSM_LANDSCAPE[24] = vec3[24](vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(2.5, 1.15, 0.97), vec3(3.5, 1.22, 0.95), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.05, 1.0), vec3(0.0, 1.05, 1.0), vec3(0.0, 1.05, 1.0), vec3(0.0, 1.05, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0), vec3(0.0, 1.0, 1.0));
const vec3 DCP_HSM_VIVID[24] = vec3[24](vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(2.0, 1.25, 0.96), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02), vec3(0.0, 1.15, 1.02));
const vec2 FERMAT_DISK[16] = vec2[16](vec2(0.1768, 0.0), vec2(-0.2258, 0.2068), vec2(0.0346, -0.3938), vec2(0.2846, 0.3712), vec2(-0.5222, -0.0924), vec2(0.4947, -0.3147), vec2(-0.1655, 0.6155), vec2(-0.3156, -0.6076), vec2(0.6846, 0.25), vec2(-0.7123, 0.294), vec2(0.3434, -0.7337), vec2(0.2537, 0.8089), vec2(-0.7647, -0.4432), vec2(0.8971, -0.1972), vec2(-0.5475, 0.7788), vec2(-0.1265, -0.9761));
const float FERMAT_WEIGHTS[16] = float[16](0.6428, 0.4651, 0.3722, 0.3106, 0.2656, 0.2309, 0.2032, 0.1806, 0.1617, 0.1457, 0.132, 0.1201, 0.1097, 0.1006, 0.0926, 0.0854);

layout(std140) uniform ViewfinderUniforms_block_0Fragment { ViewfinderUniforms _group_0_binding_0_fs; };

uniform sampler2D uTexture;

smooth in vec2 _vs2fs_location0;
layout(location = 0) out vec4 _fs2p_location0;

float float_mod(float x, float y) {
    return (x - (y * floor((x / y))));
}

float srgbGammaToLinear(float c) {
    float cl = clamp(c, 0.0, 1.0);
    if ((cl <= 0.04045)) {
        return (cl / 12.92);
    } else {
        return pow(((cl + 0.055) / 1.055), 2.4);
    }
}

vec3 srgbGammaToLinear3_(vec3 c_1) {
    float _e2 = srgbGammaToLinear(c_1.x);
    float _e4 = srgbGammaToLinear(c_1.y);
    float _e6 = srgbGammaToLinear(c_1.z);
    return vec3(_e2, _e4, _e6);
}

float linearToSrgbGamma(float c_2) {
    float cl_1 = clamp(c_2, 0.0, 1.0);
    if ((cl_1 <= 0.0031308)) {
        return (12.92 * cl_1);
    } else {
        return ((1.055 * pow(cl_1, 0.41666666)) - 0.055);
    }
}

vec3 linearToSrgbGamma3_(vec3 c_3) {
    float _e2 = linearToSrgbGamma(c_3.x);
    float _e4 = linearToSrgbGamma(c_3.y);
    float _e6 = linearToSrgbGamma(c_3.z);
    return vec3(_e2, _e4, _e6);
}

vec3 rgb2hsv(vec3 c_4) {
    float h = 0.0;
    float s = 0.0;
    float maxV = max(c_4.x, max(c_4.y, c_4.z));
    float minV = min(c_4.x, min(c_4.y, c_4.z));
    float delta_1 = (maxV - minV);
    if ((delta_1 > 1e-5)) {
        if ((maxV == c_4.x)) {
            h = ((c_4.y - c_4.z) / delta_1);
            float _e22 = h;
            if ((_e22 < 0.0)) {
                float _e25 = h;
                h = (_e25 + 6.0);
            }
        } else {
            if ((maxV == c_4.y)) {
                h = (((c_4.z - c_4.x) / delta_1) + 2.0);
            } else {
                h = (((c_4.x - c_4.y) / delta_1) + 4.0);
            }
        }
        float _e42 = h;
        h = (_e42 * 60.0);
    }
    if ((maxV > 1e-5)) {
        s = (delta_1 / maxV);
    }
    float _e50 = h;
    float _e51 = s;
    return vec3(_e50, _e51, maxV);
}

vec3 hsv2rgb(vec3 c_5) {
    vec3 rgb = vec3(0.0);
    float h_1 = (c_5.x / 60.0);
    float s_1 = c_5.y;
    float v = c_5.z;
    float C = (v * s_1);
    float _e8 = float_mod(h_1, 2.0);
    float X = (C * (1.0 - abs((_e8 - 1.0))));
    float m = (v - C);
    if ((h_1 < 1.0)) {
        rgb = vec3(C, X, 0.0);
    } else {
        if ((h_1 < 2.0)) {
            rgb = vec3(X, C, 0.0);
        } else {
            if ((h_1 < 3.0)) {
                rgb = vec3(0.0, C, X);
            } else {
                if ((h_1 < 4.0)) {
                    rgb = vec3(0.0, X, C);
                } else {
                    if ((h_1 < 5.0)) {
                        rgb = vec3(X, 0.0, C);
                    } else {
                        rgb = vec3(C, 0.0, X);
                    }
                }
            }
        }
    }
    vec3 _e41 = rgb;
    return (_e41 + vec3(m));
}

float agxApplyCurveChannel(float x_1) {
    float xc = clamp(x_1, 0.0, 1.0);
    float curved = (((((((((((15.45672 * xc) - 40.02792) * xc) + 31.87076) * xc) - 6.84882) * xc) + 0.4286) * xc) + 0.12066) * xc);
    return clamp(curved, 0.0, 1.0);
}

vec3 agxToneMap(vec3 rec2020_color, float contrast_gain) {
    vec3 cComp = vec3(0.0);
    vec3 norm = vec3(0.0);
    float minC = min(rec2020_color.x, min(rec2020_color.y, rec2020_color.z));
    cComp = rec2020_color;
    if ((minC < 0.0)) {
        cComp = (rec2020_color - vec3(minC));
    }
    vec3 _e13 = cComp;
    vec3 inset = (AGX_INSET_MATRIX * _e13);
    vec3 xRel = max((inset / vec3(0.18)), vec3(1e-6));
    vec3 logEncoded = ((log2(xRel) - vec3(-10.0)) / vec3(16.5));
    norm = clamp(logEncoded, vec3(0.0), vec3(1.0));
    if ((abs((contrast_gain - 1.0)) > 0.001)) {
        vec3 _e41 = norm;
        norm = clamp((vec3(0.6060606) + ((_e41 - vec3(0.6060606)) * contrast_gain)), vec3(0.0), vec3(1.0));
    }
    float _e53 = norm.x;
    float _e54 = agxApplyCurveChannel(_e53);
    float _e56 = norm.y;
    float _e57 = agxApplyCurveChannel(_e56);
    float _e59 = norm.z;
    float _e60 = agxApplyCurveChannel(_e59);
    vec3 curved_1 = vec3(_e54, _e57, _e60);
    vec3 linearized = pow(max(curved_1, vec3(0.0)), vec3(2.2));
    return max((AGX_OUTSET_MATRIX * linearized), vec3(0.0));
}

vec3 agxToneMapVivid(vec3 rec2020_color_1, float contrast_gain_1) {
    float punchyContrast = (contrast_gain_1 * 1.35);
    vec3 _e4 = agxToneMap(rec2020_color_1, punchyContrast);
    float lum = (((0.2126 * _e4.x) + (0.7152 * _e4.y)) + (0.0722 * _e4.z));
    float t = clamp(((lum - 0.65) / 0.35), 0.0, 1.0);
    float h_2 = ((t * t) * (3.0 - (2.0 * t)));
    float sat = (1.25 - (0.25 * h_2));
    return clamp(vec3((lum + (sat * (_e4.x - lum))), (lum + (sat * (_e4.y - lum))), (lum + (sat * (_e4.z - lum)))), vec3(0.0), vec3(1.0));
}

vec3 applyBilateralToneRecovery(vec3 color, float y_c, float y_neighbors[16], float highlights, float shadows, float whites, float blacks) {
    bool local_1 = false;
    bool local_2 = false;
    bool local_3 = false;
    float total_weight = 1.0;
    float weighted_ev_sum = 0.0;
    int i = 0;
    int i_1 = 4;
    int i_2 = 8;
    int i_3 = 12;
    float delta_ev = 0.0;
    if ((highlights == 0.0)) {
        local_1 = (shadows == 0.0);
    } else {
        local_1 = false;
    }
    bool _e14 = local_1;
    if (_e14) {
        local_2 = (whites == 0.0);
    } else {
        local_2 = false;
    }
    bool _e20 = local_2;
    if (_e20) {
        local_3 = (blacks == 0.0);
    } else {
        local_3 = false;
    }
    bool _e26 = local_3;
    if (_e26) {
        return color;
    }
    if ((y_c <= 1e-6)) {
        return color;
    }
    float ev_c = log2((max(y_c, 1e-5) / 0.18));
    weighted_ev_sum = ev_c;
    bool loop_init = true;
    while(true) {
        if (!loop_init) {
            int _e63 = i;
            i = (_e63 + 1);
        }
        loop_init = false;
        int _e42 = i;
        if ((_e42 < 4)) {
        } else {
            break;
        }
        {
            int _e45 = i;
            float ev_i = log2((max(y_neighbors[_e45], 1e-5) / 0.18));
            float d_ev = (ev_i - ev_c);
            float w_r = exp((-((d_ev * d_ev)) * 0.125));
            float w = (0.60653067 * w_r);
            float _e58 = total_weight;
            total_weight = (_e58 + w);
            float _e60 = weighted_ev_sum;
            weighted_ev_sum = (_e60 + (w * ev_i));
        }
    }
    bool loop_init_1 = true;
    while(true) {
        if (!loop_init_1) {
            int _e89 = i_1;
            i_1 = (_e89 + 1);
        }
        loop_init_1 = false;
        int _e68 = i_1;
        if ((_e68 < 8)) {
        } else {
            break;
        }
        {
            int _e71 = i_1;
            float ev_i_1 = log2((max(y_neighbors[_e71], 1e-5) / 0.18));
            float d_ev_1 = (ev_i_1 - ev_c);
            float w_r_1 = exp((-((d_ev_1 * d_ev_1)) * 0.125));
            float w_1 = (0.36787945 * w_r_1);
            float _e84 = total_weight;
            total_weight = (_e84 + w_1);
            float _e86 = weighted_ev_sum;
            weighted_ev_sum = (_e86 + (w_1 * ev_i_1));
        }
    }
    bool loop_init_2 = true;
    while(true) {
        if (!loop_init_2) {
            int _e115 = i_2;
            i_2 = (_e115 + 1);
        }
        loop_init_2 = false;
        int _e94 = i_2;
        if ((_e94 < 12)) {
        } else {
            break;
        }
        {
            int _e97 = i_2;
            float ev_i_2 = log2((max(y_neighbors[_e97], 1e-5) / 0.18));
            float d_ev_2 = (ev_i_2 - ev_c);
            float w_r_2 = exp((-((d_ev_2 * d_ev_2)) * 0.125));
            float w_2 = (0.60653067 * w_r_2);
            float _e110 = total_weight;
            total_weight = (_e110 + w_2);
            float _e112 = weighted_ev_sum;
            weighted_ev_sum = (_e112 + (w_2 * ev_i_2));
        }
    }
    bool loop_init_3 = true;
    while(true) {
        if (!loop_init_3) {
            int _e141 = i_3;
            i_3 = (_e141 + 1);
        }
        loop_init_3 = false;
        int _e120 = i_3;
        if ((_e120 < 16)) {
        } else {
            break;
        }
        {
            int _e123 = i_3;
            float ev_i_3 = log2((max(y_neighbors[_e123], 1e-5) / 0.18));
            float d_ev_3 = (ev_i_3 - ev_c);
            float w_r_3 = exp((-((d_ev_3 * d_ev_3)) * 0.125));
            float w_3 = (0.36787945 * w_r_3);
            float _e136 = total_weight;
            total_weight = (_e136 + w_3);
            float _e138 = weighted_ev_sum;
            weighted_ev_sum = (_e138 + (w_3 * ev_i_3));
        }
    }
    float _e144 = weighted_ev_sum;
    float _e145 = total_weight;
    float ev_base = (_e144 / _e145);
    if ((blacks != 0.0)) {
        float u = clamp(((-(ev_base) - 1.0) / 3.0), 0.0, 1.0);
        float w_blacks = ((u * u) * (3.0 - (2.0 * u)));
        float _e165 = delta_ev;
        delta_ev = (_e165 + (((blacks / 100.0) * 1.2) * w_blacks));
    }
    if ((shadows != 0.0)) {
        float u_1 = clamp((-(ev_base) / 3.0), 0.0, 1.0);
        float w_shadows = ((u_1 * u_1) * (3.0 - (2.0 * u_1)));
        float _e186 = delta_ev;
        delta_ev = (_e186 + (((shadows / 100.0) * 2.25) * w_shadows));
    }
    if ((highlights != 0.0)) {
        float u_2 = clamp((ev_base / 3.0), 0.0, 1.0);
        float w_highlights = ((u_2 * u_2) * (3.0 - (2.0 * u_2)));
        float _e206 = delta_ev;
        delta_ev = (_e206 + (((highlights / 100.0) * 2.25) * w_highlights));
    }
    if ((whites != 0.0)) {
        float u_3 = clamp(((ev_base - 1.0) / 3.0), 0.0, 1.0);
        float w_whites = ((u_3 * u_3) * (3.0 - (2.0 * u_3)));
        float _e228 = delta_ev;
        delta_ev = (_e228 + (((whites / 100.0) * 1.2) * w_whites));
    }
    float _e235 = delta_ev;
    if ((_e235 == 0.0)) {
        return color;
    }
    float detail = clamp((ev_c - ev_base), -3.0, 3.0);
    float _e244 = delta_ev;
    float detail_boost = ((0.35 * detail) * (abs(_e244) / 2.25));
    float _e249 = delta_ev;
    float gain = exp2(clamp((_e249 + detail_boost), -6.0, 6.0));
    return (color * gain);
}

vec3 applyColorAdjustments(vec3 rgb_1, float vibrance, float saturation, float deepBlue, float foliage) {
    bool local_4 = false;
    bool local_5 = false;
    bool local_6 = false;
    vec3 c_6 = vec3(0.0);
    float skinProtect = 1.0;
    float vibGain = 0.0;
    if ((vibrance == 0.0)) {
        local_4 = (saturation == 0.0);
    } else {
        local_4 = false;
    }
    bool _e12 = local_4;
    if (_e12) {
        local_5 = (deepBlue == 0.0);
    } else {
        local_5 = false;
    }
    bool _e18 = local_5;
    if (_e18) {
        local_6 = (foliage == 0.0);
    } else {
        local_6 = false;
    }
    bool _e24 = local_6;
    if (_e24) {
        return rgb_1;
    }
    c_6 = max(rgb_1, vec3(0.0));
    float _e30 = c_6.x;
    float _e34 = c_6.y;
    float _e39 = c_6.z;
    float lum_1 = (((0.2627 * _e30) + (0.678 * _e34)) + (0.0593 * _e39));
    if ((saturation != 0.0)) {
        float satGain = max((1.0 + (saturation / 100.0)), 0.0);
        vec3 _e52 = c_6;
        c_6 = (vec3(lum_1) + ((_e52 - vec3(lum_1)) * satGain));
    }
    if ((vibrance != 0.0)) {
        float _e60 = c_6.x;
        float _e62 = c_6.y;
        float _e65 = c_6.z;
        float maxC = max(max(_e60, _e62), _e65);
        float _e68 = c_6.x;
        float _e70 = c_6.y;
        float _e73 = c_6.z;
        float minC_1 = min(min(_e68, _e70), _e73);
        float chroma = (maxC - minC_1);
        float _e79 = c_6.x;
        float _e81 = c_6.y;
        float _e84 = c_6.z;
        float sum = ((_e79 + _e81) + _e84);
        if ((sum > 1e-5)) {
            float _e89 = c_6.x;
            float rN = (_e89 / sum);
            float _e92 = c_6.y;
            float gN = (_e92 / sum);
            float bN = ((1.0 - rN) - gN);
            float deltaCross = ((gN + (0.35 * rN)) - 0.478);
            float dCross = (deltaCross / 0.04);
            float dMel = ((rN - 0.48) / 0.16);
            float d2_ = ((dCross * dCross) + (dMel * dMel));
            float gauss = exp((-0.5 * d2_));
            float uLum = clamp(((sum - 0.005) / 0.025), 0.0, 1.0);
            float wLum = ((uLum * uLum) * (3.0 - (2.0 * uLum)));
            float uRg = clamp(((rN - gN) / 0.05), 0.0, 1.0);
            float wRg = ((uRg * uRg) * (3.0 - (2.0 * uRg)));
            float uRb = clamp(((rN - bN) / 0.08), 0.0, 1.0);
            float wRb = ((uRb * uRb) * (3.0 - (2.0 * uRb)));
            float uGb = clamp((((gN - bN) + 0.05) / 0.1), 0.0, 1.0);
            float wGb = ((uGb * uGb) * (3.0 - (2.0 * uGb)));
            float skinMetric = ((((gauss * wLum) * wRg) * wRb) * wGb);
            skinProtect = (1.0 - (0.85 * skinMetric));
        }
        vibGain = ((vibrance / 100.0) * 0.6);
        if ((vibrance > 0.0)) {
            float normChroma = clamp((chroma / max(lum_1, 0.0001)), 0.0, 1.0);
            float _e193 = skinProtect;
            vibGain = ((((vibrance / 100.0) * (1.0 - normChroma)) * 0.8) * _e193);
        }
        vec3 _e195 = c_6;
        vec3 _e196 = c_6;
        float _e199 = vibGain;
        c_6 = (_e195 + ((_e196 - vec3(lum_1)) * _e199));
    }
    if ((deepBlue != 0.0)) {
        float _e205 = c_6.x;
        float _e207 = c_6.y;
        float maxWarm = max(_e205, _e207);
        float _e210 = c_6.z;
        float skySignal = max((_e210 - maxWarm), 0.0);
        if ((skySignal > 0.0)) {
            float x_3 = (deepBlue / 100.0);
            float factor = (sign(x_3) * pow(abs(x_3), 1.6));
            float _e225 = c_6.x;
            c_6.x = (_e225 - ((factor * skySignal) * 0.28));
            float _e232 = c_6.y;
            c_6.y = (_e232 - ((factor * skySignal) * 0.18));
            float _e239 = c_6.z;
            c_6.z = (_e239 - ((factor * skySignal) * 0.15));
        }
    }
    if ((foliage != 0.0)) {
        float _e247 = c_6.x;
        float _e249 = c_6.z;
        float maxRb = max(_e247, _e249);
        float _e252 = c_6.y;
        float greenSignal = max((_e252 - maxRb), 0.0);
        if ((greenSignal > 0.0)) {
            float x_4 = (foliage / 100.0);
            float factor_1 = (sign(x_4) * pow(abs(x_4), 1.6));
            float _e267 = c_6.x;
            c_6.x = (_e267 - ((factor_1 * greenSignal) * 0.3));
            float _e274 = c_6.z;
            c_6.z = (_e274 - ((factor_1 * greenSignal) * 0.15));
            float _e281 = c_6.y;
            c_6.y = (_e281 + ((factor_1 * greenSignal) * 0.1));
        }
    }
    vec3 _e286 = c_6;
    return max(_e286, vec3(0.0));
}

vec3 applySplitToning(vec3 rgb_2, float shadowHue, float shadowSat, float highlightHue, float highlightSat, float balance) {
    bool local_7 = false;
    vec3 delta = vec3(0.0);
    bool local_8 = false;
    bool local_9 = false;
    if ((shadowSat <= 0.0)) {
        local_7 = (highlightSat <= 0.0);
    } else {
        local_7 = false;
    }
    bool _e13 = local_7;
    if (_e13) {
        return rgb_2;
    }
    float lum_2 = (((0.2627 * rgb_2.x) + (0.678 * rgb_2.y)) + (0.0593 * rgb_2.z));
    float yClamp = clamp(lum_2, 0.0, 1.0);
    float t_1 = clamp((0.5 - ((balance / 100.0) * 0.25)), 0.1, 0.9);
    if ((shadowSat > 0.0)) {
        local_8 = (yClamp < t_1);
    } else {
        local_8 = false;
    }
    bool _e46 = local_8;
    if (_e46) {
        float u_s = ((t_1 - yClamp) / t_1);
        float w_s = (((u_s * u_s) * (3.0 - (2.0 * u_s))) * (shadowSat / 100.0));
        vec3 _e61 = hsv2rgb(vec3(shadowHue, 1.0, 1.0));
        float tLum = (((0.2627 * _e61.x) + (0.678 * _e61.y)) + (0.0593 * _e61.z));
        vec3 _e73 = delta;
        delta = (_e73 + (vec3(w_s) * (_e61 - vec3(tLum))));
    }
    if ((highlightSat > 0.0)) {
        local_9 = (yClamp > t_1);
    } else {
        local_9 = false;
    }
    bool _e85 = local_9;
    if (_e85) {
        float u_h = ((yClamp - t_1) / (1.0 - t_1));
        float w_h = (((u_h * u_h) * (3.0 - (2.0 * u_h))) * (highlightSat / 100.0));
        vec3 _e102 = hsv2rgb(vec3(highlightHue, 1.0, 1.0));
        float tLum_1 = (((0.2627 * _e102.x) + (0.678 * _e102.y)) + (0.0593 * _e102.z));
        vec3 _e114 = delta;
        delta = (_e114 + (vec3(w_h) * (_e102 - vec3(tLum_1))));
    }
    vec3 _e120 = delta;
    return clamp((rgb_2 + _e120), vec3(0.0), vec3(1.0));
}

float applyPaperGrade(float val, float grade) {
    float scale = 0.4;
    if ((abs(grade) < 0.001)) {
        return val;
    }
    if ((grade >= 0.0)) {
        scale = 0.6;
    }
    float _e12 = scale;
    float alpha_1 = ((grade / 2.0) * _e12);
    return clamp((val + (((alpha_1 * val) * (1.0 - val)) * ((2.0 * val) - 1.0))), 0.0, 1.0);
}

vec3 applyBaseWarmth(vec3 rgb_3, float warmth) {
    vec3 mult = vec3(1.0);
    if ((abs(warmth) < 0.001)) {
        return rgb_3;
    }
    float lum_3 = (((0.2627 * rgb_3.x) + (0.678 * rgb_3.y)) + (0.0593 * rgb_3.z));
    float highlightWeight = clamp(pow(lum_3, 0.6), 0.0, 1.0);
    float factor_2 = ((warmth / 100.0) * highlightWeight);
    if ((factor_2 > 0.0)) {
        mult = vec3(1.0, (1.0 - (factor_2 * 0.013849)), (1.0 - (factor_2 * 0.051111)));
    } else {
        float absF = -(factor_2);
        mult = vec3((1.0 - (absF * 0.033699)), (1.0 - (absF * 0.031749)), 1.0);
    }
    vec3 _e50 = mult;
    return clamp((rgb_3 * _e50), vec3(0.0), vec3(1.0));
}

vec3 getEnlargerFilterWeights(int filterMode) {
    if ((filterMode == 1)) {
        return vec3(0.35, 0.6, 0.05);
    }
    if ((filterMode == 2)) {
        return vec3(0.55, 0.42, 0.03);
    }
    if ((filterMode == 3)) {
        return vec3(0.85, 0.15, 0.0);
    }
    if ((filterMode == 4)) {
        return vec3(0.15, 0.8, 0.05);
    }
    if ((filterMode == 5)) {
        return vec3(0.0, 0.6, 0.4);
    }
    return vec3(0.2627, 0.678, 0.0593);
}

vec3 applyPrintMedia(vec3 rgb_4, int mediaMode, int filterMode_1, float paperGrade, float processDepth) {
    float rOut = 0.0;
    float gOut = 0.0;
    float bOut = 0.0;
    if ((mediaMode == 0)) {
        return rgb_4;
    }
    float depth = clamp((processDepth / 100.0), 0.0, 1.0);
    if ((mediaMode == 1)) {
        float _e15 = applyPaperGrade(rgb_4.x, paperGrade);
        float _e17 = applyPaperGrade(rgb_4.y, paperGrade);
        float _e19 = applyPaperGrade(rgb_4.z, paperGrade);
        float uR = clamp(((_e15 - 0.7) / 0.3), 0.0, 1.0);
        float rP = (_e15 - ((((0.045 * depth) * uR) * uR) * (3.0 - (2.0 * uR))));
        float uG = clamp(((_e17 - 0.7) / 0.3), 0.0, 1.0);
        float gP = (_e17 - ((((0.045 * depth) * uG) * uG) * (3.0 - (2.0 * uG))));
        float uB = clamp(((_e19 - 0.7) / 0.3), 0.0, 1.0);
        float bP = (_e19 - ((((0.045 * depth) * uB) * uB) * (3.0 - (2.0 * uB))));
        float lum_4 = (((0.2627 * rP) + (0.678 * gP)) + (0.0593 * bP));
        float satScale = (0.7 + (0.35 * depth));
        rOut = clamp((lum_4 + ((rP - lum_4) * satScale)), 0.0, 1.0);
        gOut = clamp((lum_4 + ((gP - lum_4) * satScale)), 0.0, 1.0);
        bOut = clamp((lum_4 + ((bP - lum_4) * satScale)), 0.0, 1.0);
        float dyeDensity = ((0.04 * max((1.0 - lum_4), 0.0)) * depth);
        float _e111 = rOut;
        rOut = clamp((_e111 * (1.0 - (dyeDensity * 0.4))), 0.0, 1.0);
        float _e120 = gOut;
        gOut = clamp((_e120 * (1.0 - (dyeDensity * 0.6))), 0.0, 1.0);
        float _e129 = bOut;
        bOut = clamp((_e129 * (1.0 - (dyeDensity * 0.9))), 0.0, 1.0);
        float _e138 = rOut;
        float _e139 = gOut;
        float _e140 = bOut;
        return vec3(_e138, _e139, _e140);
    } else {
        if ((mediaMode == 2)) {
            float _e145 = applyPaperGrade(rgb_4.x, paperGrade);
            float _e147 = applyPaperGrade(rgb_4.y, paperGrade);
            float _e149 = applyPaperGrade(rgb_4.z, paperGrade);
            float shadowPow = (1.0 + (0.12 * depth));
            float rP_1 = pow(_e145, shadowPow);
            float gP_1 = pow(_e147, shadowPow);
            float bP_1 = pow(_e149, shadowPow);
            float lum_5 = (((0.2627 * rP_1) + (0.678 * gP_1)) + (0.0593 * bP_1));
            float azoSat = (0.8 + (0.3 * depth));
            float rOut_1 = clamp((lum_5 + ((rP_1 - lum_5) * azoSat)), 0.0, 1.0);
            float gOut_1 = clamp((lum_5 + ((gP_1 - lum_5) * azoSat)), 0.0, 1.0);
            float bOut_1 = clamp((lum_5 + ((bP_1 - lum_5) * azoSat)), 0.0, 1.0);
            return vec3(rOut_1, gOut_1, bOut_1);
        } else {
            if ((mediaMode == 3)) {
                vec3 _e190 = getEnlargerFilterWeights(filterMode_1);
                float rawLum = clamp(dot(rgb_4, _e190), 0.0, 1.0);
                float _e195 = applyPaperGrade(rawLum, paperGrade);
                float dmaxGamma = (1.0 + (0.08 * depth));
                float silverToned = pow(_e195, dmaxGamma);
                return vec3(silverToned);
            } else {
                if ((mediaMode == 4)) {
                    vec3 _e204 = getEnlargerFilterWeights(filterMode_1);
                    float rawLum_1 = clamp(dot(rgb_4, _e204), 0.0, 1.0);
                    float _e209 = applyPaperGrade(rawLum_1, paperGrade);
                    float shadowPow_1 = (1.0 + (0.1 * depth));
                    float silverDeep = pow(_e209, shadowPow_1);
                    float midMask = ((4.0 * _e209) * (1.0 - _e209));
                    float shadowMask = (((4.0 * _e209) * (1.0 - _e209)) * (1.0 - _e209));
                    float rTone = (silverDeep + (depth * ((midMask * 0.025) + (shadowMask * 0.02))));
                    float gTone = (silverDeep + (depth * ((midMask * 0.01) - (shadowMask * 0.012))));
                    float bTone = (silverDeep + (depth * ((-(midMask) * 0.015) + (shadowMask * 0.025))));
                    vec3 toned = clamp(vec3(rTone, gTone, bTone), vec3(0.0), vec3(1.0));
                    vec3 _e257 = applyBaseWarmth(toned, 5.0);
                    return _e257;
                } else {
                    if ((mediaMode == 5)) {
                        vec3 _e260 = getEnlargerFilterWeights(filterMode_1);
                        float rawLum_2 = clamp(dot(rgb_4, _e260), 0.0, 1.0);
                        float _e265 = applyPaperGrade(rawLum_2, paperGrade);
                        float ptScale = (_e265 + ((((depth * 0.1) * _e265) * (1.0 - _e265)) * (1.0 - _e265)));
                        float midWarmth = ((4.0 * _e265) * (1.0 - _e265));
                        float rTone_1 = (ptScale + ((depth * midWarmth) * 0.04));
                        float gTone_1 = (ptScale + ((depth * midWarmth) * 0.024));
                        float bTone_1 = (ptScale - ((depth * midWarmth) * 0.016));
                        vec3 toned_1 = clamp(vec3(rTone_1, gTone_1, bTone_1), vec3(0.0), vec3(1.0));
                        vec3 _e301 = applyBaseWarmth(toned_1, (10.0 * depth));
                        return _e301;
                    } else {
                        if ((mediaMode == 6)) {
                            vec3 _e304 = getEnlargerFilterWeights(filterMode_1);
                            float rawLum_3 = clamp(dot(rgb_4, _e304), 0.0, 1.0);
                            float _e309 = applyPaperGrade(rawLum_3, paperGrade);
                            float density = (1.0 - _e309);
                            float rP_2 = (_e309 * (1.0 - ((0.85 * depth) * density)));
                            float gP_2 = (_e309 * (1.0 - ((0.45 * depth) * density)));
                            float bP_2 = (_e309 * (1.0 - ((0.05 * depth) * density)));
                            vec3 toned_2 = clamp(vec3(rP_2, gP_2, bP_2), vec3(0.0), vec3(1.0));
                            vec3 _e338 = applyBaseWarmth(toned_2, (8.0 * depth));
                            return _e338;
                        } else {
                            if ((mediaMode == 7)) {
                                vec3 _e341 = getEnlargerFilterWeights(filterMode_1);
                                float rawLum_4 = clamp(dot(rgb_4, _e341), 0.0, 1.0);
                                float _e346 = applyPaperGrade(rawLum_4, paperGrade);
                                float c_7 = clamp(_e346, 0.0, 1.0);
                                float sLum = clamp(((c_7 + (((0.22 * c_7) * (1.0 - c_7)) * ((2.0 * c_7) - 1.0))) + ((0.14 * c_7) * (1.0 - c_7))), 0.0, 1.0);
                                float ferro = pow(sLum, (1.0 + (0.15 * depth)));
                                float silver = clamp(((ferro * depth) + (_e346 * (1.0 - depth))), 0.0, 1.0);
                                return vec3(silver);
                            }
                        }
                    }
                }
            }
        }
    }
    return rgb_4;
}

float applyFilmCharacteristicCurve(float val_1, float gamma, float shoulder, float toe) {
    float base = 0.0;
    float v_1 = clamp(val_1, 0.0, 2.0);
    base = v_1;
    if ((abs((gamma - 1.0)) > 0.001)) {
        float u_4 = clamp((v_1 / (v_1 + 0.35)), 0.0, 1.0);
        float gMod = ((gamma - 1.0) * 0.4);
        base = max((v_1 + (((gMod * u_4) * (1.0 - u_4)) * ((2.0 * u_4) - 1.0))), 0.0);
    }
    float _e35 = base;
    float tS = clamp(((_e35 - 0.65) / 0.35), 0.0, 1.0);
    float compS = ((((shoulder * 0.12) * tS) * tS) * (3.0 - (2.0 * tS)));
    float _e52 = base;
    float tT = clamp((_e52 / 0.35), 0.0, 1.0);
    float compT = (((toe * 0.06) * (1.0 - tT)) * (1.0 - tT));
    float _e66 = base;
    return max(((_e66 - compS) - compT), 0.0);
}

vec3 applyDirChemicalCoupling(vec3 rgb_5, float c_rg, float c_rb, float c_gr, float c_gb, float c_br, float c_bg) {
    float d_r = -((log(max(rgb_5.x, 0.0001)) * 0.4342945));
    float d_g = -((log(max(rgb_5.y, 0.0001)) * 0.4342945));
    float d_b = -((log(max(rgb_5.z, 0.0001)) * 0.4342945));
    float c_rr = ((1.0 - c_rg) - c_rb);
    float c_gg = ((1.0 - c_gr) - c_gb);
    float c_bb = ((1.0 - c_br) - c_bg);
    float d_r_out = (((c_rr * d_r) + (c_rg * d_g)) + (c_rb * d_b));
    float d_g_out = (((c_gr * d_r) + (c_gg * d_g)) + (c_gb * d_b));
    float d_b_out = (((c_br * d_r) + (c_bg * d_g)) + (c_bb * d_b));
    return clamp(vec3(pow(10.0, -(d_r_out)), pow(10.0, -(d_g_out)), pow(10.0, -(d_b_out))), vec3(0.0), vec3(2.0));
}

float applyEmulsionSCurve(float x_2, float alpha, float beta) {
    float c_8 = clamp(x_2, 0.0, 1.0);
    float poly = ((c_8 + (((alpha * c_8) * (1.0 - c_8)) * ((2.0 * c_8) - 1.0))) + ((beta * c_8) * (1.0 - c_8)));
    return clamp(poly, 0.0, 1.0);
}

vec3 applyRecordingEmulsion(vec3 rgb_6, int archetype, float pushPullEv, int filterMode_2) {
    if ((archetype == 0)) {
        return rgb_6;
    }
    float expGain = pow(2.0, clamp(pushPullEv, -2.0, 2.0));
    vec3 curRgb = max((rgb_6 * expGain), vec3(0.0));
    if ((archetype == 1)) {
        vec3 _e23 = applyDirChemicalCoupling(curRgb, -0.04, 0.02, -0.08, 0.02, 0.02, -0.05);
        float _e28 = applyFilmCharacteristicCurve(_e23.x, 0.92, 0.38, 0.04);
        float _e33 = applyFilmCharacteristicCurve(_e23.y, 0.9, 0.38, 0.06);
        float _e38 = applyFilmCharacteristicCurve(_e23.z, 0.88, 0.4, 0.12);
        return vec3(_e28, _e33, _e38);
    } else {
        if ((archetype == 2)) {
            vec3 _e48 = applyDirChemicalCoupling(curRgb, -0.15, -0.08, -0.18, -0.08, -0.06, -0.12);
            float _e53 = applyFilmCharacteristicCurve(_e48.x, 1.1, 0.12, 0.14);
            float _e58 = applyFilmCharacteristicCurve(_e48.y, 1.12, 0.1, 0.14);
            float _e63 = applyFilmCharacteristicCurve(_e48.z, 1.11, 0.12, 0.16);
            return vec3(_e53, _e58, _e63);
        } else {
            if ((archetype == 3)) {
                vec3 _e73 = applyDirChemicalCoupling(curRgb, -0.08, 0.06, -0.1, 0.04, 0.08, -0.04);
                float _e78 = applyFilmCharacteristicCurve(_e73.x, 1.05, 0.18, 0.08);
                float _e83 = applyFilmCharacteristicCurve(_e73.y, 1.06, 0.16, 0.1);
                float _e88 = applyFilmCharacteristicCurve(_e73.z, 1.08, 0.14, 0.14);
                return vec3(_e78, _e83, _e88);
            } else {
                if ((archetype == 4)) {
                    vec3 _e98 = applyDirChemicalCoupling(curRgb, -0.02, 0.01, -0.03, 0.01, 0.01, -0.02);
                    float _e103 = applyFilmCharacteristicCurve(_e98.x, 0.82, 0.45, 0.08);
                    float _e108 = applyFilmCharacteristicCurve(_e98.y, 0.82, 0.45, 0.08);
                    float _e113 = applyFilmCharacteristicCurve(_e98.z, 0.82, 0.45, 0.08);
                    return vec3(_e103, _e108, _e113);
                } else {
                    if ((archetype == 5)) {
                        vec3 _e123 = applyDirChemicalCoupling(curRgb, -0.02, 0.04, -0.06, 0.03, 0.04, -0.03);
                        float _e128 = applyFilmCharacteristicCurve(_e123.x, 1.12, 0.22, 0.05);
                        float _e133 = applyFilmCharacteristicCurve(_e123.y, 1.08, 0.22, 0.08);
                        float _e138 = applyFilmCharacteristicCurve(_e123.z, 0.98, 0.24, 0.16);
                        return vec3(_e128, _e133, _e138);
                    } else {
                        if ((archetype == 6)) {
                            vec3 _e142 = getEnlargerFilterWeights(filterMode_2);
                            float panLum = dot(curRgb, _e142);
                            float _e147 = applyFilmCharacteristicCurve(panLum, 1.08, 0.3, 0.25);
                            return vec3(_e147);
                        } else {
                            if ((archetype == 7)) {
                                vec3 _e157 = applyDirChemicalCoupling(curRgb, -0.03, 0.02, -0.04, 0.03, 0.01, -0.03);
                                float _e162 = applyFilmCharacteristicCurve(_e157.x, 0.98, 0.35, 0.12);
                                float _e167 = applyFilmCharacteristicCurve(_e157.y, 0.98, 0.35, 0.12);
                                float _e172 = applyFilmCharacteristicCurve(_e157.z, 0.98, 0.35, 0.12);
                                return vec3(_e162, _e167, _e172);
                            } else {
                                if ((archetype == 8)) {
                                    vec3 _e182 = applyDirChemicalCoupling(curRgb, -0.05, 0.01, -0.07, 0.02, 0.02, -0.04);
                                    float _e187 = applyFilmCharacteristicCurve(_e182.x, 0.96, 0.32, 0.08);
                                    float _e192 = applyFilmCharacteristicCurve(_e182.y, 0.94, 0.32, 0.03);
                                    float _e197 = applyFilmCharacteristicCurve(_e182.z, 0.92, 0.3, 0.1);
                                    return vec3(_e187, _e192, _e197);
                                } else {
                                    if ((archetype == 9)) {
                                        vec3 _e207 = applyDirChemicalCoupling(curRgb, -0.06, 0.02, -0.14, 0.05, 0.04, -0.08);
                                        float _e212 = applyFilmCharacteristicCurve(_e207.x, 0.92, 0.36, 0.14);
                                        float _e217 = applyFilmCharacteristicCurve(_e207.y, 0.92, 0.36, 0.04);
                                        float _e222 = applyFilmCharacteristicCurve(_e207.z, 0.94, 0.34, 0.04);
                                        return vec3(_e212, _e217, _e222);
                                    } else {
                                        if ((archetype == 10)) {
                                            vec3 _e226 = getEnlargerFilterWeights(filterMode_2);
                                            float panLum_1 = dot(curRgb, _e226);
                                            float _e230 = applyEmulsionSCurve(panLum_1, 0.32, -0.08);
                                            return vec3(_e230);
                                        } else {
                                            if ((archetype == 11)) {
                                                vec3 _e234 = getEnlargerFilterWeights(filterMode_2);
                                                float panLum_2 = dot(curRgb, _e234);
                                                float _e238 = applyEmulsionSCurve(panLum_2, 0.18, 0.1);
                                                return vec3(_e238);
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

void main() {
    VertexOutput in_ = VertexOutput(gl_FragCoord, _vs2fs_location0);
    vec2 uv = vec2(0.0);
    vec3 displaySrgb = vec3(0.0);
    vec3 contrasted = vec3(0.0);
    vec3 linearOut = vec3(0.0);
    bool local = false;
    uv = in_.texCoord;
    float _e5 = _group_0_binding_0_fs.loupeZoom;
    if ((_e5 > 1.001)) {
        float zoom = _group_0_binding_0_fs.loupeZoom;
        vec2 _e14 = uv;
        uv = (vec2(0.5, 0.5) + ((_e14 - vec2(0.5, 0.5)) / vec2(zoom)));
    }
    float k = _group_0_binding_0_fs.pad0_;
    if ((k > 0.001)) {
        vec2 _e27 = uv;
        vec2 p = (_e27 - vec2(0.5, 0.5));
        float r2_ = dot(p, p);
        float norm_1 = (1.0 + (k * 0.5));
        float scale_1 = ((1.0 + (k * r2_)) / norm_1);
        uv = (vec2(0.5, 0.5) + (p * scale_1));
    }
    vec2 _e48 = uv;
    vec4 cameraSample = texture(uTexture, vec2(_e48));
    int _e53 = _group_0_binding_0_fs.agxMode;
    if ((_e53 == 0)) {
        vec3 _e57 = srgbGammaToLinear3_(cameraSample.xyz);
        float _e60 = _group_0_binding_0_fs.exposureEv;
        vec3 linearSrgb = (_e57 * exp2(_e60));
        contrasted = linearSrgb;
        float _e66 = _group_0_binding_0_fs.contrastGain;
        if ((abs((_e66 - 1.0)) > 0.001)) {
            float _e77 = _group_0_binding_0_fs.contrastGain;
            contrasted = clamp((((linearSrgb - vec3(0.18)) * _e77) + vec3(0.18)), vec3(0.0), vec3(1.0));
        } else {
            contrasted = clamp(linearSrgb, vec3(0.0), vec3(1.0));
        }
        vec3 _e92 = contrasted;
        vec3 _e93 = linearToSrgbGamma3_(_e92);
        displaySrgb = _e93;
    } else {
        vec3 _e95 = srgbGammaToLinear3_(cameraSample.xyz);
        float _e98 = _group_0_binding_0_fs.exposureEv;
        vec3 linearSrgb_1 = (_e95 * exp2(_e98));
        vec3 rec2020_ = (LINEAR_SRGB_TO_REC2020_ * linearSrgb_1);
        int _e105 = _group_0_binding_0_fs.emulsion;
        float _e108 = _group_0_binding_0_fs.pushPullEv;
        int _e111 = _group_0_binding_0_fs.enlargerFilter;
        vec3 _e112 = applyRecordingEmulsion(rec2020_, _e105, _e108, _e111);
        int _e116 = _group_0_binding_0_fs.agxMode;
        if ((_e116 == 1)) {
            float _e121 = _group_0_binding_0_fs.contrastGain;
            vec3 _e122 = agxToneMap(_e112, _e121);
            linearOut = _e122;
        } else {
            float _e125 = _group_0_binding_0_fs.contrastGain;
            vec3 _e126 = agxToneMapVivid(_e112, _e125);
            linearOut = _e126;
        }
        vec3 _e127 = linearOut;
        int _e130 = _group_0_binding_0_fs.printMedia;
        int _e133 = _group_0_binding_0_fs.enlargerFilter;
        float _e136 = _group_0_binding_0_fs.paperGrade;
        float _e139 = _group_0_binding_0_fs.processDepth;
        vec3 _e140 = applyPrintMedia(_e127, _e130, _e133, _e136, _e139);
        vec3 _e141 = linearToSrgbGamma3_(_e140);
        displaySrgb = _e141;
    }
    float _e144 = _group_0_binding_0_fs.loupeZoom;
    bool isLoupeActive = (_e144 > 1.001);
    float _e149 = _group_0_binding_0_fs.focusPeaking;
    if ((_e149 > 0.001)) {
        local = !(isLoupeActive);
    } else {
        local = false;
    }
    bool _e156 = local;
    if (_e156) {
        vec2 step_ = vec2(0.0009259, 0.0006944);
        vec2 _e162 = uv;
        vec4 _e167 = texture(uTexture, vec2((_e162 - vec2(step_.x, 0.0))));
        vec3 s_l = _e167.xyz;
        vec2 _e171 = uv;
        vec4 _e176 = texture(uTexture, vec2((_e171 + vec2(step_.x, 0.0))));
        vec3 s_r = _e176.xyz;
        vec2 _e180 = uv;
        vec4 _e185 = texture(uTexture, vec2((_e180 - vec2(0.0, step_.y))));
        vec3 s_b = _e185.xyz;
        vec2 _e189 = uv;
        vec4 _e194 = texture(uTexture, vec2((_e189 + vec2(0.0, step_.y))));
        vec3 s_t = _e194.xyz;
        float y_c_1 = dot(cameraSample.xyz, vec3(0.299, 0.587, 0.114));
        float y_l = dot(s_l, vec3(0.299, 0.587, 0.114));
        float y_r = dot(s_r, vec3(0.299, 0.587, 0.114));
        float y_b = dot(s_b, vec3(0.299, 0.587, 0.114));
        float y_t = dot(s_t, vec3(0.299, 0.587, 0.114));
        float laplacian = abs(((4.0 * y_c_1) - (((y_l + y_r) + y_b) + y_t)));
        if ((laplacian > 0.18)) {
            float _e239 = _group_0_binding_0_fs.focusPeaking;
            float peakAlpha = (clamp(((laplacian - 0.18) * 4.0), 0.0, 0.6) * _e239);
            vec3 amberPeak = vec3(1.0, 0.702, 0.0);
            vec3 _e245 = displaySrgb;
            displaySrgb = mix(_e245, amberPeak, peakAlpha);
        }
    }
    vec3 _e247 = displaySrgb;
    _fs2p_location0 = vec4(clamp(_e247, vec3(0.0), vec3(1.0)), 1.0);
    return;
}"""

    fun compileShader(type: Int, source: String): Int {
        val shader = GLES30.glCreateShader(type)
        if (shader == 0) {
            Log.e(TAG, "Could not create shader type: " + type)
            return 0
        }
        GLES30.glShaderSource(shader, source)
        GLES30.glCompileShader(shader)
        val compiled = IntArray(1)
        GLES30.glGetShaderiv(shader, GLES30.GL_COMPILE_STATUS, compiled, 0)
        if (compiled[0] == 0) {
            val info = GLES30.glGetShaderInfoLog(shader)
            Log.e(TAG, "Could not compile shader " + type + ": " + info)
            GLES30.glDeleteShader(shader)
            return 0
        }
        return shader
    }

    fun createProgram(vertexSrc: String, fragmentSrc: String): Int {
        val vertexShader = compileShader(GLES30.GL_VERTEX_SHADER, vertexSrc)
        if (vertexShader == 0) return 0
        val fragmentShader = compileShader(GLES30.GL_FRAGMENT_SHADER, fragmentSrc)
        if (fragmentShader == 0) {
            GLES30.glDeleteShader(vertexShader)
            return 0
        }

        val program = GLES30.glCreateProgram()
        if (program == 0) {
            Log.e(TAG, "Could not create GLES30 program")
            GLES30.glDeleteShader(vertexShader)
            GLES30.glDeleteShader(fragmentShader)
            return 0
        }

        GLES30.glAttachShader(program, vertexShader)
        GLES30.glAttachShader(program, fragmentShader)
        GLES30.glLinkProgram(program)

        val linked = IntArray(1)
        GLES30.glGetProgramiv(program, GLES30.GL_LINK_STATUS, linked, 0)
        if (linked[0] == 0) {
            val info = GLES30.glGetProgramInfoLog(program)
            Log.e(TAG, "Could not link program: " + info)
            GLES30.glDeleteProgram(program)
            GLES30.glDeleteShader(vertexShader)
            GLES30.glDeleteShader(fragmentShader)
            return 0
        }

        return program
    }
}
