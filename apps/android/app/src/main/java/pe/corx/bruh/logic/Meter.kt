// How loud the user speaks, as bars, matching `voice/src/meter.rs`.
package pe.corx.bruh.logic

/** One bar every 40 ms. The recogniser tells its level when it likes, so each bar takes the last one it told. */
class Meter {
    class Bar(val at: Double, val value: Float)
    private val bars = ArrayDeque<Bar>()
    val recent: List<Bar> get() = bars.toList()

    /** Android's own decibels: about -2 in silence and 10 for a raised voice. */
    fun hear(rms: Float, now: Double) {
        val value = scale(rms)
        var at = bars.lastOrNull()?.at?.plus(STEP) ?: now
        // After a real pause the pace begins again.
        if (now - at > 0.4 || at > now + STEP) at = now
        val from = bars.lastOrNull()?.value ?: value
        val start = at
        while (at <= now) { bars.addLast(Bar(at, if (now > start) from + (value - from) * ((at - start) / (now - start)).toFloat() else value)); at += STEP }
        while (bars.size > 240) bars.removeFirst()
    }
    fun clear() = bars.clear()
    fun loudness(now: Double) = bars.filter { it.at <= now && now - it.at < 0.3 }.maxOfOrNull { it.value } ?: 0f
    /** The last ones, for the eyes of the figure. */
    fun five(now: Double) = List(5) { i -> val at = now - 0.1 - i * 0.05; bars.lastOrNull { it.at <= at && at - it.at < 0.12 }?.value ?: 0f }

    companion object {
        const val STEP = 0.04
        fun scale(rms: Float) = ((rms + 1f) / 10f).coerceIn(0f, 1f)
        fun now() = System.nanoTime() / 1e9
    }
}
