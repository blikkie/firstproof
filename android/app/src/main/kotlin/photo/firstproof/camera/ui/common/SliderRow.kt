package photo.firstproof.camera.ui.common

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.firstproof_core.getSliderSpec
import uniffi.firstproof_core.sliderFormatValue
import uniffi.firstproof_core.sliderValueToNorm
import uniffi.firstproof_engine.AdjustmentId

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
            Text(formatted, color = AccentAmber, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        }
        Slider(
            value = norm,
            onValueChange = { nextNorm -> onScrubNorm(nextNorm.toDouble()) },
            onValueChangeFinished = onScrubFinished,
            valueRange = 0f..1f,
            colors = SliderDefaults.colors(thumbColor = AccentAmber, activeTrackColor = AccentAmber)
        )
    }
}
