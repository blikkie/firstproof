package photo.firstproof.camera.ui.edit

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.AccentAmber
import photo.firstproof.camera.ui.common.DarkBackground
import photo.firstproof.camera.ui.common.SurfaceDark
import photo.firstproof.camera.ui.common.TextSecondary
import photo.firstproof.camera.ui.edit.decks.ColorCategoryDeck
import photo.firstproof.camera.ui.edit.decks.CropCategoryDeck
import photo.firstproof.camera.ui.edit.decks.DetailCategoryDeck
import photo.firstproof.camera.ui.edit.decks.MediaCategoryDeck
import photo.firstproof.camera.ui.edit.decks.MetadataCategoryDeck
import photo.firstproof.camera.ui.edit.decks.OpticsCategoryDeck
import photo.firstproof.camera.ui.edit.decks.ToneCategoryDeck
import photo.firstproof.camera.ui.edit.decks.ToneCurveDeck
import photo.firstproof.camera.ui.main.AppMode
import photo.firstproof.camera.ui.main.AppUiState
import photo.firstproof.camera.ui.main.EditCategory
import photo.firstproof.camera.ui.main.MainScreenViewModel

@Composable
fun EditView(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        val isLandscape = maxWidth > maxHeight
        if (isLandscape) {
            LandscapeEditLayout(viewModel, state)
        } else {
            PortraitEditLayout(viewModel, state)
        }
    }
}

@Composable
fun PortraitEditLayout(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    val currentItem = state.selectedCullingItem
    val items = state.cullingItems
    val currentIndex = if (currentItem != null) items.indexOfFirst { it.stem == currentItem.stem } else -1
    val indexLabel = if (items.isNotEmpty() && currentIndex >= 0) " [${currentIndex + 1}/${items.size}]" else ""

    Column(modifier = Modifier.fillMaxSize()) {
        // Top Inspector Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(SurfaceDark)
                .statusBarsPadding()
                .padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "DARKROOM$indexLabel",
                    color = AccentAmber,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
            }

            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(
                    onClick = { viewModel.resetAllEdits() },
                    enabled = currentItem != null
                ) {
                    Text(
                        text = "RESET",
                        color = if (currentItem != null) Color.White else TextSecondary,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                }

                TextButton(
                    onClick = { viewModel.setExportSheetOpen(true) },
                    enabled = currentItem != null && !state.isSharingProof
                ) {
                    Text(
                        text = if (state.isSharingProof) "SHARING..." else "SHARE",
                        color = if (currentItem != null) AccentAmber else TextSecondary,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                }

                TextButton(onClick = { viewModel.setAppMode(AppMode.CAMERA) }) {
                    Text("CAMERA", color = Color.White, fontFamily = FontFamily.Monospace)
                }
            }
        }

        // Top Interactive Darkroom Canvas
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(if (state.isHistogramExpanded) 0.40f else 0.46f)
                .background(Color.Black)
        ) {
            DarkroomCanvas(
                item = currentItem,
                activeEdits = state.activeEdits,
                isClippingOverlayActive = state.isClippingOverlayActive,
                onNavigateNext = { viewModel.selectNextCullingItem() },
                onNavigatePrevious = { viewModel.selectPreviousCullingItem() },
                onQuickPick = { viewModel.setCullingStatus("PICK") },
                onQuickReject = { viewModel.setCullingStatus("REJECT") },
                onRawPreviewLoaded = { stem, record -> viewModel.onRawPreviewLoaded(stem, record) }
            )
        }

        DarkroomHistogramBar(
            record = state.histogramRecord,
            isExpanded = state.isHistogramExpanded,
            isClippingOverlayActive = state.isClippingOverlayActive,
            onToggleExpanded = { viewModel.toggleHistogramExpanded() },
            onToggleClippingOverlay = { viewModel.toggleClippingOverlay() }
        )

        // Tactile Culling Action Bar (Pick / Reject & 1..5 Stars)
        CullingActionBar(
            item = currentItem,
            onSetRating = { rating -> viewModel.setCullingRating(rating) },
            onSetStatus = { status -> viewModel.setCullingStatus(status) }
        )

        // Contact Sheet Filmstrip Bar
        FilmstripBar(
            items = items,
            selectedItem = currentItem,
            onSelectItem = { item -> viewModel.selectCullingItem(item) }
        )

        // Categorized Tool Ribbon
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(SurfaceDark)
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 8.dp, vertical = 4.dp)
        ) {
            EditCategory.entries.forEach { cat ->
                val isSelected = state.editCategory == cat
                Text(
                    text = cat.label,
                    color = if (isSelected) AccentAmber else TextSecondary,
                    fontSize = 11.sp,
                    fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .padding(horizontal = 4.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (isSelected) Color(0xFF2C2C2C) else Color.Transparent)
                        .clickable { viewModel.setEditCategory(cat) }
                        .padding(horizontal = 12.dp, vertical = 6.dp)
                )
            }
        }

        // Focused Category Control Deck
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .background(DarkBackground)
                .padding(12.dp)
        ) {
            when (state.editCategory) {
                EditCategory.MEDIA -> MediaCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.TONE -> ToneCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.CURVE -> ToneCurveDeck(viewModel = viewModel, state = state)
                EditCategory.COLOR -> ColorCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.DETAIL -> DetailCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.OPTICS -> OpticsCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.CROP -> CropCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.META -> MetadataCategoryDeck(viewModel = viewModel, state = state)
            }
        }
    }
}

@Composable
fun LandscapeEditLayout(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    val currentItem = state.selectedCullingItem
    val items = state.cullingItems
    val currentIndex = if (currentItem != null) items.indexOfFirst { it.stem == currentItem.stem } else -1
    val indexLabel = if (items.isNotEmpty() && currentIndex >= 0) " [${currentIndex + 1}/${items.size}]" else ""

    Row(modifier = Modifier.fillMaxSize()) {
        // Left 55% Photo Canvas & Culling Controls
        Column(
            modifier = Modifier
                .weight(1.1f)
                .fillMaxHeight()
                .background(Color.Black)
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(SurfaceDark)
                    .statusBarsPadding()
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "DARKROOM$indexLabel",
                    color = AccentAmber,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )

                Row(verticalAlignment = Alignment.CenterVertically) {
                    TextButton(
                        onClick = { viewModel.resetAllEdits() },
                        enabled = currentItem != null
                    ) {
                        Text(
                            text = "RESET",
                            color = if (currentItem != null) Color.White else TextSecondary,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                    }

                    TextButton(
                        onClick = { viewModel.setExportSheetOpen(true) },
                        enabled = currentItem != null && !state.isSharingProof
                    ) {
                        Text(
                            text = if (state.isSharingProof) "SHARING..." else "SHARE",
                            color = if (currentItem != null) AccentAmber else TextSecondary,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            fontFamily = FontFamily.Monospace
                        )
                    }

                    TextButton(onClick = { viewModel.setAppMode(AppMode.CAMERA) }) {
                        Text("CAMERA", color = Color.White, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
                    }
                }
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
            ) {
                DarkroomCanvas(
                    item = currentItem,
                    activeEdits = state.activeEdits,
                    isClippingOverlayActive = state.isClippingOverlayActive,
                    onNavigateNext = { viewModel.selectNextCullingItem() },
                    onNavigatePrevious = { viewModel.selectPreviousCullingItem() },
                    onQuickPick = { viewModel.setCullingStatus("PICK") },
                    onQuickReject = { viewModel.setCullingStatus("REJECT") },
                    onRawPreviewLoaded = { stem, record -> viewModel.onRawPreviewLoaded(stem, record) }
                )
            }

            CullingActionBar(
                item = currentItem,
                onSetRating = { rating -> viewModel.setCullingRating(rating) },
                onSetStatus = { status -> viewModel.setCullingStatus(status) }
            )

            FilmstripBar(
                items = items,
                selectedItem = currentItem,
                onSelectItem = { item -> viewModel.selectCullingItem(item) }
            )
        }

        // Right 45% Controls
        Column(
            modifier = Modifier
                .weight(0.9f)
                .fillMaxHeight()
                .background(DarkBackground)
                .navigationBarsPadding()
        ) {
            DarkroomHistogramBar(
                record = state.histogramRecord,
                isExpanded = state.isHistogramExpanded,
                isClippingOverlayActive = state.isClippingOverlayActive,
                onToggleExpanded = { viewModel.toggleHistogramExpanded() },
                onToggleClippingOverlay = { viewModel.toggleClippingOverlay() }
            )
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(SurfaceDark)
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 6.dp, vertical = 6.dp)
            ) {
                EditCategory.entries.forEach { cat ->
                    val isSelected = state.editCategory == cat
                    Text(
                        text = cat.label,
                        color = if (isSelected) AccentAmber else TextSecondary,
                        fontSize = 11.sp,
                        fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                        fontFamily = FontFamily.Monospace,
                        modifier = Modifier
                            .padding(horizontal = 4.dp)
                            .clip(RoundedCornerShape(6.dp))
                            .background(if (isSelected) Color(0xFF2C2C2C) else Color.Transparent)
                            .clickable { viewModel.setEditCategory(cat) }
                            .padding(horizontal = 10.dp, vertical = 6.dp)
                    )
                }
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(12.dp)
            ) {
                when (state.editCategory) {
                    EditCategory.MEDIA -> MediaCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.TONE -> ToneCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.CURVE -> ToneCurveDeck(viewModel = viewModel, state = state)
                    EditCategory.COLOR -> ColorCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.DETAIL -> DetailCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.OPTICS -> OpticsCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.CROP -> CropCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.META -> MetadataCategoryDeck(viewModel = viewModel, state = state)
                }
            }
        }
    }
}
