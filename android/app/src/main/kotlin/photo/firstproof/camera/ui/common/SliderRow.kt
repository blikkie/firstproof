package photo.firstproof.camera.ui.common

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.firstproof_core.getSliderSpec
import uniffi.firstproof_core.sliderFormatValue
import uniffi.firstproof_core.sliderValueToNorm
import uniffi.firstproof_engine.AdjustmentId

/**
 * Flat monochrome slider matching `firstproof-linux/ui/style.css`:
 * `3dp` flat track (`#323232` inactive, `#8c8c8c` active) and `12dp` flat `#dcdcdc` thumb.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FlatDarkroomSlider(
    value: Float,
    onValueChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    valueRange: ClosedFloatingPointRange<Float> = 0f..1f,
    steps: Int = 0,
    enabled: Boolean = true,
    onValueChangeFinished: (() -> Unit)? = null
) {
    Slider(
        value = value.coerceIn(valueRange.start, valueRange.endInclusive),
        onValueChange = onValueChange,
        onValueChangeFinished = onValueChangeFinished,
        valueRange = valueRange,
        steps = steps,
        enabled = enabled,
        modifier = modifier,
        thumb = {
            // Outer height >= Material 3's 16.dp TrackHeight min so SliderImpl's TopStart
            // thumb slot adds no slack and the 12.dp circle stays centered on the 3.dp track.
            Box(
                modifier = Modifier
                    .width(12.dp)
                    .height(20.dp),
                contentAlignment = Alignment.Center
            ) {
                Box(
                    modifier = Modifier
                        .size(12.dp)
                        .background(SliderThumbFill.copy(alpha = if (enabled) 1f else 0.4f), CircleShape)
                        .border(1.dp, DarkBackground, CircleShape)
                )
            }
        },
        track = { sliderState ->
            val span = (sliderState.valueRange.endInclusive - sliderState.valueRange.start).coerceAtLeast(1e-6f)
            val fraction = ((sliderState.value - sliderState.valueRange.start) / span).coerceIn(0f, 1f)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(3.dp)
                    .clip(RoundedCornerShape(1.5.dp))
                    .background(SliderTrackInactive)
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(fraction)
                        .height(3.dp)
                        .background(SliderTrackActive.copy(alpha = if (enabled) 1f else 0.4f))
                )
            }
        }
    )
}

/**
 * Normalized `[0.0, 1.0]` develop slider driven strictly by canonical `firstproof-engine`
 * `schema.rs` metadata (`getSliderSpec`, `sliderValueToNorm`, `sliderFormatValue`).
 * Double-tap the header row to reset to the adjustment's canonical/as-shot default.
 */
@Composable
fun SchemaSliderRow(
    id: AdjustmentId,
    value: Float,
    onScrubNorm: (Double) -> Unit,
    onScrubFinished: () -> Unit,
    onReset: () -> Unit,
    modifier: Modifier = Modifier,
    labelOverride: String? = null
) {
    val spec = remember(id) { getSliderSpec(id) }
    val label = labelOverride ?: spec.name.uppercase()
    val norm = sliderValueToNorm(id, value.toDouble()).toFloat().coerceIn(0f, 1f)
    val formatted = sliderFormatValue(id, value.toDouble())

    Column(modifier = modifier.padding(vertical = 4.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .pointerInput(id) {
                    detectTapGestures(onDoubleTap = { onReset() })
                },
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(label, color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
            Text(formatted, color = TextReadout, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        }
        FlatDarkroomSlider(
            value = norm,
            onValueChange = { nextNorm -> onScrubNorm(nextNorm.toDouble()) },
            onValueChangeFinished = onScrubFinished,
            valueRange = 0f..1f
        )
    }
}
