package photo.firstproof.camera.ui.camera.pro

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.ActiveBorder
import photo.firstproof.camera.ui.common.ActiveSurface
import photo.firstproof.camera.ui.common.CardSurface
import photo.firstproof.camera.ui.common.DarkBackground
import photo.firstproof.camera.ui.common.SubtleBorder
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextPrimary
import photo.firstproof.camera.ui.common.TextSecondary

@Composable
fun ProTabPill(
    title: String,
    isSelected: Boolean,
    isManualOverride: Boolean = false,
    uiRotationAngle: Float = 0f,
    onClick: () -> Unit
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(if (isSelected) ActiveSurface else SurfaceDark)
            .border(
                width = 1.dp,
                color = if (isSelected) ActiveBorder else if (isManualOverride) ActiveBorder.copy(alpha = 0.5f) else SubtleBorder,
                shape = RoundedCornerShape(6.dp)
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 5.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            text = title,
            color = if (isSelected || isManualOverride) AccentNeutral else TextSecondary,
            fontSize = 10.sp,
            fontWeight = if (isSelected || isManualOverride) FontWeight.Bold else FontWeight.Normal,
            fontFamily = FontFamily.Monospace,
            modifier = Modifier.rotate(uiRotationAngle)
        )
    }
}

@Composable
fun ProDialChip(
    label: String,
    isSelected: Boolean,
    uiRotationAngle: Float = 0f,
    onClick: () -> Unit
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(if (isSelected) AccentNeutral else CardSurface)
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 6.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            text = label,
            color = if (isSelected) DarkBackground else TextPrimary,
            fontSize = 11.sp,
            fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
            fontFamily = FontFamily.Monospace,
            modifier = Modifier.rotate(uiRotationAngle)
        )
    }
}
