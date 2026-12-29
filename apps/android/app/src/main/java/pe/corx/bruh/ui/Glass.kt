// Glass over what moves: it is seen through, out of focus. Android blurs from version 12 on; before, the glass is only more opaque.
package pe.corx.bruh.ui

import android.os.Build
import androidx.compose.foundation.border
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.BlurEffect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.unit.dp

/** What is under the glass. */
fun Modifier.seenThrough(layer: GraphicsLayer): Modifier = onGloballyPositioned { Under.at = it.positionInRoot() }
    .drawWithContent { layer.record { this@drawWithContent.drawContent() }; drawLayer(layer) }

private object Under { var at by mutableStateOf(Offset.Zero) }

@Composable fun Modifier.glass(layer: GraphicsLayer, shape: Shape): Modifier {
    val blurs = Build.VERSION.SDK_INT >= 31
    val blurred = rememberGraphicsLayer()
    var at by remember { mutableStateOf(Offset.Zero) }
    val tint = inks.card.copy(alpha = if (blurs) 0.58f else 0.9f)
    val paper = inks.paper
    return shadow(3.dp, shape, clip = false).clip(shape).onGloballyPositioned { at = it.positionInRoot() }.drawBehind {
        if (blurs) {
            val from = Under.at - at
            blurred.renderEffect = BlurEffect(14.dp.toPx(), 14.dp.toPx(), TileMode.Clamp)
            blurred.record { translate(from.x, from.y) { drawLayer(layer) } }
            drawRect(paper)
            drawLayer(blurred)
        }
        drawRect(tint)
    }.border(1.dp, inks.line, shape)
}

/** What goes up gives way before the clock instead of being cut. */
fun Modifier.fadingUp(): Modifier = graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.drawWithContent {
    drawContent()
    val tall = 26.dp.toPx()
    drawRect(Brush.verticalGradient(listOf(Color.Transparent, Color.Black), 0f, tall), size = size.copy(height = tall), blendMode = BlendMode.DstIn)
}
