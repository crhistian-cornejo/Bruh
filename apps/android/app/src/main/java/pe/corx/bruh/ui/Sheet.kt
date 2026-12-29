// What charts, diagrams and maps are painted with, the same on the screen as on the picture that is saved.
package pe.corx.bruh.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.*
import pe.corx.bruh.logic.DOWN
import pe.corx.bruh.logic.UP
import pe.corx.bruh.logic.tint
import pe.corx.bruh.md.Chart

/** The inks of a drawing. The soft ones are already mixed with the paper, so nothing shows through them. */
@Immutable data class Look(val ink: Color, val soft: Color, val faint: Color, val paper: Color, val dark: Boolean) {
    fun over(much: Float) = ink.copy(alpha = much).compositeOver(paper)
    fun series(i: Int, hex: String?) = tint(i, hex, paper.toArgb(), dark)?.let(::solid) ?: ink
    /** The small slices together are grey, not one more. */
    fun slice(chart: Chart, i: Int) = if (chart.rest(i)) over(0.3f) else series(i, chart.slices[i].color)
    fun change(good: Boolean) = solid(if (good) UP else DOWN)
}
private fun solid(rgb: Int) = Color(rgb or 0xFF000000.toInt())
@Composable fun look(paper: Color = inks.card): Look {
    val c = inks; val dark = LocalDark.current
    return remember(c, dark, paper) { Look(c.ink, c.soft.compositeOver(paper), c.faint.compositeOver(paper), paper, dark) }
}

/** Everything is said in dp, and the letters in sp. */
class Sheet(val scope: DrawScope, private val measure: TextMeasurer, val look: Look, private val base: TextStyle) {
    fun px(dp: Float) = with(scope) { dp.dp.toPx() }

    fun words(text: String, size: Float, weight: FontWeight = FontWeight.Normal, ink: Color = look.soft, most: Float = Float.POSITIVE_INFINITY, fixed: Boolean = false) =
        measure.measure(text, base.copy(color = ink, fontSize = if (fixed) with(scope) { size.dp.toSp() } else size.sp, fontWeight = weight, lineHeight = TextUnit.Unspecified, letterSpacing = 0.sp),
            overflow = TextOverflow.Ellipsis, maxLines = 1, softWrap = false,
            constraints = if (most.isFinite()) Constraints(maxWidth = most.toInt().coerceAtLeast(0)) else Constraints())
    fun wide(text: String, size: Float) = words(text, size).size.width.toFloat()

    /** `side` is 0 for their left there, 0.5 for their middle and 1 for their right. The height is that of their top. */
    fun write(text: String, x: Float, y: Float, side: Float = 0f, size: Float, weight: FontWeight = FontWeight.Normal, ink: Color = look.soft, most: Float = Float.POSITIVE_INFINITY, fixed: Boolean = false) {
        if (text.isEmpty()) return
        val set = words(text, size, weight, ink, most, fixed)
        scope.drawText(set, topLeft = Offset(x - set.size.width * side, y))
    }

    fun rule(a: Offset, b: Offset, width: Float, ink: Color, dash: Float? = null) =
        scope.drawLine(ink, a, b, px(width), pathEffect = dash?.let { PathEffect.dashPathEffect(floatArrayOf(px(it), px(it))) })
    /** The thinnest line the screen has, at any density. */
    fun hair(a: Offset, b: Offset, ink: Color) = scope.drawLine(ink, a, b, maxOf(1f, px(0.75f)))
    fun disc(c: Offset, radius: Float, ink: Color, ring: Float = 0f) {
        if (ring > 0) scope.drawCircle(look.paper, px(radius + ring), c)
        scope.drawCircle(ink, px(radius), c)
    }
    /** A box with each corner as round as it is said: top left, top right, bottom right, bottom left. */
    fun slab(left: Float, top: Float, right: Float, bottom: Float, ink: Color, vararg round: Float) {
        if (right <= left || bottom <= top) return
        val most = minOf(right - left, bottom - top)
        val r = List(4) { CornerRadius(minOf(px(round.getOrElse(it) { round.firstOrNull() ?: 0f }), most)) }
        scope.drawPath(Path().apply { addRoundRect(RoundRect(left, top, right, bottom, r[0], r[1], r[2], r[3])) }, ink)
    }
    fun stroke(path: Path, width: Float, ink: Color, dash: Float? = null) = scope.drawPath(path, ink,
        style = Stroke(px(width), cap = StrokeCap.Round, join = StrokeJoin.Round, pathEffect = dash?.let { PathEffect.dashPathEffect(floatArrayOf(px(it), px(it))) }))
}
