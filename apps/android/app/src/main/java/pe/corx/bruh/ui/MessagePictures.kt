// Pictures attached to a message (protocol level 4), fetched lazily on demand with native GIF/WebP animation and lightbox.
package pe.corx.bruh.ui

import androidx.compose.ui.platform.LocalContext
import pe.corx.bruh.device.Shots
import androidx.compose.foundation.gestures.detectTapGestures
import kotlinx.coroutines.launch
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.graphics.drawable.AnimatedImageDrawable
import android.graphics.drawable.Drawable
import android.widget.ImageView
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import java.nio.ByteBuffer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import pe.corx.bruh.R
import pe.corx.bruh.Store
import pe.corx.bruh.link.Item

/** Pictures attached to a message, asked of the computer as they come into view. Animated GIFs play unless reduced motion is on. */
@Composable fun MessagePictures(
    store: Store,
    talk: String,
    item: Item,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier,
        horizontalAlignment = if (item.mine) Alignment.End else Alignment.Start,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item.pictures.forEachIndexed { index, name ->
            MessagePicture(store = store, talk = talk, item = item.id, index = index, name = name, small = item.mine)
        }
    }
}

private data class DecodedPicture(val bytes: ByteArray, val width: Int, val height: Int, val drawable: Drawable)

@Composable private fun MessagePicture(
    store: Store,
    talk: String,
    item: String,
    index: Int,
    name: String,
    small: Boolean,
) {
    var shown by remember(talk, item, index) { mutableStateOf<DecodedPicture?>(null) }
    var failed by remember(talk, item, index) { mutableStateOf(false) }
    var tries by remember(talk, item, index) { mutableIntStateOf(0) }
    var fullscreen by remember { mutableStateOf(false) }
    val reduced = LocalReduced.current
    val maxSide = if (small) 210.dp else 300.dp

    LaunchedEffect(talk, item, index, tries, store.reviews) {
        if (shown != null || !store.reviews) return@LaunchedEffect
        failed = false
        val bytes = store.picture(talk, item, index)
        if (bytes == null) {
            failed = true
            return@LaunchedEffect
        }
        val decoded = withContext(Dispatchers.Default) { decodeDrawable(bytes) }
        if (decoded == null) {
            failed = true
        } else {
            shown = decoded
        }
    }

    val loaded = shown
    if (loaded != null) {
        val ratio = (loaded.width.toFloat() / loaded.height.coerceAtLeast(1)).coerceIn(0.4f, 2.8f)
        val spoken = stringResource(R.string.picture_named, name)
        AnimatedVisibility(visible = true, enter = fadeIn(soft())) {
            Box(
                Modifier
                    .widthIn(max = maxSide)
                    .heightIn(max = maxSide)
                    .aspectRatio(ratio, matchHeightConstraintsFirst = ratio < 1f)
                    .clip(Small)
                    .background(inks.fill)
                    .clickable(onClickLabel = stringResource(R.string.view)) { fullscreen = true }
                    .semantics { contentDescription = spoken },
            ) {
                MovingPicture(drawable = loaded.drawable, animate = !reduced, modifier = Modifier.fillMaxSize())
            }
        }
        if (fullscreen) {
            PictureLightbox(
                bytes = loaded.bytes,
                name = name,
                animate = !reduced,
                onDismiss = { fullscreen = false },
            )
        }
    } else {
        Surface(
            onClick = { if (failed) tries++ },
            enabled = failed,
            shape = Small,
            color = inks.fill,
            modifier = Modifier.width(210.dp).height(if (small) 120.dp else 150.dp),
        ) {
            Column(
                Modifier.fillMaxSize().padding(14.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterVertically),
            ) {
                Icon(
                    if (failed) Icons.Rounded.Refresh else Icons.Rounded.Image,
                    null,
                    Modifier.size(24.dp),
                    inks.soft,
                )
                Text(
                    if (failed) stringResource(R.string.picture_failed_retry) else name,
                    style = MaterialTheme.typography.labelSmall,
                    color = inks.soft,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

private fun decodeDrawable(bytes: ByteArray): DecodedPicture? = runCatching {
    val source = ImageDecoder.createSource(ByteBuffer.wrap(bytes))
    val drawable = ImageDecoder.decodeDrawable(source) { decoder, _, _ ->
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
    }
    val w = drawable.intrinsicWidth
    val h = drawable.intrinsicHeight
    if (w <= 0 || h <= 0) null else DecodedPicture(bytes, w, h, drawable)
}.getOrNull()

/** Renders a decoded Drawable (including AnimatedImageDrawable GIF/WebP), stopping cleanly when hidden or reduced motion is on. */
@Composable private fun MovingPicture(
    drawable: Drawable,
    animate: Boolean,
    modifier: Modifier = Modifier,
) {
    DisposableEffect(drawable, animate) {
        val anim = drawable as? AnimatedImageDrawable
        if (anim != null) {
            if (animate) anim.start() else anim.stop()
        }
        onDispose { anim?.stop() }
    }
    AndroidView(
        factory = { context ->
            ImageView(context).apply {
                scaleType = ImageView.ScaleType.FIT_CENTER
                setImageDrawable(drawable)
            }
        },
        update = { view ->
            if (view.drawable !== drawable) view.setImageDrawable(drawable)
            val anim = drawable as? AnimatedImageDrawable
            if (anim != null) {
                if (animate && !anim.isRunning) anim.start()
                else if (!animate && anim.isRunning) anim.stop()
            }
        },
        onRelease = { view ->
            (view.drawable as? AnimatedImageDrawable)?.stop()
            view.setImageDrawable(null)
        },
        modifier = modifier,
    )
}

@Composable private fun PictureLightbox(
    bytes: ByteArray,
    name: String,
    animate: Boolean,
    onDismiss: () -> Unit,
) {
    var scale by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    val fresh = remember(bytes) { decodeDrawable(bytes) }
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val keep = { send: Boolean ->
        scope.launch {
            val told = withContext(Dispatchers.Default) {
                runCatching {
                    val picture = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: error("")
                    val plain = name.substringBeforeLast('.')
                    if (send) { val sent = Shots.share(context, picture, plain); withContext(Dispatchers.Main) { context.startActivity(sent) }; null }
                    else { Shots.save(context, picture, plain); context.getString(R.string.image_saved) }
                }.getOrElse { context.getString(R.string.image_not_saved) }
            }
            // The notice of the app is under this window, so it is told here by the system.
            told?.let { android.widget.Toast.makeText(context, it, android.widget.Toast.LENGTH_SHORT).show() }
        }
        Unit
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        Box(
            Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = 0.94f))
                .pointerInput(Unit) { detectTapGestures(onDoubleTap = { if (scale > 1.01f) { scale = 1f; offset = Offset.Zero } else scale = 2.5f }, onTap = { if (scale <= 1.01f) onDismiss() }) }
                .pointerInput(Unit) {
                    detectTransformGestures { _, pan, zoom, _ ->
                        val next = (scale * zoom).coerceIn(1f, 4f)
                        scale = next
                        offset = if (next > 1.01f) offset + pan else Offset.Zero
                    }
                },
        ) {
            if (fresh != null) {
                MovingPicture(
                    drawable = fresh.drawable,
                    animate = animate,
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(horizontal = 12.dp, vertical = 64.dp)
                        .graphicsLayer {
                            scaleX = scale
                            scaleY = scale
                            translationX = offset.x
                            translationY = offset.y
                        },
                )
            }
            Row(
                Modifier.fillMaxWidth().statusBarsPadding().padding(horizontal = 16.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    name,
                    Modifier.weight(1f),
                    style = MaterialTheme.typography.titleSmall,
                    color = Color.White,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Dark(Icons.Rounded.Download, stringResource(R.string.save_image)) { keep(false) }
                Spacer(Modifier.width(8.dp))
                Dark(Icons.Rounded.Share, stringResource(R.string.share_image)) { keep(true) }
                Spacer(Modifier.width(8.dp))
                Surface(
                    onClick = onDismiss,
                    shape = CircleShape,
                    color = Color.White.copy(alpha = 0.16f),
                    modifier = Modifier.size(40.dp),
                ) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Icon(Icons.Rounded.Close, stringResource(R.string.close), Modifier.size(20.dp), Color.White)
                    }
                }
            }
        }
    }
}

@Composable private fun Dark(icon: androidx.compose.ui.graphics.vector.ImageVector, name: String, onClick: () -> Unit) =
    Surface(onClick, Modifier.size(40.dp), shape = CircleShape, color = Color.White.copy(alpha = 0.16f)) {
        Box(contentAlignment = Alignment.Center) { Icon(icon, name, Modifier.size(20.dp), Color.White) }
    }
