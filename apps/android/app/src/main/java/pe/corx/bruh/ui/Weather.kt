// The weather of a block: a snapshot of when it was looked at, that says the same when it is opened later.
package pe.corx.bruh.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import pe.corx.bruh.R
import pe.corx.bruh.md.*

private fun drawing(icon: String?, condition: String?) = when (sky(icon, condition)) {
    Sky.SUN -> Icons.Rounded.WbSunny; Sky.MOON -> Icons.Rounded.Bedtime; Sky.PARTLY -> Icons.Rounded.WbCloudy; Sky.CLOUD -> Icons.Rounded.Cloud
    Sky.RAIN -> Icons.Rounded.WaterDrop; Sky.STORM -> Icons.Rounded.Thunderstorm; Sky.SNOW -> Icons.Rounded.AcUnit; Sky.FOG -> Icons.Rounded.Dehaze
    Sky.WIND -> Icons.Rounded.Air; Sky.UNKNOWN -> Icons.Rounded.Thermostat
}
private fun degrees(n: Double) = number(n, 2) + "°"

@OptIn(ExperimentalLayoutApi::class)
@Composable fun WeatherCard(block: Weather) = Card {
    val type = MaterialTheme.typography
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Icon(Icons.Rounded.Place, null, Modifier.padding(top = 1.dp).size(17.dp), inks.soft)
        Text(block.location, Modifier.weight(1f), style = type.titleSmall)
        block.asOf?.let { Text(it, Modifier.widthIn(max = 150.dp), style = type.labelSmall, color = inks.soft, textAlign = TextAlign.End) }
    }
    // The condition takes a line of its own when there is no room beside the figure.
    FlowRow(horizontalArrangement = Arrangement.spacedBy(16.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(drawing(block.icon, block.condition), null, Modifier.size(36.dp), inks.ink)
            Text(number(block.temp, 2) + block.unit, style = type.displaySmall.copy(fontFeatureSettings = "tnum"), maxLines = 1)
        }
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(block.condition, style = type.bodyMedium.copy(fontWeight = FontWeight.Medium))
            Extremes(block.min, block.max)
        }
    }
    if (block.days.isNotEmpty()) Column {
        val scale = block.scale
        block.days.forEach { day -> HorizontalDivider(color = inks.line); DayRow(day, scale) }
    }
}

/** Even one alone says which it is, so a high is never taken for a low. */
@Composable private fun Extremes(low: Double?, high: Double?) {
    if (low == null && high == null) return
    val style = MaterialTheme.typography.labelMedium.copy(fontFeatureSettings = "tnum")
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        listOf(R.string.weather_low to low, R.string.weather_high to high).forEach { (name, value) ->
            if (value != null) Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) { Text(stringResource(name), style = style, color = inks.soft); Text(degrees(value), style = style) }
        }
    }
}

@Composable private fun DayRow(day: WeatherDay, scale: ClosedFloatingPointRange<Double>?) {
    val type = MaterialTheme.typography
    val named = @Composable { modifier: Modifier ->
        Row(modifier, Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
            Icon(drawing(day.icon, day.condition), null, Modifier.size(20.dp), inks.ink)
            Column {
                Text(day.day, style = type.labelLarge)
                day.condition?.let { Text(it, style = type.labelSmall, color = inks.soft, maxLines = 2) }
            }
        }
    }
    val low = day.min
    val high = day.max
    val figures = @Composable { modifier: Modifier ->
        if (low != null && high != null && scale != null) {
            val said = stringResource(R.string.weather_range, degrees(low), degrees(high))
            val style = type.labelMedium.copy(fontFeatureSettings = "tnum")
            Row(modifier.clearAndSetSemantics { contentDescription = said }, Arrangement.spacedBy(7.dp), Alignment.CenterVertically) {
                Text(degrees(low), Modifier.widthIn(min = 36.dp), style = style, color = inks.soft, textAlign = TextAlign.End, maxLines = 1)
                Spread(low, high, scale, Modifier.weight(1f))
                Text(degrees(high), Modifier.widthIn(min = 36.dp), style = style, maxLines = 1)
            }
        } else Extremes(low, high)
    }
    // With large text the figures go under the day.
    if (LocalDensity.current.fontScale >= 1.3f) Column(Modifier.fillMaxWidth().padding(vertical = 9.dp).semantics(mergeDescendants = true) { }, Arrangement.spacedBy(6.dp)) { named(Modifier); figures(Modifier.fillMaxWidth()) }
    else Row(Modifier.fillMaxWidth().padding(vertical = 9.dp).semantics(mergeDescendants = true) { }, Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        named(Modifier.weight(1f)); if (low != null && high != null && scale != null) figures(Modifier.weight(1f)) else figures(Modifier)
    }
}
/** The warm and the cold of a day inside those of all of them. */
@Composable private fun Spread(low: Double, high: Double, scale: ClosedFloatingPointRange<Double>, modifier: Modifier) {
    val ink = inks.ink
    Box(modifier.height(5.dp).clip(CircleShape).background(ink.copy(alpha = 0.09f)).drawBehind {
        val all = scale.endInclusive - scale.start
        val wide = maxOf(size.height, (size.width * (high - low) / all).toFloat())
        val x = minOf((size.width * (low - scale.start) / all).toFloat(), size.width - wide)
        drawRoundRect(ink.copy(alpha = 0.62f), Offset(x, 0f), Size(wide, size.height), CornerRadius(size.height / 2))
    })
}
