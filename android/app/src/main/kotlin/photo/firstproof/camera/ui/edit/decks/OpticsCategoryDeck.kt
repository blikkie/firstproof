package photo.firstproof.camera.ui.edit.decks

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.SchemaSliderRow
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextPrimary
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.MainScreenViewModel
import photo.firstproof.camera.ui.main.onSliderReset
import photo.firstproof.camera.ui.main.onSliderScrubFinished
import photo.firstproof.camera.ui.main.onSliderScrubNorm
import photo.firstproof.camera.ui.main.toggleChromaticAberration
import photo.firstproof.camera.ui.main.toggleDistortionCorrection
import photo.firstproof.camera.ui.main.toggleVignettingCorrection
import uniffi.firstproof_engine.AdjustmentId

@Composable
fun OpticsCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    val coeffs = state.activeLensCoefficients
    val hasDistortion = coeffs?.hasDistortion == true
    val hasTca = coeffs?.hasTca == true
    val hasVignetting = coeffs?.hasVignetting == true

    val distortionOn = state.activeEdits.lensCorrectionEnabled
    val tcaOn = state.activeEdits.tcaCorrectionEnabled
    val vignettingOn = state.activeEdits.vignettingCorrectionEnabled

    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Text("LENS CORRECTIONS", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(10.dp))

        OpticsToggleCard(
            title = "Geometric Distortion",
            subtitle = when {
                !hasDistortion -> "Uncalibrated: no Lensfun distortion profile."
                distortionOn -> "Active: ${coeffs.distortionModel.uppercase()} rectilinear calibration."
                else -> "Bypass: Unaltered optical projection."
            },
            isCalibrated = hasDistortion,
            isActive = distortionOn,
            onClick = { viewModel.toggleDistortionCorrection() }
        )

        Spacer(modifier = Modifier.height(8.dp))

        OpticsToggleCard(
            title = "Color Fringe Correction",
            subtitle = when {
                !hasTca -> "Uncalibrated: use Longitudinal Defringe below."
                tcaOn -> "Active: Lateral chromatic aberration suppression."
                else -> "Bypass: Natural optical dispersion."
            },
            isCalibrated = hasTca,
            isActive = tcaOn,
            onClick = { viewModel.toggleChromaticAberration() }
        )

        Spacer(modifier = Modifier.height(8.dp))

        OpticsToggleCard(
            title = "Optical Vignetting",
            subtitle = when {
                !hasVignetting -> "Uncalibrated: no Lensfun vignetting profile."
                vignettingOn -> "Active: Peripheral light falloff compensation."
                else -> "Bypass: Natural optical barrel falloff."
            },
            isCalibrated = hasVignetting,
            isActive = vignettingOn,
            onClick = { viewModel.toggleVignettingCorrection() }
        )

        Spacer(modifier = Modifier.height(14.dp))
        Text("CALIBRATION TELEMETRY", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(8.dp))

        val matchedProfile = coeffs?.matchedModel?.trim()?.takeIf { it.isNotEmpty() }
        val lensLabel = matchedProfile?.let { "Profile: $it" }
            ?: state.activeExif?.lensModel?.trim()?.takeIf { it.isNotEmpty() }
            ?: state.activeExif?.cameraModel?.trim()?.takeIf { it.isNotEmpty() }
            ?: "No Lens Profile"
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            Text(
                text = lensLabel,
                color = TextPrimary,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            if (matchedProfile != null) {
                CalibrationTelemetryRow(
                    label = "DISTORTION",
                    value = if (hasDistortion) coeffs.distortionModel.uppercase() else "None"
                )
                CalibrationTelemetryRow(
                    label = "LATERAL CA",
                    value = if (hasTca) "Calibrated" else "Uncalibrated (Use Defringe)"
                )
                CalibrationTelemetryRow(
                    label = "VIGNETTING",
                    value = if (hasVignetting) "Calibrated" else "Uncalibrated"
                )
            } else {
                CalibrationTelemetryRow(
                    label = "STATUS",
                    value = "No Lensfun profile found"
                )
            }
        }

        Spacer(modifier = Modifier.height(14.dp))
        Text("LONGITUDINAL DEFRINGE", color = TextSecondary, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        Spacer(modifier = Modifier.height(6.dp))
        SchemaSliderRow(
            id = AdjustmentId.DEFRINGE_AMOUNT,
            value = state.activeEdits.defringeAmount,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.DEFRINGE_AMOUNT, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.DEFRINGE_AMOUNT) }
        )
        Text(
            text = "Suppresses axial purple/magenta fringing along high-contrast edges.",
            color = TextSecondary,
            fontSize = 10.sp
        )

        Spacer(modifier = Modifier.height(10.dp))
        Text(
            text = "Lens calibration data from Lensfun (CC-BY-SA 3.0).",
            color = TextSecondary.copy(alpha = 0.75f),
            fontSize = 10.sp
        )
    }
}

@Composable
private fun OpticsToggleCard(
    title: String,
    subtitle: String,
    isCalibrated: Boolean,
    isActive: Boolean,
    onClick: () -> Unit
) {
    val badgeText = when {
        !isCalibrated -> "N/A"
        isActive -> "ON"
        else -> "OFF"
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .alpha(if (isCalibrated) 1.0f else 0.48f)
            .clip(RoundedCornerShape(8.dp))
            .background(SurfaceDark)
            .clickable(enabled = isCalibrated, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                color = Color.White,
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = subtitle,
                color = TextSecondary,
                fontSize = 11.sp
            )
        }
        Text(
            text = badgeText,
            color = if (isCalibrated && isActive) AccentNeutral else Color.Gray,
            fontSize = 12.sp,
            fontWeight = FontWeight.Bold,
            fontFamily = FontFamily.Monospace,
            modifier = Modifier
                .padding(start = 12.dp)
                .clip(RoundedCornerShape(4.dp))
                .background(if (isCalibrated && isActive) Color(0xFF333333) else Color(0xFF222222))
                .padding(horizontal = 10.dp, vertical = 6.dp)
        )
    }
}

@Composable
private fun CalibrationTelemetryRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            text = label,
            color = TextSecondary,
            fontSize = 10.sp,
            fontFamily = FontFamily.Monospace
        )
        Text(
            text = value,
            color = TextPrimary,
            fontSize = 10.sp,
            fontFamily = FontFamily.Monospace
        )
    }
}
