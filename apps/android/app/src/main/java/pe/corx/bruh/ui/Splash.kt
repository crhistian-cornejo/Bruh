// The start, as on the iPhone (`Splash.swift`). Android shows his face while the app opens; the first frames put the silk and the
// name round it, and all goes as soon as there is something under it. It takes no touches: nobody has to wait for it.
package pe.corx.bruh.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.imageResource
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext
import pe.corx.bruh.R
import pe.corx.bruh.Reach
import pe.corx.bruh.Store

@Composable fun Splash(store: Store, starting: Boolean, content: @Composable () -> Unit) {
    var up by remember { mutableStateOf(starting) }
    val reduced = LocalReduced.current
    val silk = remember { Animatable(0f) }
    // Read apart: the first frame does not wait for it.
    val resources = LocalResources.current
    val cloth by produceState<ImageBitmap?>(null) { if (starting) value = withContext(Dispatchers.IO) { ImageBitmap.imageResource(resources, R.drawable.splash_silk) } }
    val gone = remember { Animatable(0f) }
    /** The list of the computer, or a screen that does not need it. */
    val ready = store.room != null || store.pairing == null || store.reach != Reach.Finding
    // The screens are a lot of work the first time, and nothing moves meanwhile: they are made with the silk already in front.
    var under by remember { mutableStateOf(!starting) }
    if (!under) LaunchedEffect(Unit) {
        snapshotFlow { cloth }.first { it != null }
        silk.animateTo(1f, tween(110))
        under = true
    }
    if (up && under) LaunchedEffect(ready) {
        // With no word from the computer it goes too, and the screen says that it is looking for it.
        delay(if (ready) 60 else 700)
        gone.animateTo(1f, tween(if (reduced) 160 else 320))
        up = false
    }
    Box(Modifier.fillMaxSize()) {
        // Read only while drawing: the screens under it are not made again.
        Box(Modifier.fillMaxSize().graphicsLayer { if (up && !reduced) { scaleX = 1.05f - 0.05f * gone.value; scaleY = scaleX } }) { if (under) content() }
        if (up) Box(
            Modifier.fillMaxSize().clearAndSetSemantics { }.graphicsLayer { alpha = 1 - gone.value; if (!reduced) { scaleX = 1 + 0.12f * gone.value; scaleY = scaleX } },
            contentAlignment = Alignment.Center,
        ) {
            // The colour the start of Android had, until the silk covers it.
            Box(Modifier.fillMaxSize().background(inks.paper))
            cloth?.let { Image(it, null, Modifier.fillMaxSize().graphicsLayer { alpha = silk.value }, contentScale = ContentScale.Crop) }
            Image(painterResource(R.drawable.splash_face), null, Modifier.size(200.dp))
            Image(painterResource(R.drawable.splash_name), null, Modifier.offset(y = 117.dp).size(152.dp, 64.dp).graphicsLayer { alpha = silk.value })
        }
    }
}
