// Places, result cards, itineraries and questions. Tapping opens a map or a link; a question is in Asking.kt.
package pe.corx.bruh.ui

import pe.corx.bruh.R
import androidx.compose.ui.res.stringResource
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import pe.corx.bruh.device.Pictures
import pe.corx.bruh.logic.geo
import pe.corx.bruh.logic.photoFree
import pe.corx.bruh.logic.photoSite
import pe.corx.bruh.md.*

@Composable fun Made(value: Generated) = when (value) {
    is Chart -> ChartCard(value)
    is Places -> PlacesCard(value)
    is Cards -> CardRow(value)
    is Timeline -> TimelineCard(value)
    is Weather -> WeatherCard(value)
    is Form -> FormCard(value)
}

private fun Context.open(intent: Intent, say: (String) -> Unit) {
    runCatching { startActivity(intent) }.onFailure { say(getString(R.string.no_app)) }
}

/** Any app of maps that is installed, chosen by the user in the system's own list. */
fun Context.maps(where: String, say: (String) -> Unit) {
    val look = Intent(Intent.ACTION_VIEW, Uri.parse(where))
    // An empty list says less than a sentence.
    if (look.resolveActivity(packageManager) == null) say(getString(R.string.no_app)) else open(Intent.createChooser(look, getString(R.string.map_open)), say)
}

private fun stars(rating: Double, reviews: Int? = null) = "★ ${number(rating, 1)}" + (reviews?.let { " (${number(it.toDouble())})" } ?: "")

@Composable private fun Action(icon: androidx.compose.ui.graphics.vector.ImageVector, text: String, onClick: () -> Unit) {
    Row(Modifier.heightIn(min = 48.dp).clip(CircleShape).clickable(role = androidx.compose.ui.semantics.Role.Button, onClick = onClick).padding(horizontal = 10.dp),
        Arrangement.spacedBy(6.dp), Alignment.CenterVertically) {
        Icon(icon, null, Modifier.size(17.dp), inks.ink)
        Text(text, style = MaterialTheme.typography.labelMedium)
    }
}

@Composable fun Number(n: Int, on: Boolean) = Box(Modifier.size(26.dp).clip(CircleShape).background(if (on) inks.ink else inks.fill), Alignment.Center) {
    Text("$n", style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold), color = if (on) inks.card else inks.ink)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable private fun PlacesCard(block: Places) {
    val context = LocalContext.current
    val say = LocalSay.current
    val web = LocalUriHandler.current
    // With somewhere to leave from, the way to the first one is already seen.
    var picked by rememberSaveable { mutableIntStateOf(if (block.from != null) block.places.indexOfFirst { it.mapped } else -1) }
    var great by rememberSaveable { mutableStateOf(false) }
    Card(padding = 12.dp) {
        block.title?.let { Text(it, Modifier.padding(start = 4.dp, top = 4.dp), style = MaterialTheme.typography.titleSmall) }
        if (block.places.any { it.mapped }) SmallMap(block, picked, { picked = if (picked == it) -1 else it }) { great = true }
        if (great) GreatMap(block, picked, { picked = it }) { great = false }
        Column {
            block.places.forEachIndexed { i, place ->
                if (i > 0) HorizontalDivider()
                val on = picked == i
                Row(Modifier.fillMaxWidth().clip(Small).background(if (on) inks.fill else androidx.compose.ui.graphics.Color.Transparent)
                    .clickable { picked = if (on) -1 else i }.semantics { selected = on }.padding(8.dp), Arrangement.spacedBy(10.dp)) {
                    Number(i + 1, on)
                    Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
                        Text(place.name, style = MaterialTheme.typography.titleSmall)
                        val facts = listOfNotNull(place.rating?.let { stars(it, place.reviews) }, place.price, CATEGORIES[place.category]?.let { stringResource(it) })
                        if (facts.isNotEmpty()) Text(facts.joinToString("  ·  "), style = MaterialTheme.typography.bodySmall, color = inks.soft)
                        listOfNotNull(place.address, place.hours).forEach { Text(it, style = MaterialTheme.typography.bodySmall, color = inks.soft) }
                        place.note?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
                        place.image?.let { Remote(it, Modifier.fillMaxWidth().height(120.dp).padding(top = 6.dp).clip(Small)) }
                        FlowRow(Modifier.padding(top = 2.dp)) {
                            if (place.mapped || place.address != null) Action(Icons.Rounded.Directions, stringResource(R.string.directions)) {
                                context.maps(geo(place.lat, place.lon, if (place.mapped) place.name else "${place.name} ${place.address}", Uri::encode), say)
                            }
                            place.phone?.let { phone -> Action(Icons.Rounded.Call, stringResource(R.string.call)) { context.open(Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", phone, null)), say) } }
                            place.url?.let { url -> Action(Icons.Rounded.Language, stringResource(R.string.web)) { web.openUri(url) } }
                        }
                    }
                }
            }
        }
        if (block.more > 0) Text(stringResource(R.string.and_more, block.more), style = MaterialTheme.typography.labelSmall, color = inks.soft)
    }
}

private val CATEGORIES = mapOf("restaurant" to R.string.cat_restaurant, "cafe" to R.string.cat_cafe, "bar" to R.string.cat_bar, "hotel" to R.string.cat_hotel,
    "shop" to R.string.cat_shop, "museum" to R.string.cat_museum, "park" to R.string.cat_park, "beach" to R.string.cat_beach, "health" to R.string.cat_health,
    "transport" to R.string.cat_transport)

@Composable private fun CardRow(block: Cards) {
    val web = LocalUriHandler.current
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        block.title?.let { Text(it, style = MaterialTheme.typography.titleSmall) }
        Row(Modifier.horizontalScroll(rememberScrollState()).height(IntrinsicSize.Max), Arrangement.spacedBy(10.dp)) {
            block.cards.forEach { card ->
                Column(Modifier.width(232.dp).fillMaxHeight().clip(Round).background(inks.card)
                    .then(card.url?.let { url -> Modifier.clickable(onClickLabel = stringResource(R.string.open_web)) { web.openUri(url) } } ?: Modifier)) {
                    card.image?.let { Remote(it, Modifier.fillMaxWidth().height(124.dp)) }
                    Column(Modifier.padding(14.dp), Arrangement.spacedBy(6.dp)) {
                        card.badge?.let { Text(it, Modifier.clip(CircleShape).background(inks.ink).padding(horizontal = 9.dp, vertical = 3.dp), style = MaterialTheme.typography.labelSmall, color = inks.card) }
                        Column {
                            Text(card.title, style = MaterialTheme.typography.titleMedium, maxLines = 2, overflow = TextOverflow.Ellipsis)
                            card.subtitle?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = inks.soft) }
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Bottom) {
                            card.price?.let { Text(it, style = MaterialTheme.typography.titleLarge) }
                            card.before?.let { val was = stringResource(R.string.before, it)
                                Text(it, Modifier.semantics { contentDescription = was }, style = MaterialTheme.typography.bodySmall.copy(textDecoration = TextDecoration.LineThrough), color = inks.soft) }
                        }
                        card.rating?.let { Text(stars(it), style = MaterialTheme.typography.labelMedium, color = inks.soft) }
                        card.facts.forEach { (name, value) ->
                            Row(Modifier.semantics(mergeDescendants = true) { }, Arrangement.spacedBy(8.dp)) {
                                Text(name, Modifier.weight(1f), style = MaterialTheme.typography.bodySmall, color = inks.soft)
                                Text(value, style = MaterialTheme.typography.labelMedium)
                            }
                        }
                    }
                }
            }
        }
        if (block.more > 0) Text(stringResource(R.string.and_more, block.more), style = MaterialTheme.typography.labelSmall, color = inks.soft)
    }
}

@Composable private fun TimelineCard(block: Timeline) {
    val context = LocalContext.current
    val say = LocalSay.current
    Card(gap = 0.dp) {
        block.title?.let { Text(it, Modifier.padding(bottom = 12.dp), style = MaterialTheme.typography.titleSmall) }
        val done = stringResource(R.string.done)
        block.steps.forEachIndexed { i, step ->
            Row(Modifier.height(IntrinsicSize.Min).semantics(mergeDescendants = true) { if (step.done) stateDescription = done }, Arrangement.spacedBy(12.dp)) {
                Column(Modifier.width(20.dp).fillMaxHeight(), horizontalAlignment = Alignment.CenterHorizontally) {
                    Icon(if (step.done) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked, null, Modifier.size(20.dp), inks.ink)
                    if (i < block.steps.lastIndex) Box(Modifier.width(1.5.dp).weight(1f).background(inks.line))
                }
                Column(Modifier.weight(1f).padding(bottom = if (i < block.steps.lastIndex) 14.dp else 0.dp), Arrangement.spacedBy(2.dp)) {
                    step.time?.let { Text(it, style = MaterialTheme.typography.labelMedium.copy(fontFeatureSettings = "tnum"), color = inks.soft) }
                    Text(step.title, style = MaterialTheme.typography.titleSmall)
                    step.detail?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = inks.soft) }
                    if (step.lat != null) Action(Icons.Rounded.Directions, stringResource(R.string.directions)) { context.maps(geo(step.lat, step.lon, step.title, Uri::encode), say) }
                }
            }
        }
        if (block.more > 0) Text(stringResource(R.string.and_more, block.more), style = MaterialTheme.typography.labelSmall, color = inks.soft)
    }
}

/** A picture from the web. One from a site that is not known is not asked for until the user touches it. */
@Composable private fun Remote(url: String, modifier: Modifier) {
    val site = photoSite(url)
    val free = photoFree(url, Pictures.allowed)
    val picture by produceState(if (free) Pictures.kept(url) else null, url, free) { if (free && value == null) value = Pictures.load(url) }
    Box(modifier.background(inks.fill), Alignment.Center) {
        if (!free && site != null) Column(Modifier.fillMaxSize().clickable(role = androidx.compose.ui.semantics.Role.Button) { Pictures.allowed += site }.padding(10.dp),
            Arrangement.spacedBy(6.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
            Icon(Icons.Rounded.Image, null, Modifier.size(22.dp), inks.soft)
            Text(stringResource(R.string.load_photos, site), style = MaterialTheme.typography.labelSmall, color = inks.soft, textAlign = TextAlign.Center, maxLines = 3)
        }
        picture?.let { Image(it, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) }
    }
}
