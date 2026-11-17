package photo.firstproof.camera.core.exposure

/**
 * Sensitometric Metering Modes for First Proof Android Camera:
 * - MULTI_ZONE: Evaluative matrix metering dividing the active sensor frame into a 5x5 grid with highlight protection.
 * - CENTER_WEIGHTED: Classical optical center-weighted metering (60% center oval, 40% peripheral falloff).
 * - SPOT: Snapped to active tap-to-focus reticle (tight 3.5% center box) or center of frame.
 * - HIGHLIGHT_WEIGHTED: Sensor Highlight Anchor (ETTR) - anchors 99.5th percentile of textured highlights
 *   directly under the sensor's [LinearResponseLimit] (typically 0.95-0.98), preventing well saturation
 *   and allowing AgX filmic shoulder compression to preserve authentic highlight detail.
 */
enum class MeteringMode(val label: String, val shortLabel: String) {
    MULTI_ZONE("Multi-Zone Evaluative", "MULTI"),
    CENTER_WEIGHTED("Center-Weighted", "CENTER"),
    SPOT("Spot Metering", "SPOT"),
    HIGHLIGHT_WEIGHTED("Highlight-Weighted (ETTR)", "ETTR")
}
