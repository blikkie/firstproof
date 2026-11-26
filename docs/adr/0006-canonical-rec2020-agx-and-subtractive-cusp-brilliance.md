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
2. **Pre-Tonescale Subtractive Cusp Brilliance (`agxToneMapVivid`)**: Defines display gamut cusp deficit `d = clamp(1 - Y / max(M_srgb, 1e-6), 0, 1)` without hue tables, and attenuates linear Rec.2020 tristimulus values via a first-order Michaelis–Menten highlight shoulder gate:
   `c_sub = c * exp(-3.0 * d^3 * M_srgb / (M_srgb + 0.60))`.
   By AM–GM (`max M*m0/(M+m0)^2 = 1/4`), radial monotonicity holds strictly for all `k < 4.0` (`f'(M) >= 0.25 * exp(-3.0) > 0`).
3. **Zone-V-Anchored Power-Odds Contrast (`agxToneMapVivid`)**: Applies `x^p / (x^p + (1 - x)^p)` (`p = 1.30`) and wide-gamut chroma (`sat = 1.35`) in `AgX Base` Rec.2020 space, preserving exact fixed points `{0.0, 0.5, 1.0}` so `0.18` middle gray stays calibrated at Ansel Adams Zone V (`~0.216` linear / `128 / 255` display sRGB) rather than dropping `-0.77 EV` under an unanchored power curve.

### Positive Consequences
- Neutral grays/whites (`d = 0`), bright yellows (`d^3 = 0.0004`), foliage (`d^3 = 0.022`), and human skin tones across Monk Skin Tone 1–10 (`d^3 <= 0.033`, portrait frame 90th-percentile `dE < 0.5`) remain untouched.
- Over-cusp sunlit reds (`d ~ 0.67–0.79`) retain natural subtractive pigment density and surface wood/fabric texture near the sRGB red cusp without neon clipping or camera-profile maintenance.

### Negative Consequences & Accepted Trade-offs
- Bright saturated cyan/blue skies (`d ~ 0.45`) deepen slightly (~1.5–2.0 `dE`, comparable to a mild optical polarizer).
- `agxToneMapVivid` intentionally diverges from un-attenuated CGI `AgX Punchy` on over-exposed narrow-band red/blue primaries (`> +1.5 EV`), whereas `agxToneMap` remains pure canonical `AgX Base`.

## Implementation Links & Code Anchors
- Core Rust implementation: [firstproof-engine/src/color/agx.rs](../../firstproof-engine/src/color/agx.rs)
- Canonical WGSL shaders: [firstproof-engine/shaders/color_science.wgsl](../../firstproof-engine/shaders/color_science.wgsl), [firstproof-engine/shaders/constants.wgsl](../../firstproof-engine/shaders/constants.wgsl)
- Parity & monotonicity verification: [firstproof-core/tests/agx_shader_parity.rs](../../firstproof-core/tests/agx_shader_parity.rs), [firstproof-core/tests/android_shader_parity.rs](../../firstproof-core/tests/android_shader_parity.rs)
