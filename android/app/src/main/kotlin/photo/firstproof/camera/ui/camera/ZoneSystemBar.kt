package photo.firstproof.camera.ui.camera

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.core.exposure.MeteringMode
import photo.firstproof.camera.core.exposure.ZoneSystemTelemetry
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.CameraReticleAmber
import photo.firstproof.camera.ui.common.DarkBackground
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextPrimary
import photo.firstproof.camera.ui.common.TextSecondary
import java.util.Locale

private val ZoneRomanLabels = arrayOf("0", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X")

/**
 * Minimalist, non-intrusive live bar display mapping scene radiance across
 * Ansel Adams Zones 0 through X relative to Zone V (18% Middle Grey).
 *
 * Visual Components:
 * - 11 segmented column bins representing Zones 0..X.
 * - Prominent amber anchor marker on Zone V (middle grey).
 * - Live dynamic range indicator ("DR 8.4 EV") and highlight anchor ("HA +2.8 EV").
 * - Dynamic warning chips for true sensor saturation (Zone X) or deep shadow floor (Zone 0).
 * - Interactive tap to cycle through metering modes (Multi-Zone, Center-Weighted, Spot, ETTR).
 */
@Composable
fun ZoneSystemBar(
    telemetry: ZoneSystemTelemetry?,
    meteringMode: MeteringMode,
    onCycleMeteringMode: () -> Unit,
    modifier: Modifier = Modifier
) {
    val dist = telemetry?.zoneDistribution ?: FloatArray(11)
    val maxPop = (dist.maxOrNull() ?: 0.01f).coerceAtLeast(0.01f)

    Column(
        modifier = modifier
            .clip(RoundedCornerShape(6.dp))
            .background(Color.Black.copy(alpha = 0.72f))
            .border(1.dp, Color(0xFF2E2E2E), RoundedCornerShape(6.dp))
            .padding(horizontal = 8.dp, vertical = 6.dp)
    ) {
        // Header Row: Metering Mode Toggle & Telemetry Readouts
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            // Interactive Metering Mode Chip
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(4.dp))
                    .background(Color(0xFF262626))
                    .clickable(onClick = onCycleMeteringMode)
                    .padding(horizontal = 6.dp, vertical = 3.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "METER: ${meteringMode.shortLabel}",
                    color = AccentNeutral,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }

            // Real-Time Dynamic Range & Highlight Anchor
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                if (telemetry != null) {
                    Text(
                        text = "DR ${String.format(Locale.US, "%.1f", telemetry.dynamicRangeEv)} EV",
                        color = TextPrimary,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace
                    )

                    val isHighClipping = telemetry.sensorClipFraction > 0.005f
                    Text(
                        text = if (isHighClipping) "CLIP ⚠️" else "HA ${if (telemetry.highlightAnchorEv >= 0) "+" else ""}${String.format(Locale.US, "%.1f", telemetry.highlightAnchorEv)} EV",
                        color = if (isHighClipping) Color(0xFFFF5252) else AccentNeutral,
                        fontSize = 10.sp,
                        fontWeight = if (isHighClipping) FontWeight.Bold else FontWeight.Normal,
                        fontFamily = FontFamily.Monospace
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(4.dp))

        // 11-Zone Graphic Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(28.dp),
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            verticalAlignment = Alignment.Bottom
        ) {
            for (i in 0 until 11) {
                val pop = dist[i]
                val normalizedHeight = (pop / maxPop).coerceIn(0.08f, 1.0f)
                val animatedHeight by animateFloatAsState(
                    targetValue = normalizedHeight,
                    animationSpec = tween(durationMillis = 100),
                    label = "zoneBarHeight_$i"
                )

                val isMiddleGrey = (i == 5) // Zone V
                val isSensorClip = (i == 10 && telemetry != null && telemetry.sensorClipFraction > 0.005f) // Zone X
                val isShadowFloor = (i == 0 && telemetry != null && telemetry.shadowFloorFraction > 0.05f) // Zone 0

                val barColor = when {
                    isSensorClip -> Color(0xFFFF5252)
                    isShadowFloor -> Color(0xFF78909C)
                    isMiddleGrey -> CameraReticleAmber
                    i >= 8 -> Color.White.copy(alpha = 0.9f)
                    i <= 2 -> Color.White.copy(alpha = 0.35f)
                    else -> Color.White.copy(alpha = 0.65f)
                }

                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Bottom
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .fillMaxHeight(animatedHeight)
                            .clip(RoundedCornerShape(topStart = 2.dp, topEnd = 2.dp))
                            .background(barColor)
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(2.dp))

        // Zone Roman Labels (0..X)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            for (i in 0 until 11) {
                val isMiddleGrey = (i == 5)
                Text(
                    text = ZoneRomanLabels[i],
                    color = if (isMiddleGrey) CameraReticleAmber else TextSecondary,
                    fontSize = 8.sp,
                    fontWeight = if (isMiddleGrey) FontWeight.Bold else FontWeight.Normal,
                    fontFamily = FontFamily.Monospace
                )
            }
        }
    }
}
