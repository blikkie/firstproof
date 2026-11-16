package photo.firstproof.camera.ui.camera

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import photo.firstproof.camera.ui.common.AccentAmber

/**
 * Mechanical rangefinder shutter button with an integrated processing ring.
 *
 * In neutral state:
 *   - Pristine white mechanical boundary ring with classic amber release button.
 *
 * In capturing / processing state:
 *   - Subtle spinning progress ring indicator in [AccentAmber] around the inner release core,
 *     giving responsive tactile feedback that exposure capture or sensor DNG pipeline
 *     is processing, without obscuring or cluttering the camera composition.
 */
@Composable
fun TactileShutterButton(
    isCapturing: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 80.dp
) {
    Box(
        modifier = modifier
            .size(size)
            .border(3.dp, Color.White, CircleShape)
            .padding(4.dp),
        contentAlignment = Alignment.Center
    ) {
        if (isCapturing) {
            CircularProgressIndicator(
                modifier = Modifier.fillMaxSize(),
                color = AccentAmber,
                strokeWidth = 3.dp,
                trackColor = Color.White.copy(alpha = 0.15f)
            )
        }

        Box(
            modifier = Modifier
                .fillMaxSize(if (isCapturing) 0.72f else 0.88f)
                .clip(CircleShape)
                .background(if (isCapturing) AccentAmber.copy(alpha = 0.5f) else AccentAmber)
                .clickable(enabled = !isCapturing) { onClick() }
        )
    }
}
