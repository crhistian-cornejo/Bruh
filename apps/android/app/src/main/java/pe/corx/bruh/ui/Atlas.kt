// The map of the ```places block: where they are from one another, small in its card and whole over the screen, where it can be
// moved. There are no streets underneath: for those, it opens in the maps app of the phone.
package pe.corx.bruh.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.*
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import androidx.core.view.WindowCompat
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import pe.corx.bruh.R
import pe.corx.bruh.logic.*
import pe.corx.bruh.md.Places
import pe.corx.bruh.md.number

/** «350 m», «6,2 km», «84 km». */
fun far(metres: Double) = if (metres < 1000) "${number(metres, 0)}\u00a0m" else "${number(metres / 1000, if (metres < 10_000) 1 else 0)}\u00a0km"

/** Everything that has a place, the start with them. */
private fun Places.points() = places.mapNotNull { it.mark } + listOfNotNull(from?.let { Mark(it.lat, it.lon) })
private const val PIN = 12f

/** The paper with a faint graticule of the real world, the way and the pins. The chosen one goes last, over the others. */
private fun Sheet.atlas(places: Places, eye: Eye, picked: Int, start: String, under: Float = 0f) {
    val w = scope.size.width; val h = scope.size.height
    fun at(m: Mark) = eye.place(m, w, h).let { Offset(it.first, it.second) }
    val step = nice(eye.wide * 360 / 4)
    val scale = w / eye.wide
    val centre = eye.centre
    val around = (w.coerceAtLeast(h) / scale * 360 / step).toInt() / 2 + 2
    val lon0 = Math.round(centre.lon / step); val lat0 = Math.round(centre.lat / step)
    for (i in -around..around) {
        val x = at(Mark(0.0, (lon0 + i) * step)).x
        if (x in 0f..w) hair(Offset(x, 0f), Offset(x, h), look.over(0.07f))
        val lat = (lat0 + i) * step
        if (lat > -85 && lat < 85) at(Mark(lat, centre.lon)).y.let { y -> if (y in 0f..h) hair(Offset(0f, y), Offset(w, y), look.over(0.07f)) }
    }
    // Straight and dashed: it says from where to where, not by which streets.
    val from = places.from?.let { at(Mark(it.lat, it.lon)) }
    places.places.getOrNull(picked)?.mark?.let { to -> if (from != null) rule(from, at(to), 2f, look.over(0.6f), 6f) }
    val taken = mutableListOf<Rect>()
    from?.let { disc(it, 7f, look.ink, 2f); disc(it, 3f, look.paper); taken += Rect(it, px(9f)) }
    val pins = places.places.withIndex().mapNotNull { (i, p) -> p.mark?.let { i to at(it) } }.sortedBy { it.first == picked }
    pins.forEach { (i, c) ->
        val on = i == picked
        val r = if (on) PIN + 3 else PIN
        disc(c, r, if (on) look.ink else look.over(0.72f), 2f)
        val n = "${i + 1}"
        val set = words(n, 12f, FontWeight.Bold, look.paper, fixed = true)
        write(n, c.x, c.y - set.size.height / 2f, 0.5f, 12f, FontWeight.Bold, look.paper, fixed = true)
        taken += Rect(c, px(r + 2))
    }
    // Their names while they are few, under each pin where none falls on another.
    val names = listOfNotNull(from?.let { (places.from.name ?: start) to it to 9f }) + if (pins.size > 6) pins.filter { it.first == picked }.map { places.places[it.first].name to it.second to PIN + 5 }
        else pins.reversed().map { places.places[it.first].name to it.second to PIN + 5 }
    names.forEach { (named, down) ->
        val (name, c) = named
        val set = words(name, 11f, FontWeight.Medium, look.ink, px(130f))
        val spot = Rect(Offset(c.x - set.size.width / 2f, c.y + px(down)), Size(set.size.width.toFloat(), set.size.height.toFloat()))
        if (taken.any { it.overlaps(spot) }) return@forEach
        slab(spot.left - px(3f), spot.top, spot.right + px(3f), spot.bottom, look.over(0.04f).copy(alpha = 0.85f), 4f)
        write(name, spot.left, spot.top, size = 11f, weight = FontWeight.Medium, ink = look.ink, most = px(130f))
        taken += spot
    }
    val long = nice(eye.metres * 0.3)
    val bar = (long / eye.metres * w).toFloat()
    val foot = Offset(px(12f), h - px(12f) - under)
    rule(foot, foot + Offset(bar, 0f), 2f, look.soft)
    val said = words(far(long), 10.5f)
    write(far(long), foot.x, foot.y - said.size.height - px(3f), size = 10.5f)
}

/** Which pin is under the finger. */
private fun near(places: Places, eye: Eye, at: Offset, size: IntSize, reach: Float) = places.places.withIndex().mapNotNull { (i, p) ->
    p.mark?.let { m -> eye.place(m, size.width.toFloat(), size.height.toFloat()).let { i to (Offset(it.first, it.second) - at).getDistance() } }
}.minByOrNull { it.second }?.takeIf { it.second < reach }?.first

@Composable private fun said(places: Places) = places.places.count { it.mapped }.let { pluralStringResource(R.plurals.sketch, it, it) }

/** In its card it stays still, so that the conversation goes on moving under the finger. */
@Composable fun SmallMap(places: Places, picked: Int, pick: (Int) -> Unit, enlarge: () -> Unit) {
    val measure = rememberTextMeasurer(32)
    val look = look()
    val style = MaterialTheme.typography.labelSmall
    val start = stringResource(R.string.map_start)
    val said = said(places)
    Box(Modifier.fillMaxWidth().height(196.dp).clip(Small).background(look.over(0.04f))) {
        Canvas(Modifier.fillMaxSize().pointerInput(places) {
            detectTapGestures { at ->
                val eye = Eye.around(places.points(), size.width.toFloat(), size.height.toFloat()) ?: return@detectTapGestures
                near(places, eye, at, size, 32.dp.toPx())?.let(pick) ?: enlarge()
            }
        }.semantics { contentDescription = said }) {
            Eye.around(places.points(), size.width, size.height)?.let { Sheet(this, measure, look, style).atlas(places, it, picked, start) }
        }
        MapButton(Icons.Rounded.OpenInFull, stringResource(R.string.map_enlarge), Modifier.align(Alignment.TopEnd).padding(4.dp), enlarge)
    }
}

@Composable private fun MapButton(icon: androidx.compose.ui.graphics.vector.ImageVector, name: String, modifier: Modifier = Modifier, onClick: () -> Unit) =
    Box(modifier.size(48.dp).clip(CircleShape).clickable(role = androidx.compose.ui.semantics.Role.Button, onClickLabel = name, onClick = onClick), Alignment.Center) {
        Box(Modifier.size(38.dp).shadow(3.dp, CircleShape).background(inks.card, CircleShape), Alignment.Center) { Icon(icon, name, Modifier.size(19.dp), inks.ink) }
    }
private val CircleShape = androidx.compose.foundation.shape.CircleShape

/** Over the whole screen: it is dragged, pinched, and each pin says what it is. */
@Composable fun GreatMap(places: Places, picked: Int, pick: (Int) -> Unit, close: () -> Unit) = Dialog(close, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
    val dark = LocalDark.current
    val view = LocalView.current
    // The window of a dialog is another one: its clock and its battery have to be read over this paper too.
    SideEffect {
        (view.parent as? DialogWindowProvider)?.window?.let { WindowCompat.getInsetsController(it, view).run { isAppearanceLightStatusBars = !dark; isAppearanceLightNavigationBars = !dark } }
    }
    val measure = rememberTextMeasurer(64)
    val look = look(inks.card)
    val style = MaterialTheme.typography.labelSmall
    val start = stringResource(R.string.map_start)
    val said = said(places)
    val reduced = LocalReduced.current
    val context = LocalContext.current
    val say = LocalSay.current
    val scope = rememberCoroutineScope()
    var size by remember { mutableStateOf(IntSize.Zero) }
    var eye by remember { mutableStateOf<Eye?>(null) }
    var going by remember { mutableStateOf<Job?>(null) }
    // What the card and the title cover does not count: every pin is seen from the start.
    val density = LocalDensity.current
    var card by remember { mutableIntStateOf(0) }
    val head = with(density) { 96.dp.toPx() }
    val whole = {
        val free = (size.height - card - head).coerceAtLeast(size.height * 0.3f)
        Eye.around(places.points(), size.width.toFloat(), free)?.moved(0f, (head - card) / 2, size.width.toFloat())
    }
    // It goes there by itself, until a finger takes it.
    val go = { to: Eye? ->
        val from = eye
        going?.cancel()
        if (to != null && from != null) going = scope.launch {
            if (reduced) eye = to else Animatable(0f).animateTo(1f, soft()) { eye = Eye.between(from, to, value) }
        }
    }
    val closer = { times: Float -> go(eye?.closer(times, size.width / 2f, size.height / 2f, size.width.toFloat(), size.height.toFloat())) }
    LaunchedEffect(size, card > 0) { if (eye == null && size.height > 0 && card > 0) eye = whole() }
    Box(Modifier.fillMaxSize().background(look.over(0.04f))) {
        Canvas(Modifier.fillMaxSize()
            // Turning the phone starts again from all of them: what was looked at may no longer fit.
            .onSizeChanged { if (it != size) { size = it; going?.cancel(); eye = null } }
            .pointerInput(places) {
                detectTransformGestures { at, pan, zoom, _ ->
                    going?.cancel()
                    eye = eye?.moved(pan.x, pan.y, size.width.toFloat())?.closer(zoom, at.x, at.y, size.width.toFloat(), size.height.toFloat())
                }
            }
            .pointerInput(places) {
                detectTapGestures(onDoubleTap = { at -> go(eye?.closer(2.2f, at.x, at.y, size.width.toFloat(), size.height.toFloat())) }) { at ->
                    pick(eye?.let { near(places, it, at, size, 32.dp.toPx()) } ?: -1)
                }
            }
            .semantics { contentDescription = said }) {
            eye?.let { Sheet(this, measure, look, style).atlas(places, it, picked, start, card.toFloat()) }
        }
        Row(Modifier.align(Alignment.TopCenter).fillMaxWidth().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)).padding(8.dp), verticalAlignment = Alignment.CenterVertically) {
            MapButton(Icons.Rounded.Close, stringResource(R.string.close), onClick = close)
            Text(places.title.orEmpty(), Modifier.weight(1f).padding(horizontal = 8.dp), style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth()) {
            Column(Modifier.align(Alignment.End).padding(end = 8.dp)) {
                MapButton(Icons.Rounded.Add, stringResource(R.string.map_closer)) { closer(2f) }
                MapButton(Icons.Rounded.Remove, stringResource(R.string.map_further)) { closer(0.5f) }
                MapButton(Icons.Rounded.ZoomOutMap, stringResource(R.string.map_all)) { go(whole()) }
            }
            val place = places.places.getOrNull(picked)
            Card(Modifier.onSizeChanged { card = it.height }.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal)).padding(horizontal = 12.dp).padding(bottom = 8.dp).align(Alignment.CenterHorizontally).widthIn(max = 520.dp).shadow(6.dp, Round), padding = 14.dp, gap = 8.dp) {
                if (place != null) Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("${picked + 1}. ${place.name}", style = MaterialTheme.typography.titleSmall)
                    val away = places.from?.let { f -> place.mark?.let { far(apart(Mark(f.lat, f.lon), it)) } }?.let { stringResource(R.string.map_straight, it, places.from.name ?: start) }
                    listOfNotNull(place.address, away).forEach { Text(it, style = MaterialTheme.typography.bodySmall, color = inks.soft) }
                } else Text(stringResource(R.string.map_hint), style = MaterialTheme.typography.bodySmall, color = inks.soft)
                val at = place?.mark
                Pill(stringResource(R.string.map_open), { context.maps(if (at != null) geo(at.lat, at.lon, place.name, android.net.Uri::encode) else (eye ?: return@Pill).geo(), say) }, Modifier.fillMaxWidth(), filled = true)
            }
        }
    }
}
