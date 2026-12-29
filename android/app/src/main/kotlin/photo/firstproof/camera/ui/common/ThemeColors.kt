package photo.firstproof.camera.ui.common

import androidx.compose.ui.graphics.Color

/**
 * Neutral slate darkroom palette aligned with `firstproof-linux/ui/style.css`:
 * - Achromatic charcoal surfaces (`#181818` stage, `#1e1e1e` panel, `#242424` card)
 * - Flat monochrome controls and crisp silver active highlights (`#e2e2e2` / `#dcdcdc`)
 * - Color reserved strictly for semantic triage, clipping warnings, and camera AF/Zone V cues
 */
val DarkBackground = Color(0xFF181818)
val InstrumentSurface = Color(0xFF161616)
val SurfaceDark = Color(0xFF1E1E1E)
val CardSurface = Color(0xFF242424)
val ActiveSurface = Color(0xFF2D2D2D)
val ElevatedSurface = Color(0xFF343434)
val SubtleBorder = Color(0xFF2E2E2E)
val ActiveBorder = Color(0xFFDCDCDC)
val AccentNeutral = Color(0xFFE2E2E2)

val TextPrimary = Color(0xFFE8E8E8)
val TextBody = Color(0xFFD8D8D8)
val TextReadout = Color(0xFFB4B4B4)
val TextSecondary = Color(0xFF8C8C8C)

val SliderTrackInactive = Color(0xFF323232)
val SliderTrackActive = Color(0xFF8C8C8C)
val SliderThumbFill = Color(0xFFDCDCDC)

// Semantic culling triage & clipping warning colors
val PickGreen = Color(0xFF9ED9AF)
val PickGreenBg = Color(0xFF1F3326)
val RejectRed = Color(0xFFDF9F9F)
val RejectRedBg = Color(0xFF362121)
val WarningAmber = Color(0xFFF0A878)
val WarningAmberBg = Color(0xFF36221B)

// Restrained optical cue reserved exclusively for Camera AF reticle & Zone V line
val CameraReticleAmber = Color(0xFFE0B45C)
