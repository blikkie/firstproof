package photo.firstproof.camera

import android.Manifest
import android.content.pm.PackageManager
import android.os.Bundle
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.ui.Modifier
import androidx.core.content.ContextCompat
import photo.firstproof.camera.ui.main.MainScreenViewModel
import photo.firstproof.camera.ui.theme.FirstProofTheme

class MainActivity : ComponentActivity() {

  private val viewModel: MainScreenViewModel by viewModels()

  private val requestPermissionsLauncher = registerForActivityResult(
    ActivityResultContracts.RequestMultiplePermissions()
  ) { permissions ->
    val cameraGranted = permissions[Manifest.permission.CAMERA] ?: false
    if (cameraGranted) {
      // Camera permission ready
    }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    enableEdgeToEdge()
    setShowWhenLocked(true)
    setTurnScreenOn(true)
    window.addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)

    checkAndRequestPermissions()

    setContent {
      FirstProofTheme {
        Surface(
          modifier = Modifier.fillMaxSize(),
          color = MaterialTheme.colorScheme.background
        ) {
          MainNavigation(viewModel = viewModel)
        }
      }
    }
  }

  override fun onResume() {
    super.onResume()
    viewModel.onResume()
  }

  override fun onPause() {
    super.onPause()
    viewModel.onPause()
  }

  private fun checkAndRequestPermissions() {
    val neededPermissions = mutableListOf<String>()
    if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
      neededPermissions.add(Manifest.permission.CAMERA)
    }
    if (ContextCompat.checkSelfPermission(this, Manifest.permission.ACCESS_FINE_LOCATION) != PackageManager.PERMISSION_GRANTED) {
      neededPermissions.add(Manifest.permission.ACCESS_FINE_LOCATION)
    }
    if (neededPermissions.isNotEmpty()) {
      requestPermissionsLauncher.launch(neededPermissions.toTypedArray())
    }
  }

  /**
   * Hardware Volume Button Shutter Interception:
   * Maps Volume Up / Down to capture a photo by default in Camera Mode.
   * Consumes the event (returns true) to prevent adjusting system media volume.
   */
  override fun onKeyDown(keyCode: Int, event: KeyEvent?): Boolean {
    if (keyCode == KeyEvent.KEYCODE_VOLUME_DOWN || keyCode == KeyEvent.KEYCODE_VOLUME_UP) {
      if (viewModel.isCameraMode()) {
        event?.startTracking()
        return true
      }
    }
    return super.onKeyDown(keyCode, event)
  }

  override fun onKeyUp(keyCode: Int, event: KeyEvent?): Boolean {
    if (keyCode == KeyEvent.KEYCODE_VOLUME_DOWN || keyCode == KeyEvent.KEYCODE_VOLUME_UP) {
      if (viewModel.isCameraMode()) {
        if (event != null && (event.flags and KeyEvent.FLAG_CANCELED) == 0) {
          viewModel.triggerShutter()
        }
        return true
      }
    }
    return super.onKeyUp(keyCode, event)
  }

  /**
   * Long-press hardware volume rocker engages AE/AF lock.
   */
  override fun onKeyLongPress(keyCode: Int, event: KeyEvent?): Boolean {
    if (keyCode == KeyEvent.KEYCODE_VOLUME_DOWN || keyCode == KeyEvent.KEYCODE_VOLUME_UP) {
      if (viewModel.isCameraMode()) {
        viewModel.toggleAeLock()
        return true
      }
    }
    return super.onKeyLongPress(keyCode, event)
  }
}
