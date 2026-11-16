package photo.firstproof.camera.ui.common

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.core.exposure.ColorTemperature
import java.util.Locale
import kotlin.math.roundToInt

@Composable
fun SliderRow(
    label: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    unit: String = "",
    precision: Int = 2,
    onValueChange: (Float) -> Unit
) {
    Column(modifier = Modifier.padding(vertical = 4.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(label, color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
            val formatted = if (precision == 0) {
                "${if (value > 0f) "+" else ""}${value.roundToInt()}$unit"
            } else {
                "${if (value > 0f && unit == " EV") "+" else ""}${String.format(Locale.US, "%.${precision}f", value)}$unit"
            }
            Text(formatted, color = AccentAmber, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        }
        Slider(
            value = value,
            onValueChange = {
                val quantized = if (precision == 0) {
                    it.roundToInt().toFloat()
                } else if (precision == 1) {
                    (it * 10f).roundToInt() / 10f
                } else {
                    (it * 20f).roundToInt() / 20f
                }
                onValueChange(quantized)
            },
            valueRange = range,
            colors = SliderDefaults.colors(thumbColor = AccentAmber, activeTrackColor = AccentAmber)
        )
    }
}

@Composable
fun TemperatureSliderRow(
    label: String,
    kelvin: Float,
    onValueChange: (Float) -> Unit
) {
    val miredPos = ColorTemperature.kelvinToMiredNorm(kelvin.toDouble())
    Column(modifier = Modifier.padding(vertical = 4.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(label, color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
            Text("${kelvin.toInt()} K", color = AccentAmber, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        }
        Slider(
            value = miredPos,
            onValueChange = { norm ->
                val newK = ColorTemperature.miredNormToKelvin(norm).toFloat()
                onValueChange(newK)
            },
            valueRange = 0.0f..1.0f,
            colors = SliderDefaults.colors(thumbColor = AccentAmber, activeTrackColor = AccentAmber)
        )
    }
}
