// The camera, only to find one of Bruh's codes. ZXing reads it in the phone: no Google Play.
package pe.corx.bruh.ui

import pe.corx.bruh.R
import androidx.compose.ui.res.stringResource
import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.PredictiveBackHandler
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.view.LifecycleCameraController
import androidx.camera.view.PreviewView
import androidx.compose.animation.core.animate
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import java.util.concurrent.Executors
import kotlin.coroutines.cancellation.CancellationException

@Composable fun ScanView(close: () -> Unit, found: (String) -> Unit) {
    val context = LocalContext.current
    fun granted() = context.checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED
    var ready by remember { mutableStateOf(if (granted()) true else null) }
    val permit = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ready = it }
    LaunchedEffect(Unit) { if (ready == null) permit.launch(Manifest.permission.CAMERA) }
    // The back gesture draws the camera aside under the finger, over the screen it came from.
    var back by remember { mutableFloatStateOf(0f) }
    val reduced = LocalReduced.current
    PredictiveBackHandler { progress ->
        try {
            progress.collect { if (!reduced) back = it.progress }
            close()
        } catch (cancelled: CancellationException) {
            animate(back, 0f, animationSpec = soft()) { value, _ -> back = value }
            throw cancelled
        }
    }
    Box(Modifier.fillMaxSize().graphicsLayer { val small = 1 - back * 0.1f; scaleX = small; scaleY = small; clip = back > 0; shape = RoundedCornerShape(back * 32.dp.toPx()) }.background(Color.Black), Alignment.Center) {
        if (ready == true) {
            Camera(found)
            Box(Modifier.size(250.dp).border(3.dp, Color.White.copy(0.9f), RoundedCornerShape(34.dp)))
            Text(stringResource(R.string.aim_at_code), Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(bottom = 48.dp), Color.White, style = MaterialTheme.typography.titleSmall)
        } else if (ready == false) Column(Modifier.padding(32.dp), Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally) {
            Text(stringResource(R.string.no_camera), color = Color.White, style = MaterialTheme.typography.titleLarge)
            Text(stringResource(R.string.allow_camera), color = Color.White.copy(0.75f), textAlign = TextAlign.Center)
            TextButton({ context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null))) }, ButtonDefaults.shapes()) { Text(stringResource(R.string.open_settings), color = Color.White) }
        }
        FilledIconButton(close, IconButtonDefaults.shapes(), Modifier.align(Alignment.TopEnd).statusBarsPadding().padding(12.dp),
            colors = IconButtonDefaults.filledIconButtonColors(containerColor = Color.Black.copy(0.5f), contentColor = Color.White)) {
            Icon(Icons.Rounded.Close, stringResource(R.string.close))
        }
    }
}

private fun read(frame: ImageProxy, reader: QRCodeReader): String? {
    val plane = frame.planes[0]
    // Only the light of the picture, with the padding each row may carry.
    val bytes = ByteArray(plane.buffer.remaining()).also { plane.buffer.get(it) }
    val source = PlanarYUVLuminanceSource(bytes, plane.rowStride, frame.height, 0, 0, frame.width, frame.height, false)
    return runCatching { reader.decode(BinaryBitmap(HybridBinarizer(source)), mapOf(DecodeHintType.TRY_HARDER to true, DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE))).text }.getOrNull()
}

@Composable private fun Camera(found: (String) -> Unit) {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val haptic = LocalHapticFeedback.current
    val main = LocalActivity.current
    val tell by rememberUpdatedState(found)
    val controller = remember { LifecycleCameraController(context) }
    DisposableEffect(Unit) {
        val work = Executors.newSingleThreadExecutor()
        val reader = QRCodeReader()
        var done = false
        controller.cameraSelector = CameraSelector.DEFAULT_BACK_CAMERA
        controller.setEnabledUseCases(androidx.camera.view.CameraController.IMAGE_ANALYSIS)
        controller.imageAnalysisBackpressureStrategy = ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST
        controller.setImageAnalysisAnalyzer(work) { frame ->
            frame.use {
                val text = if (done) null else read(it, reader)
                if (text != null && text.startsWith("bruh:")) {
                    done = true
                    main?.runOnUiThread { haptic.performHapticFeedback(HapticFeedbackType.LongPress); tell(text) }
                }
            }
        }
        controller.bindToLifecycle(owner)
        onDispose { controller.unbind(); controller.clearImageAnalysisAnalyzer(); work.shutdown() }
    }
    // Drawn as any view, so it shrinks with the screen under the back gesture.
    AndroidView({ PreviewView(it).apply { implementationMode = PreviewView.ImplementationMode.COMPATIBLE; this.controller = controller } }, Modifier.fillMaxSize())
}
