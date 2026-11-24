package photo.firstproof.camera.ui.edit.sheets

import androidx.compose.material3.ModalBottomSheet
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.unit.Velocity

/**
 * NestedScrollConnection that absorbs unconsumed scroll and fling deltas at the boundaries,
 * preventing Material3 ModalBottomSheet from entering infinite spring oscillation loops.
 */
@Composable
fun rememberNoBounceNestedScrollConnection(): NestedScrollConnection {
    return remember {
        object : NestedScrollConnection {
            override fun onPostScroll(
                consumed: Offset,
                available: Offset,
                source: NestedScrollSource
            ): Offset {
                // Consume all unconsumed delta so it never reaches ModalBottomSheet's drag physics
                return available
            }

            override suspend fun onPostFling(consumed: Velocity, available: Velocity): Velocity {
                // Consume residual fling velocity to prevent spring bounce oscillations
                return available
            }
        }
    }
}

