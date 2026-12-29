package photo.firstproof.camera.ui.edit

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import photo.firstproof.camera.ui.common.AccentNeutral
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
import photo.firstproof.camera.ui.main.FilmstripFilterPreset
import photo.firstproof.camera.ui.main.*

@Composable
fun EditView(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
        if (maxWidth > maxHeight) {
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
    Column(modifier = Modifier.fillMaxSize()) {
        DarkroomHeaderBar(
            viewModel = viewModel,
            state = state,
            horizontalPadding = 12.dp,
            verticalPadding = 6.dp,
            titleFontSize = 11.sp,
            actionFontSize = 11.sp
        )

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(if (state.isHistogramExpanded) 0.40f else 0.46f)
                .background(Color.Black)
        ) {
            DarkroomCanvasHost(viewModel = viewModel, state = state)
        }

        DarkroomHistogramHost(viewModel = viewModel, state = state)

        CullingActionBar(
            item = currentItem,
            onSetRating = { rating -> viewModel.setCullingRating(rating) },
            onSetStatus = { status -> viewModel.setCullingStatus(status) }
        )

        FilmstripFilterRibbon(
            selectedFilter = state.libraryFilter,
            state = state,
            onSelectFilter = { viewModel.setFilmstripFilter(it) }
        )

        FilmstripBar(
            items = state.visibleCullingItems,
            selectedItem = currentItem,
            thumbnailVersions = state.thumbnailVersions,
            onSelectItem = { item -> viewModel.selectCullingItem(item) }
        )

        EditCategoryRibbon(
            selectedCategory = state.editCategory,
            onSelectCategory = { viewModel.setEditCategory(it) },
            rowHorizontalPadding = 8.dp,
            rowVerticalPadding = 4.dp,
            itemHorizontalPadding = 12.dp
        )

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .background(DarkBackground)
                .padding(12.dp)
        ) {
            ActiveCategoryDeck(viewModel = viewModel, state = state)
        }
    }
}

@Composable
fun LandscapeEditLayout(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    val currentItem = state.selectedCullingItem
    Row(modifier = Modifier.fillMaxSize()) {
        Column(
            modifier = Modifier
                .weight(1.1f)
                .fillMaxHeight()
                .background(Color.Black)
        ) {
            DarkroomHeaderBar(
                viewModel = viewModel,
                state = state,
                horizontalPadding = 12.dp,
                verticalPadding = 6.dp,
                titleFontSize = 12.sp,
                actionFontSize = 11.sp
            )

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
            ) {
                DarkroomCanvasHost(viewModel = viewModel, state = state)
            }

            CullingActionBar(
                item = currentItem,
                onSetRating = { rating -> viewModel.setCullingRating(rating) },
                onSetStatus = { status -> viewModel.setCullingStatus(status) }
            )

            FilmstripFilterRibbon(
                selectedFilter = state.libraryFilter,
                state = state,
                onSelectFilter = { viewModel.setFilmstripFilter(it) }
            )

            FilmstripBar(
                items = state.visibleCullingItems,
                selectedItem = currentItem,
                thumbnailVersions = state.thumbnailVersions,
                onSelectItem = { item -> viewModel.selectCullingItem(item) }
            )
        }

        Column(
            modifier = Modifier
                .weight(0.9f)
                .fillMaxHeight()
                .background(DarkBackground)
                .navigationBarsPadding()
        ) {
            DarkroomHistogramHost(viewModel = viewModel, state = state)

            EditCategoryRibbon(
                selectedCategory = state.editCategory,
                onSelectCategory = { viewModel.setEditCategory(it) },
                rowHorizontalPadding = 6.dp,
                rowVerticalPadding = 6.dp,
                itemHorizontalPadding = 10.dp
            )

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(12.dp)
            ) {
                ActiveCategoryDeck(viewModel = viewModel, state = state)
            }
        }
    }
}

@Composable
private fun DarkroomHeaderBar(
    viewModel: MainScreenViewModel,
    state: AppUiState,
    horizontalPadding: Dp,
    verticalPadding: Dp,
    titleFontSize: TextUnit,
    actionFontSize: TextUnit
) {
    val currentItem = state.selectedCullingItem
    val items = state.visibleCullingItems
    val currentIndex = if (currentItem != null) items.indexOfFirst { it.stem == currentItem.stem } else -1
    val indexLabel = if (items.isNotEmpty() && currentIndex >= 0) " [${currentIndex + 1}/${items.size}]" else ""

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceDark)
            .statusBarsPadding()
            .padding(horizontal = horizontalPadding, vertical = verticalPadding),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(
            text = "DARKROOM$indexLabel",
            color = AccentNeutral,
            fontSize = titleFontSize,
            fontWeight = FontWeight.Bold,
            fontFamily = FontFamily.Monospace,
            maxLines = 1,
            softWrap = false,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f)
        )

        Row(
            horizontalArrangement = Arrangement.spacedBy(2.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            DarkroomHeaderAction(
                label = "UNDO",
                color = if (state.canUndo) Color.White else TextSecondary.copy(alpha = 0.45f),
                fontSize = actionFontSize,
                enabled = state.canUndo,
                bold = true,
                onClick = { viewModel.undoEdit() }
            )

            DarkroomHeaderAction(
                label = "REDO",
                color = if (state.canRedo) Color.White else TextSecondary.copy(alpha = 0.45f),
                fontSize = actionFontSize,
                enabled = state.canRedo,
                bold = true,
                onClick = { viewModel.redoEdit() }
            )

            DarkroomHeaderAction(
                label = "RESET",
                color = if (currentItem != null) Color.White else TextSecondary,
                fontSize = actionFontSize,
                enabled = currentItem != null,
                bold = true,
                onClick = { viewModel.resetAllEdits() }
            )

            DarkroomHeaderAction(
                label = if (state.isSharingProof) "SHARING..." else "SHARE",
                color = if (currentItem != null) AccentNeutral else TextSecondary,
                fontSize = actionFontSize,
                enabled = currentItem != null && !state.isSharingProof,
                bold = true,
                onClick = { viewModel.setExportSheetOpen(true) }
            )

            DarkroomHeaderAction(
                label = "CAMERA",
                color = Color.White,
                fontSize = actionFontSize,
                enabled = true,
                bold = false,
                onClick = { viewModel.setAppMode(AppMode.CAMERA) }
            )
        }
    }
}

@Composable
private fun DarkroomHeaderAction(
    label: String,
    color: Color,
    fontSize: TextUnit,
    enabled: Boolean,
    bold: Boolean,
    onClick: () -> Unit
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(4.dp))
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 5.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center
    ) {
        Text(
            text = label,
            color = color,
            fontSize = fontSize,
            fontWeight = if (bold) FontWeight.Bold else FontWeight.Normal,
            fontFamily = FontFamily.Monospace,
            maxLines = 1,
            softWrap = false
        )
    }
}

@Composable
private fun DarkroomCanvasHost(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    DarkroomCanvas(
        item = state.selectedCullingItem,
        activeEdits = state.activeEdits,
        loadedEditsStem = state.loadedEditsStem,
        lensCoefficients = state.activeLensCoefficients,
        isClippingOverlayActive = state.isClippingOverlayActive,
        isCropModeActive = state.isCropModeActive,
        cropAspectPreset = state.cropAspectPreset,
        onCropChange = { viewModel.updateCropRect(it, persistImmediately = false) },
        onStraightenChange = { viewModel.updateStraightenAngle(it, persistImmediately = false) },
        onCropGestureEnd = { viewModel.commitCropGesture() },
        onNavigateNext = { viewModel.selectNextCullingItem() },
        onNavigatePrevious = { viewModel.selectPreviousCullingItem() },
        onRawPreviewLoaded = { stem, record -> viewModel.onRawPreviewLoaded(stem, record) },
        onImageDimensionsLoaded = { stem, width, height -> viewModel.onImageDimensionsLoaded(stem, width, height) },
        onThumbnailCaptured = { stem, bmp -> viewModel.onThumbnailSnapshotCaptured(stem, bmp) }
    )
}

@Composable
private fun DarkroomHistogramHost(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    DarkroomHistogramBar(
        record = state.histogramRecord,
        isExpanded = state.isHistogramExpanded,
        isClippingOverlayActive = state.isClippingOverlayActive,
        onToggleExpanded = { viewModel.toggleHistogramExpanded() },
        onToggleClippingOverlay = { viewModel.toggleClippingOverlay() }
    )
}

@Composable
private fun FilmstripFilterRibbon(
    selectedFilter: FilmstripFilterPreset,
    state: AppUiState,
    onSelectFilter: (FilmstripFilterPreset) -> Unit
) {
    val counts = state.sidebarCounts
    val ratedCount = counts.rating1To5.sumOf { it.toInt() }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceDark)
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 10.dp, vertical = 3.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        FilmstripFilterPreset.entries.forEach { preset ->
            val count = when (preset) {
                FilmstripFilterPreset.ALL -> counts.total.toInt()
                FilmstripFilterPreset.PICKS -> counts.picks.toInt()
                FilmstripFilterPreset.RATED -> ratedCount
                FilmstripFilterPreset.REJECTS -> counts.rejects.toInt()
            }
            val isSelected = selectedFilter == preset
            Text(
                text = "${preset.label.uppercase()} ($count)",
                color = if (isSelected) Color.White else TextSecondary,
                fontSize = 10.sp,
                fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier
                    .clip(RoundedCornerShape(4.dp))
                    .background(if (isSelected) Color(0xFF2D2D2D) else Color.Transparent)
                    .clickable { onSelectFilter(preset) }
                    .padding(horizontal = 8.dp, vertical = 3.dp)
            )
        }
    }
}

@Composable
private fun EditCategoryRibbon(
    selectedCategory: EditCategory,
    onSelectCategory: (EditCategory) -> Unit,
    rowHorizontalPadding: Dp,
    rowVerticalPadding: Dp,
    itemHorizontalPadding: Dp
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(SurfaceDark)
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = rowHorizontalPadding, vertical = rowVerticalPadding)
    ) {
        EditCategory.entries.forEach { cat ->
            val isSelected = selectedCategory == cat
            Text(
                text = cat.label,
                color = if (isSelected) AccentNeutral else TextSecondary,
                fontSize = 11.sp,
                fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                fontFamily = FontFamily.Monospace,
                modifier = Modifier
                    .padding(horizontal = 4.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .background(if (isSelected) Color(0xFF2C2C2C) else Color.Transparent)
                    .clickable { onSelectCategory(cat) }
                    .padding(horizontal = itemHorizontalPadding, vertical = 6.dp)
            )
        }
    }
}

@Composable
private fun ActiveCategoryDeck(
    viewModel: MainScreenViewModel,
    state: AppUiState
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
