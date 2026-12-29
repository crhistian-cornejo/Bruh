// The ```weather block, read as strictly as the computer does (`weather` in `core/src/ui.rs`): a scale or a figure that is not said is
// never guessed.
package pe.corx.bruh.md

import kotlinx.serialization.json.*
import pe.corx.bruh.R

data class WeatherDay(val day: String, val condition: String?, val icon: String?, val min: Double?, val max: Double?)
/** What the weather was when it was looked at, and the days that came with it. */
data class Weather(
    val location: String, val temp: Double, val unit: String, val condition: String, val icon: String?, val asOf: String?,
    val min: Double?, val max: Double?, val days: List<WeatherDay>,
) : Generated {
    /** The range all the days share. Only complete ranges count, and a single temperature needs no scale. */
    val scale: ClosedFloatingPointRange<Double>? get() {
        val whole = days.filter { it.min != null && it.max != null }
        val low = whole.minOfOrNull { it.min!! } ?: return null
        val high = whole.maxOf { it.max!! }
        return if (high > low) low..high else null
    }
}

enum class Sky { SUN, MOON, PARTLY, CLOUD, RAIN, STORM, SNOW, FOG, WIND, UNKNOWN }
private val SKIES = mapOf(
    Sky.SUN to setOf("sun", "sunny", "soleado", "sol", "晴"), Sky.MOON to setOf("moon", "clear_night", "noche despejada"),
    Sky.PARTLY to setOf("partly_cloudy", "partly cloudy", "parcialmente nublado", "晴间多云"),
    Sky.CLOUD to setOf("cloud", "cloudy", "overcast", "nublado", "cubierto", "多云", "阴"),
    Sky.RAIN to setOf("rain", "rainy", "drizzle", "showers", "lluvia", "llovizna", "雨", "小雨"),
    Sky.STORM to setOf("storm", "thunderstorm", "tormenta", "tormenta eléctrica", "雷雨"), Sky.SNOW to setOf("snow", "snowy", "nieve", "雪"),
    Sky.FOG to setOf("fog", "mist", "foggy", "niebla", "neblina", "雾"), Sky.WIND to setOf("wind", "windy", "viento", "ventoso", "大风"),
)
/** The drawing for a word of the weather: by its icon or, if that is not known, by its condition. */
fun sky(icon: String?, condition: String?): Sky =
    listOf(icon, condition).firstNotNullOfOrNull { word -> SKIES.entries.find { word?.trim()?.lowercase() in it.value }?.key } ?: Sky.UNKNOWN

internal fun weather(box: JsonObject): Weather {
    fun words(v: JsonElement?) = (v as? JsonPrimitive)?.takeIf { p -> p.isString && p.content.trim().none(Char::isISOControl) }?.let(::line)
    fun required(key: String) = words(box[key]) ?: throw Problem(R.string.bad_missing, key)
    val location = required("location")
    val condition = required("condition")
    val unit = (box["unit"] as? JsonPrimitive)?.takeIf { it.isString }?.let { scale(it.content) } ?: throw Problem(R.string.bad_weather_unit)
    val temp = temperature(box["temp"] ?: box["temperature"], unit) ?: throw Problem(R.string.bad_weather_temp)
    fun range(row: JsonObject): Pair<Double?, Double?> {
        val low = temperature(row["min"], unit)
        val high = temperature(row["max"], unit)
        return if (low != null && high != null && low > high) null to null else low to high
    }
    val days = (box["daily"] as? JsonArray).orEmpty().asSequence().mapNotNull { row ->
        if (row !is JsonObject) return@mapNotNull null
        val day = words(row["day"]) ?: return@mapNotNull null
        // A day in another scale is left out: it would be read in this one.
        val other = row["unit"]
        if (other != null && other !is JsonNull && ((other as? JsonPrimitive)?.takeIf { it.isString }?.let { scale(it.content) } != unit)) return@mapNotNull null
        val (low, high) = range(row)
        val said = words(row["condition"])
        if (low == null && high == null && said == null) null else WeatherDay(day, said, words(row["icon"]), low, high)
    }.take(7).toList()
    val (low, high) = range(box)
    return Weather(location, temp, unit, condition, words(box["icon"]), words(box["as_of"]), low, high, days)
}
/** Never guessed from the place nor from the size of a reading. */
private fun scale(unit: String): String? = when (unit.trim { it in "° " }.lowercase()) {
    "c", "celsius", "℃" -> "°C"
    "f", "fahrenheit", "℉" -> "°F"
    else -> null
}
private fun temperature(v: JsonElement?, unit: String): Double? {
    val box = (v as? JsonPrimitive)?.takeIf { it !is JsonNull } ?: return null
    val value = if (!box.isString) box.doubleOrNull else {
        val bare = box.content.trim()
        val digits = bare.trimEnd { it.isLetter() || it in "°℃℉" || it.isWhitespace() }
        val suffix = bare.substring(digits.length).trim()
        if (suffix.isNotEmpty() && suffix != "°" && scale(suffix) != unit) return null
        digits.replace('−', '-').replace(',', '.').toDoubleOrNull()
    }
    return value?.takeIf { it in if (unit == "°C") -100.0..100.0 else -148.0..212.0 }
}
