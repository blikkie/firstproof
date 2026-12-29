package photo.firstproof.camera.ui.edit.decks

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.core.darkroom.CropOverlayMath
import photo.firstproof.camera.core.darkroom.NormalizedCropRect
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.DarkBackground
import photo.firstproof.camera.ui.common.SchemaSliderRow
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.MainScreenViewModel
import photo.firstproof.camera.ui.main.commitCropGesture
import photo.firstproof.camera.ui.main.flipCropOrientation
import photo.firstproof.camera.ui.main.onSliderReset
import photo.firstproof.camera.ui.main.onSliderScrubFinished
import photo.firstproof.camera.ui.main.onSliderScrubNorm
import photo.firstproof.camera.ui.main.resetCropAndGeometry
import photo.firstproof.camera.ui.main.rotateClockwise
import photo.firstproof.camera.ui.main.rotateCounterClockwise
import photo.firstproof.camera.ui.main.selectCropAspectPreset
import photo.firstproof.camera.ui.main.toggleCropConstrain
import photo.firstproof.camera.ui.main.toggleFlipHorizontal
import photo.firstproof.camera.ui.main.toggleFlipVertical
import uniffi.firstproof_engine.AdjustmentId
import uniffi.firstproof_engine.CropAspectRatioPreset

private val CROP_PRESETS = listOf(
    CropAspectRatioPreset.ORIGINAL,
    CropAspectRatioPreset.FREEFORM,
    CropAspectRatioPreset.SQUARE,
    CropAspectRatioPreset.FOUR_THREE,
    CropAspectRatioPreset.THREE_TWO,
    CropAspectRatioPreset.SIXTEEN_NINE
)

@Composable
fun CropCategoryDeck(viewModel: MainScreenViewModel, state: AppUiState) {
    val edits = state.activeEdits
    val texW = if (state.activeImageWidth > 0) state.activeImageWidth else 4000
    val texH = if (state.activeImageHeight > 0) state.activeImageHeight else 3000
    val displayAspect = CropOverlayMath.displayAspectRatio(texW, texH, edits.rotation)
    val sensorCrop = NormalizedCropRect(edits.cropLeft, edits.cropTop, edits.cropRight, edits.cropBottom)
    val displayCrop = CropOverlayMath.sensorToDisplay(
        sensorCrop,
        edits.rotation,
        edits.flipHorizontal,
        edits.flipVertical
    )
    val isPortrait = CropOverlayMath.isCropPortrait(displayCrop, displayAspect)
    val hasCropModifications = !sensorCrop.isFullFrame || edits.cropAngle != 0.0f || !edits.cropConstrain

    Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "CROP & GEOMETRY",
                color = TextSecondary,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    text = "RESET",
                    color = if (hasCropModifications) Color.White else TextSecondary,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(SurfaceDark)
                        .border(1.dp, Color(0xFF333333), RoundedCornerShape(4.dp))
                        .clickable { viewModel.resetCropAndGeometry() }
                        .padding(horizontal = 10.dp, vertical = 4.dp)
                )
                Text(
                    text = "DONE",
                    color = DarkBackground,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(4.dp))
                        .background(AccentNeutral)
                        .clickable {
                            viewModel.commitCropGesture()
                            viewModel.exitCropMode()
                        }
                        .padding(horizontal = 10.dp, vertical = 4.dp)
                )
            }
        }

        Spacer(modifier = Modifier.height(6.dp))

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            OrientationActionButton(
                label = "CCW 90°",
                isActive = false,
                modifier = Modifier.weight(1f),
                onClick = { viewModel.rotateCounterClockwise() }
            )
            OrientationActionButton(
                label = "CW 90°",
                isActive = false,
                modifier = Modifier.weight(1f),
                onClick = { viewModel.rotateClockwise() }
            )
            OrientationActionButton(
                label = "FLIP H",
                isActive = edits.flipHorizontal,
                modifier = Modifier.weight(1f),
                onClick = { viewModel.toggleFlipHorizontal() }
            )
            OrientationActionButton(
                label = "FLIP V",
                isActive = edits.flipVertical,
                modifier = Modifier.weight(1f),
                onClick = { viewModel.toggleFlipVertical() }
            )
        }

        Spacer(modifier = Modifier.height(8.dp))

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "ASPECT RATIO",
                color = TextSecondary,
                fontSize = 10.sp,
                fontFamily = FontFamily.Monospace
            )
            Text(
                text = "FLIP ASPECT",
                color = AccentNeutral,
                fontSize = 10.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier
                    .clip(RoundedCornerShape(4.dp))
                    .background(SurfaceDark)
                    .border(1.dp, Color(0xFF333333), RoundedCornerShape(4.dp))
                    .clickable { viewModel.flipCropOrientation() }
                    .padding(horizontal = 8.dp, vertical = 3.dp)
            )
        }
        Spacer(modifier = Modifier.height(5.dp))
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            CROP_PRESETS.forEach { preset ->
                val isSelected = state.cropAspectPreset == preset
                val label = CropOverlayMath.presetDisplayLabel(preset, isPortrait)
                Text(
                    text = label,
                    color = if (isSelected) AccentNeutral else Color.White,
                    fontSize = 11.sp,
                    fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (isSelected) Color(0xFF2C2C2C) else SurfaceDark)
                        .border(
                            width = 1.dp,
                            color = if (isSelected) AccentNeutral else Color(0xFF333333),
                            shape = RoundedCornerShape(6.dp)
                        )
                        .clickable { viewModel.selectCropAspectPreset(preset) }
                        .padding(horizontal = 11.dp, vertical = 6.dp)
                )
            }
        }

        Spacer(modifier = Modifier.height(6.dp))

        SchemaSliderRow(
            id = AdjustmentId.CROP_ANGLE,
            value = edits.cropAngle,
            onScrubNorm = { viewModel.onSliderScrubNorm(AdjustmentId.CROP_ANGLE, it) },
            onScrubFinished = { viewModel.onSliderScrubFinished() },
            onReset = { viewModel.onSliderReset(AdjustmentId.CROP_ANGLE) }
        )

        Spacer(modifier = Modifier.height(6.dp))

        DeckToggleRow(
            title = "Constrain Crop",
            subtitle = "Auto-scale frame to eliminate blank corners when straightening.",
            checked = edits.cropConstrain,
            onToggle = { viewModel.toggleCropConstrain() }
        )
    }
}

@Composable
private fun OrientationActionButton(
    label: String,
    isActive: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit
) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(6.dp))
            .background(if (isActive) Color(0xFF2C2C2C) else SurfaceDark)
            .border(
                width = 1.dp,
                color = if (isActive) AccentNeutral else Color(0xFF333333),
                shape = RoundedCornerShape(6.dp)
            )
            .clickable { onClick() }
            .padding(vertical = 6.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            text = label,
            color = if (isActive) AccentNeutral else Color.White,
            fontSize = 11.sp,
            fontWeight = FontWeight.Bold,
            fontFamily = FontFamily.Monospace,
            textAlign = TextAlign.Center
        )
    }
}
