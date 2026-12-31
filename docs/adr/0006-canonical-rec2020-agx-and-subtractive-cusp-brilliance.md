# ADR-0006: Canonical Rec.2020 AgX & Pre-Tonescale Subtractive Cusp Brilliance

- **Status**: Accepted
- **Date**: 2026-11-26
- **Deciders**: blikkie, Antigravity
- **Consulted / Impacted Subsystems**: `firstproof-engine/src/color/agx.rs`, `firstproof-engine/shaders/`, `FirstProofApp/Sources/Shaders/Shaders.metal`, `web/src/shaders/`, `android/app/src/main/assets/shaders/`

## Context & Problem Statement
Still photography scenes regularly contain sunlit diffuse pigments (such as vermilion wood or crimson fabric) sitting +1.5 to +3.5 EV above middle gray. On SDR sRGB displays, pure red `[255, 0, 0]` has a physical gamut cusp ceiling of `Y = 0.2126` (21.3% of peak white); mapping sunlit red surfaces strictly along VFX AgX's additive path-to-white (`Y > 0.40`) forces green and blue subpixels on to supply luminance, bleaching rich red pigments into pastel coral/salmon. In addition, our earlier `AgX` port pre-multiplied Blender's Rec.2020 inset matrix by `REC2020_TO_LINEAR_SRGB` and applied `AGX_OUTSET_MATRIX` after 2.2 linearization without converting back to sRGB, compounding highlight wash-out.

## Decision Drivers
- **Photographic Creed**: *"Pure capture. Honest color. Zero digital plastic."* Avoid camera-specific lookup tables, localized HSV memory-color hacks, and multi-frame HDR plastic.
- **Physical & Sensitometric Grounding**: Subtractive pigments and CMY film dyes absorb complementary wavelengths (Beer–Lambert law), carrying lower photopic luminance `Y` and relying on the Helmholtz–Kohlrausch effect for perceived brilliance.
- **Strict Analytical Invariants**: Maintain `f(0) = 0`, `f(1) = 1`, exact neutral-axis identity (`[v, v, v] -> [v, v, v]`), and proven strict monotonicity (`f'(M) > 0`) across `[-10 EV, +6.5 EV]` with bit-level GPU/CPU parity.

## Considered Options
- **Option 1**: Maintain per-camera color calibration profiles / HSV `HueSatMap` highlight tables.
- **Option 2**: Pure canonical Blender 4.0 Rec.2020 AgX + ASC-CDL `Punchy` (`power = 1.35`, `sat = 1.4`) with no subtractive brilliance term.
- **Option 3**: Canonical Rec.2020 AgX + OpenDRT-inspired **Pre-Tonescale Subtractive Cusp Brilliance** computed purely from CIE/ITU-R photopic luminance weights (`Y = 0.2627 R + 0.6780 G + 0.0593 B`) and target sRGB peak primary excitation (`M_srgb`).

## Decision Outcome
Chosen option: **Option 3**, implemented across `agx_tone_map` (pure canonical Rec.2020 `AgX Base`) and `agx_tone_map_vivid` (pre-tonescale subtractive cusp brilliance + canonical `AgX Base` + Zone-V-anchored `Punchy`).

Specifically:
1. **Canonical Rec.2020 AgX Base**: Uses the direct Rec.2020 `AGX_INSET_MATRIX`, evaluates `AGX_OUTSET_MATRIX` in ~2.2-gamma `AgX Base` Rec.2020 space *prior* to `pow(2.2)` linearization, and converts to display space via `REC2020_TO_LINEAR_SRGB` strictly at the terminal step.
2. **Light-Touch Pre-Tonescale Subtractive Cusp Brilliance (`agxToneMapVivid`)**: Defines display gamut cusp deficit `d = clamp(1 - Y / max(M_srgb, 1e-6), 0, 1)` without hue tables, and gently attenuates over-cusp linear Rec.2020 tristimulus values via a Michaelis–Menten highlight shoulder centered at diffuse white (`m0 = 1.00`):
   `c_sub = c * exp(-0.8 * d^3 * M_srgb / (M_srgb + 1.00))`.
   By AM–GM (`max M*m0/(M+m0)^2 = 1/4`), radial monotonicity holds strictly with wide margin (`k = 0.8 << 4.0`).
3. **Gamut-Safe Zone-V Punchy Look in Display sRGB (`agxToneMapVivid`)**: Evaluates `agx_tone_map` (`REC2020_TO_LINEAR_SRGB`) *before* applying the Zone-V-anchored power-odds S-contrast (`x^p / (x^p + (1 - x)^p)`, `p = 1.20`) and Rec.709 chroma restoration (`sat = 1.15`) in ~2.2 display sRGB. Performing chroma restoration after `REC2020_TO_LINEAR_SRGB` prevents out-of-sRGB red saturation from triggering asymmetric negative green cross-talk (`-0.1246 * R` vs. `-0.0182 * R`), eliminating the `G < B` crimson-magenta shift on vermilion reds while preserving exact `{0.0, 0.5, 1.0}` fixed points (`0.18 -> ~0.216` linear / `128 / 255` sRGB).

### Positive Consequences
- Neutral grays/whites (`d = 0`), bright yellows (`d^3 = 0.0004`), foliage (`d^3 = 0.022`), skies, and human skin tones remain natural without digital punch or sodium-vapor channel clipping.
- Sunlit vermilion pigments hold warm red-orange texture (`G > B`) across normal and bright exposures instead of shifting magenta or washing chalky pink, leaving headroom for all 11 film emulsions downstream.

### Negative Consequences & Accepted Trade-offs
- Extreme `+2.5 EV` direct-sun reds roll off softly toward daylight negative film warmth rather than holding deep dark crimson like an HDR+ smartphone JPEG.
- `agxToneMapVivid` remains separate from pure canonical `agxToneMap` (`AgX Base`), which continues un-tweaked for reference telemetry.

## Implementation Links & Code Anchors
- Core Rust implementation: [firstproof-engine/src/color/agx.rs](../../firstproof-engine/src/color/agx.rs)
- Canonical WGSL shaders: [firstproof-engine/shaders/color_science.wgsl](../../firstproof-engine/shaders/color_science.wgsl), [firstproof-engine/shaders/constants.wgsl](../../firstproof-engine/shaders/constants.wgsl)
- Parity & monotonicity verification: [firstproof-core/tests/integration/agx_shader_parity.rs](../../firstproof-core/tests/integration/agx_shader_parity.rs), [firstproof-core/tests/integration/android_shader_parity.rs](../../firstproof-core/tests/integration/android_shader_parity.rs)
