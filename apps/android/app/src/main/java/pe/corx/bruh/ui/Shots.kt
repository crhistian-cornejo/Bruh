// A drawing as a picture: kept among the photos of the phone, or handed to another app.
package pe.corx.bruh.ui

import android.content.Context
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFontFamilyResolver
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlin.math.ceil
import kotlin.math.min
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import pe.corx.bruh.R
import pe.corx.bruh.device.Shots

/** So wide in points; its height is asked first, in pixels, and then it is drawn. */
class Page(val wide: Float, val look: Look, val tall: Sheet.() -> Float, val draw: Sheet.() -> Unit)

/** At twice its size, but never so large that the phone cannot hold it. The size of the letters of the phone does not count here. */
private fun Page.render(fonts: FontFamily.Resolver, style: TextStyle): ImageBitmap {
    fun at(scale: Float): Triple<Density, TextMeasurer, Float> {
        val density = Density(scale, 1f)
        val measure = TextMeasurer(fonts, density, LayoutDirection.Ltr, 64)
        var tall = 0f
        // To measure, any canvas will do.
        CanvasDrawScope().draw(density, LayoutDirection.Ltr, Canvas(ImageBitmap(1, 1)), Size(1f, 1f)) { tall = Sheet(this, measure, look, style).tall() }
        return Triple(density, measure, tall)
    }
    var (density, measure, tall) = at(2f)
    val most = 8000f
    val over = maxOf(tall, wide * 2) / most
    if (over > 1) at(2 / over).let { density = it.first; measure = it.second; tall = it.third }
    val size = Size(ceil(wide * density.density), ceil(tall))
    return ImageBitmap(size.width.toInt(), min(size.height, most).toInt().coerceAtLeast(1)).also { made ->
        CanvasDrawScope().draw(density, LayoutDirection.Ltr, Canvas(made), size) { drawRect(look.paper); Sheet(this, measure, look, style).draw() }
    }
}

class Shooter(private val context: Context, private val scope: CoroutineScope, private val name: String, private val say: (String) -> Unit, private val make: (Page) -> ImageBitmap) {
    fun save(page: Page) = work { Shots.save(context, make(page).asAndroidBitmap(), name); context.getString(R.string.image_saved) }
    fun share(page: Page) = work { val sent = Shots.share(context, make(page).asAndroidBitmap(), name); withContext(Dispatchers.Main) { context.startActivity(sent) }; null }
    private fun work(what: suspend () -> String?) {
        scope.launch {
            val told = withContext(Dispatchers.Default) { runCatching { what() }.getOrElse { context.getString(R.string.image_not_saved) } }
            told?.let(say)
        }
    }
}
@Composable fun shooter(name: String): Shooter {
    val context = LocalContext.current
    val fonts = LocalFontFamilyResolver.current
    val style = MaterialTheme.typography.labelSmall
    val say by rememberUpdatedState(LocalSay.current)
    val scope = rememberCoroutineScope()
    return remember(name, context, fonts, style) { Shooter(context, scope, name, { say(it) }) { it.render(fonts, style) } }
}

/** The three dots of a block, and what they open. */
@Composable fun More(name: String, content: @Composable ColumnScope.(close: () -> Unit) -> Unit) = Box {
    var open by remember { mutableStateOf(false) }
    // It keeps its 48 for the finger, and takes less of the card.
    Box(Modifier.size(width = 36.dp, height = 28.dp), Alignment.Center) {
        IconButton({ open = true }, Modifier.requiredSize(48.dp)) { Icon(Icons.Rounded.MoreHoriz, name, Modifier.size(20.dp), inks.soft) }
    }
    Menu(open, { open = false }) { Group(0, 1) { content { open = false } } }
}
@Composable fun Choice(icon: ImageVector, text: String, shapes: MenuItemShapes, onClick: () -> Unit) =
    DropdownMenuItem(onClick, { Text(text) }, shapes.shape, leadingIcon = { Icon(icon, null) })
/** To keep it and to send it. */
fun shots(shoot: (share: Boolean) -> Unit): List<@Composable (MenuItemShapes) -> Unit> = listOf(
    { Choice(Icons.Rounded.Download, stringResource(R.string.save_image), it) { shoot(false) } },
    { Choice(Icons.Rounded.Share, stringResource(R.string.share_image), it) { shoot(true) } },
)
