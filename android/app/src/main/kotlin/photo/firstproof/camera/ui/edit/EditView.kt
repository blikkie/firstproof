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
import photo.firstproof.camera.ui.common.getEmulsionDisplayName
import photo.firstproof.camera.ui.common.getPrintMediaDisplayName
import photo.firstproof.camera.ui.edit.decks.ColorCategoryDeck
import photo.firstproof.camera.ui.edit.decks.CropCategoryDeck
import photo.firstproof.camera.ui.edit.decks.FilmCategoryDeck
import photo.firstproof.camera.ui.edit.decks.OpticsCategoryDeck
import photo.firstproof.camera.ui.edit.decks.PrintCategoryDeck
import photo.firstproof.camera.ui.edit.decks.ToneCategoryDeck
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
    Column(modifier = Modifier.fillMaxSize()) {
        // Top Inspector Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(SurfaceDark)
                .statusBarsPadding()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "DARKROOM INSPECTOR",
                color = AccentAmber,
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
                fontFamily = FontFamily.Monospace
            )
            TextButton(onClick = { viewModel.setAppMode(AppMode.CAMERA) }) {
                Text("CAMERA", color = Color.White, fontFamily = FontFamily.Monospace)
            }
        }

        // Top 52% Photo Canvas
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(0.52f)
                .background(Color.Black),
            contentAlignment = Alignment.Center
        ) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    text = state.lastCapture?.let { it.dngFile.name } ?: "NO CAPTURE LOADED",
                    color = Color.White,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = "Active Emulsion: ${getEmulsionDisplayName(state.activeEmulsion, state.remjetBacking)}",
                    color = AccentAmber,
                    fontSize = 12.sp,
                    fontFamily = FontFamily.Monospace
                )
                Text(
                    text = "Print Substrate: ${getPrintMediaDisplayName(state.activePrintMedia)}",
                    color = TextSecondary,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace
                )
            }
        }

        // Categorized Tool Ribbon
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(SurfaceDark)
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 8.dp, vertical = 6.dp)
        ) {
            EditCategory.entries.forEach { cat ->
                val isSelected = state.editCategory == cat
                Text(
                    text = cat.label,
                    color = if (isSelected) AccentAmber else TextSecondary,
                    fontSize = 12.sp,
                    fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Normal,
                    fontFamily = FontFamily.Monospace,
                    modifier = Modifier
                        .padding(horizontal = 6.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (isSelected) Color(0xFF2C2C2C) else Color.Transparent)
                        .clickable { viewModel.setEditCategory(cat) }
                        .padding(horizontal = 14.dp, vertical = 8.dp)
                )
            }
        }

        // Focused Category Control Deck
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .background(DarkBackground)
                .padding(16.dp)
        ) {
            when (state.editCategory) {
                EditCategory.FILM -> FilmCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.PRINT -> PrintCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.TONE -> ToneCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.COLOR -> ColorCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.OPTICS -> OpticsCategoryDeck(viewModel = viewModel, state = state)
                EditCategory.CROP -> CropCategoryDeck(viewModel = viewModel, state = state)
            }
        }
    }
}

@Composable
fun LandscapeEditLayout(
    viewModel: MainScreenViewModel,
    state: AppUiState
) {
    Row(modifier = Modifier.fillMaxSize()) {
        // Left 50% Photo Canvas
        Column(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight()
                .background(Color.Black)
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(SurfaceDark)
                    .statusBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "DARKROOM INSPECTOR",
                    color = AccentAmber,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    fontFamily = FontFamily.Monospace
                )
                TextButton(onClick = { viewModel.setAppMode(AppMode.CAMERA) }) {
                    Text("CAMERA", color = Color.White, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
                }
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
                contentAlignment = Alignment.Center
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(
                        text = state.lastCapture?.let { it.dngFile.name } ?: "NO CAPTURE LOADED",
                        color = Color.White,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        fontFamily = FontFamily.Monospace
                    )
                    Spacer(modifier = Modifier.height(4.dp))
                    Text(
                        text = "Emulsion: ${getEmulsionDisplayName(state.activeEmulsion, state.remjetBacking)}",
                        color = AccentAmber,
                        fontSize = 11.sp,
                        fontFamily = FontFamily.Monospace
                    )
                    Text(
                        text = "Print: ${getPrintMediaDisplayName(state.activePrintMedia)}",
                        color = TextSecondary,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace
                    )
                }
            }
        }

        // Right 50% Controls
        Column(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight()
                .background(DarkBackground)
                .navigationBarsPadding()
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(SurfaceDark)
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 8.dp, vertical = 6.dp)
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
                    .padding(14.dp)
            ) {
                when (state.editCategory) {
                    EditCategory.FILM -> FilmCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.PRINT -> PrintCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.TONE -> ToneCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.COLOR -> ColorCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.OPTICS -> OpticsCategoryDeck(viewModel = viewModel, state = state)
                    EditCategory.CROP -> CropCategoryDeck(viewModel = viewModel, state = state)
                }
            }
        }
    }
}
