package photo.firstproof.camera.ui.edit.decks

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.AccentNeutral
import photo.firstproof.camera.ui.common.PickGreen
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextPrimary
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.*
import uniffi.firstproof_core.ImageMetadata
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Inspector deck for inspecting optical & sensor EXIF metadata and editing
 * archival IPTC metadata (Title, Description, Creator, Copyright, Keywords)
 * with non-destructive persistence to canonical companion XMP sidecars.
 */
@Composable
fun MetadataCategoryDeck(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    val currentItem = state.selectedCullingItem
    val exif = state.activeExif
    val meta = state.activeMetadata

    var title by remember { mutableStateOf(meta?.title ?: "") }
    var description by remember { mutableStateOf(meta?.description ?: "") }
    var creator by remember { mutableStateOf(meta?.creator ?: "") }
    var copyright by remember { mutableStateOf(meta?.copyright ?: "") }
    var keywordsText by remember { mutableStateOf(meta?.keywords?.joinToString(", ") ?: "") }
    var saveStatus by remember { mutableStateOf<String?>(null) }

    // Keep fields synchronized when active capture or record changes
    LaunchedEffect(currentItem?.stem, meta) {
        title = meta?.title ?: ""
        description = meta?.description ?: ""
        creator = meta?.creator ?: ""
        copyright = meta?.copyright ?: ""
        keywordsText = meta?.keywords?.joinToString(", ") ?: ""
        saveStatus = null
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(bottom = 16.dp)
    ) {
        // --- SECTION 1: OPTICAL & SENSOR CAPTURE SPECS ---
        Text(
            text = "OPTICAL & SENSOR CAPTURE SPECS",
            color = TextSecondary,
            fontSize = 11.sp,
            fontWeight = FontWeight.Bold,
            fontFamily = FontFamily.Monospace
        )
        Spacer(modifier = Modifier.height(8.dp))

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(SurfaceDark)
                .padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            MetadataSpecRow("CAMERA", formatCameraDisplay(exif))
            MetadataSpecRow("LENS", formatLensDisplay(exif))
            MetadataSpecRow("RECIPE", formatRecipeDisplay(exif))

            if (currentItem != null) {
                val dateStr = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US).format(Date(currentItem.timestamp))
                MetadataSpecRow("CAPTURED", dateStr)

                val dngSizeMb = if (currentItem.dngFile.exists()) {
                    String.format(Locale.US, "%.1f MB", currentItem.dngFile.length() / (1024.0 * 1024.0))
                } else "N/A"
                MetadataSpecRow("RAW FILE", "${currentItem.dngFile.name} ($dngSizeMb)")
            }

            if (exif?.latitude != null && exif.longitude != null) {
                val latStr = String.format(Locale.US, "%.4f° %s", kotlin.math.abs(exif.latitude!!), if (exif.latitude!! >= 0) "N" else "S")
                val lonStr = String.format(Locale.US, "%.4f° %s", kotlin.math.abs(exif.longitude!!), if (exif.longitude!! >= 0) "E" else "W")
                MetadataSpecRow("GPS LOCATION", "$latStr, $lonStr")
            }
        }

        Spacer(modifier = Modifier.height(16.dp))

        // --- SECTION 2: ARCHIVAL IPTC METADATA (EDITABLE) ---
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "IPTC ARCHIVAL METADATA",
                color = TextSecondary,
                fontSize = 11.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )

            if (saveStatus != null) {
                Text(
                    text = saveStatus!!,
                    color = PickGreen,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }
        }
        Spacer(modifier = Modifier.height(8.dp))

        OutlinedTextField(
            value = title,
            onValueChange = { title = it },
            label = { Text("TITLE", color = TextSecondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace) },
            modifier = Modifier.fillMaxWidth(),
            textStyle = TextStyle(color = TextPrimary, fontSize = 12.sp, fontFamily = FontFamily.Monospace),
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = AccentNeutral,
                unfocusedBorderColor = Color(0xFF333333),
                focusedLabelColor = AccentNeutral,
                unfocusedLabelColor = TextSecondary,
                cursorColor = AccentNeutral
            ),
            singleLine = true
        )

        Spacer(modifier = Modifier.height(8.dp))

        OutlinedTextField(
            value = description,
            onValueChange = { description = it },
            label = { Text("CAPTION / DESCRIPTION", color = TextSecondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace) },
            modifier = Modifier.fillMaxWidth(),
            textStyle = TextStyle(color = TextPrimary, fontSize = 12.sp, fontFamily = FontFamily.Monospace),
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = AccentNeutral,
                unfocusedBorderColor = Color(0xFF333333),
                focusedLabelColor = AccentNeutral,
                unfocusedLabelColor = TextSecondary,
                cursorColor = AccentNeutral
            ),
            maxLines = 3
        )

        Spacer(modifier = Modifier.height(8.dp))

        OutlinedTextField(
            value = creator,
            onValueChange = { creator = it },
            label = { Text("CREATOR / PHOTOGRAPHER", color = TextSecondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace) },
            modifier = Modifier.fillMaxWidth(),
            textStyle = TextStyle(color = TextPrimary, fontSize = 12.sp, fontFamily = FontFamily.Monospace),
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = AccentNeutral,
                unfocusedBorderColor = Color(0xFF333333),
                focusedLabelColor = AccentNeutral,
                unfocusedLabelColor = TextSecondary,
                cursorColor = AccentNeutral
            ),
            singleLine = true
        )

        Spacer(modifier = Modifier.height(8.dp))

        OutlinedTextField(
            value = copyright,
            onValueChange = { copyright = it },
            label = { Text("COPYRIGHT NOTICE", color = TextSecondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace) },
            modifier = Modifier.fillMaxWidth(),
            textStyle = TextStyle(color = TextPrimary, fontSize = 12.sp, fontFamily = FontFamily.Monospace),
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = AccentNeutral,
                unfocusedBorderColor = Color(0xFF333333),
                focusedLabelColor = AccentNeutral,
                unfocusedLabelColor = TextSecondary,
                cursorColor = AccentNeutral
            ),
            singleLine = true
        )

        Spacer(modifier = Modifier.height(8.dp))

        OutlinedTextField(
            value = keywordsText,
            onValueChange = { keywordsText = it },
            label = { Text("KEYWORDS (COMMA SEPARATED)", color = TextSecondary, fontSize = 10.sp, fontFamily = FontFamily.Monospace) },
            modifier = Modifier.fillMaxWidth(),
            textStyle = TextStyle(color = TextPrimary, fontSize = 12.sp, fontFamily = FontFamily.Monospace),
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = AccentNeutral,
                unfocusedBorderColor = Color(0xFF333333),
                focusedLabelColor = AccentNeutral,
                unfocusedLabelColor = TextSecondary,
                cursorColor = AccentNeutral
            ),
            singleLine = true
        )

        Spacer(modifier = Modifier.height(14.dp))

        // Save Button
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(6.dp))
                .background(Color(0xFF2A2A2A))
                .border(1.dp, AccentNeutral, RoundedCornerShape(6.dp))
                .clickable(enabled = currentItem != null) {
                    val kwList = keywordsText
                        .split(",")
                        .map { it.trim() }
                        .filter { it.isNotEmpty() }
                    viewModel.updateMetadata(
                        title = title.ifBlank { null },
                        description = description.ifBlank { null },
                        creator = creator.ifBlank { null },
                        copyright = copyright.ifBlank { null },
                        keywords = kwList
                    )
                    saveStatus = "SAVED TO XMP"
                }
                .padding(vertical = 12.dp),
            contentAlignment = Alignment.Center
        ) {
            Text(
                text = "SAVE TO XMP SIDECAR",
                color = AccentNeutral,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
        }
    }
}

@Composable
private fun MetadataSpecRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            text = label,
            color = TextSecondary,
            fontSize = 10.sp,
            fontWeight = FontWeight.Bold,
            fontFamily = FontFamily.Monospace,
            modifier = Modifier.padding(end = 8.dp)
        )
        Text(
            text = value,
            color = TextPrimary,
            fontSize = 11.sp,
            fontFamily = FontFamily.Monospace
        )
    }
}

internal fun formatCameraDisplay(exif: ImageMetadata?): String {
    return exif?.cameraModel?.trim()?.takeIf { it.isNotEmpty() } ?: "Unknown Camera"
}

internal fun formatLensDisplay(exif: ImageMetadata?): String {
    return exif?.lensModel?.trim()?.takeIf { it.isNotEmpty() } ?: "—"
}

internal fun formatRecipeDisplay(exif: ImageMetadata?): String {
    val shutter = exif?.shutterSpeed?.trim()?.takeIf { it.isNotEmpty() } ?: "—"
    val aperture = exif?.aperture?.let { "f/${String.format(Locale.US, "%.1f", it)}" } ?: "—"
    val iso = exif?.iso?.let { "ISO $it" } ?: "—"
    val focal = exif?.focalLength?.let { "${String.format(Locale.US, "%.1f", it)}mm" } ?: "—"
    return "$shutter · $aperture · $iso · $focal"
}
