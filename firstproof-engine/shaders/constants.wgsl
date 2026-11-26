// Canonical Darkroom Color Science & Optical Constants

// MARK: - Color Space Transformation Matrices (Column Vectors)
const LINEAR_SRGB_TO_REC2020 = mat3x3<f32>(
    vec3<f32>(0.6274041, 0.0690972, 0.0163914),
    vec3<f32>(0.3292821, 0.9195411, 0.0880133),
    vec3<f32>(0.0433138, 0.0113617, 0.8955953)
);

const REC2020_TO_LINEAR_SRGB = mat3x3<f32>(
    vec3<f32>( 1.6604910, -0.1245505, -0.0181508),
    vec3<f32>(-0.5876411,  1.1328999, -0.1005789),
    vec3<f32>(-0.0728499, -0.0083494,  1.1187297)
);

const LINEAR_SRGB_TO_DISPLAY_P3 = mat3x3<f32>(
    vec3<f32>(0.8224621, 0.0331941, 0.0170827),
    vec3<f32>(0.1775380, 0.9668058, 0.0723974),
    vec3<f32>(0.0000000, 0.0000000, 0.9105199)
);

// MARK: - AgX Filmic Tone Mapping Engine Constants & Operators
const AGX_INSET_MATRIX = mat3x3<f32>(
    vec3<f32>(0.8566272,  0.13731897, 0.11189821),
    vec3<f32>(0.09512124, 0.761242,   0.07679942),
    vec3<f32>(0.04825161, 0.10143904, 0.81130237)
);

const AGX_OUTSET_MATRIX = mat3x3<f32>(
    vec3<f32>( 1.1271005, -0.1413298, -0.1413298),
    vec3<f32>(-0.1106066,  1.1578237, -0.1106066),
    vec3<f32>(-0.0164939, -0.0164939,  1.2519364)
);

const AGX_MIN_EV: f32 = -10.0;
const AGX_MAX_EV: f32 = 6.5;
const AGX_EV_RANGE: f32 = 16.5;
const AGX_GAMMA: f32 = 2.2;
const AGX_MID_GRAY_NORM: f32 = 0.6060606;
const AGX_CUSP_BRILLIANCE_STRENGTH: f32 = 3.0;
const AGX_CUSP_SHOULDER_MIDPOINT: f32 = 0.60;
const AGX_VIVID_CONTRAST_POWER: f32 = 1.30;
const AGX_VIVID_SATURATION: f32 = 1.35;

// MARK: - Calibrated Camera-Matching Monotonic Cubic Hermite Tone Curves (Fritsch-Carlson C^1)
const DCP_KNOTS_STANDARD = array<vec2<f32>, 7>(
    vec2<f32>(0.00, 0.000), vec2<f32>(0.02, 0.008), vec2<f32>(0.05, 0.028),
    vec2<f32>(0.18, 0.190), vec2<f32>(0.50, 0.540), vec2<f32>(0.80, 0.840), vec2<f32>(1.00, 1.000)
);
const DCP_TANGENTS_STANDARD = array<f32, 7>(0.4000, 0.5333, 0.9564, 1.1700, 1.0469, 0.9000, 0.8000);

const DCP_KNOTS_PORTRAIT = array<vec2<f32>, 7>(
    vec2<f32>(0.00, 0.000), vec2<f32>(0.02, 0.010), vec2<f32>(0.05, 0.035),
    vec2<f32>(0.18, 0.185), vec2<f32>(0.50, 0.510), vec2<f32>(0.80, 0.820), vec2<f32>(1.00, 1.000)
);
const DCP_TANGENTS_PORTRAIT = array<f32, 7>(0.5000, 0.6667, 0.9936, 1.0847, 1.0245, 0.9667, 0.9000);

const DCP_KNOTS_LANDSCAPE = array<vec2<f32>, 7>(
    vec2<f32>(0.00, 0.000), vec2<f32>(0.02, 0.006), vec2<f32>(0.05, 0.022),
    vec2<f32>(0.18, 0.200), vec2<f32>(0.50, 0.560), vec2<f32>(0.80, 0.860), vec2<f32>(1.00, 1.000)
);
const DCP_TANGENTS_LANDSCAPE = array<f32, 7>(0.3000, 0.4167, 0.9513, 1.2471, 1.0625, 0.8500, 0.7000);

const DCP_KNOTS_VIVID = array<vec2<f32>, 7>(
    vec2<f32>(0.00, 0.000), vec2<f32>(0.02, 0.004), vec2<f32>(0.05, 0.018),
    vec2<f32>(0.18, 0.210), vec2<f32>(0.50, 0.580), vec2<f32>(0.80, 0.880), vec2<f32>(1.00, 1.000)
);
const DCP_TANGENTS_VIVID = array<f32, 7>(0.2000, 0.3333, 0.9718, 1.3166, 1.0781, 0.8000, 0.6000);

// MARK: - Calibrated Camera-Matching HueSatMaps (Memory Color & Optical Sensor Crosstalk Correction)
const DCP_HSM_STANDARD = array<vec3<f32>, 24>(
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 0 deg (Red)
    vec3<f32>(0.0, 1.03, 1.02), vec3<f32>(0.0, 1.05, 1.03),     // 30 deg (Orange/Skin)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 60 deg (Yellow)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 90 deg
    vec3<f32>(1.5, 1.06, 0.99), vec3<f32>(2.0, 1.10, 0.98),     // 120 deg (Green/Foliage)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 150 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 180 deg (Cyan)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 210 deg (Sky Blue)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 240 deg (Sensor Blue)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 270 deg (Violet)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 300 deg (Magenta)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00)      // 330 deg (Rose)
);

const DCP_HSM_PORTRAIT = array<vec3<f32>, 24>(
    vec3<f32>(1.5, 0.96, 1.02), vec3<f32>(2.0, 0.94, 1.03),     // 0 deg (Red)
    vec3<f32>(0.0, 0.96, 1.03), vec3<f32>(0.0, 0.94, 1.04),     // 30 deg (Orange/Skin)
    vec3<f32>(-1.5, 0.96, 1.02), vec3<f32>(-2.0, 0.94, 1.03),   // 60 deg (Yellow)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 90 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 120 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 150 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 180 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 210 deg (Sky Blue)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 240 deg (Sensor Blue)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 270 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 300 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00)      // 330 deg
);

const DCP_HSM_LANDSCAPE = array<vec3<f32>, 24>(
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 0 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 30 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 60 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 90 deg
    vec3<f32>(2.5, 1.15, 0.97), vec3<f32>(3.5, 1.22, 0.95),     // 120 deg (Green/Foliage)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 150 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 180 deg
    vec3<f32>(0.0, 1.05, 1.00), vec3<f32>(0.0, 1.05, 1.00),     // 210 deg (Sky Blue)
    vec3<f32>(0.0, 1.05, 1.00), vec3<f32>(0.0, 1.05, 1.00),     // 240 deg (Sensor Blue)
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 270 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00),     // 300 deg
    vec3<f32>(0.0, 1.00, 1.00), vec3<f32>(0.0, 1.00, 1.00)      // 330 deg
);

const DCP_HSM_VIVID = array<vec3<f32>, 24>(
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(0.0, 1.15, 1.02),     // 0 deg
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(0.0, 1.15, 1.02),     // 30 deg
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(0.0, 1.15, 1.02),     // 60 deg
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(0.0, 1.15, 1.02),     // 90 deg
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(2.0, 1.25, 0.96),     // 120 deg (Green/Foliage)
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(0.0, 1.15, 1.02),     // 150 deg
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(0.0, 1.15, 1.02),     // 180 deg
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(0.0, 1.15, 1.02),     // 210 deg (Sky Blue)
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(0.0, 1.15, 1.02),     // 240 deg (Sensor Blue)
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(0.0, 1.15, 1.02),     // 270 deg
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(0.0, 1.15, 1.02),     // 300 deg
    vec3<f32>(0.0, 1.15, 1.02), vec3<f32>(0.0, 1.15, 1.02)      // 330 deg
);

// MARK: - Optical Halation 16-Tap Fermat Golden Spiral Disk & Weights
const FERMAT_DISK = array<vec2<f32>, 16>(
    vec2<f32>( 0.1768,  0.0000), vec2<f32>(-0.2258,  0.2068), vec2<f32>( 0.0346, -0.3938), vec2<f32>( 0.2846,  0.3712),
    vec2<f32>(-0.5222, -0.0924), vec2<f32>( 0.4947, -0.3147), vec2<f32>(-0.1655,  0.6155), vec2<f32>(-0.3156, -0.6076),
    vec2<f32>( 0.6846,  0.2500), vec2<f32>(-0.7123,  0.2940), vec2<f32>( 0.3434, -0.7337), vec2<f32>( 0.2537,  0.8089),
    vec2<f32>(-0.7647, -0.4432), vec2<f32>( 0.8971, -0.1972), vec2<f32>(-0.5475,  0.7788), vec2<f32>(-0.1265, -0.9761)
);

const FERMAT_WEIGHTS = array<f32, 16>(
    0.6428, 0.4651, 0.3722, 0.3106,
    0.2656, 0.2309, 0.2032, 0.1806,
    0.1617, 0.1457, 0.1320, 0.1201,
    0.1097, 0.1006, 0.0926, 0.0854
);
