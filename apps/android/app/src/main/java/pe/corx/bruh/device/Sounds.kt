// The sounds of the computer (`crates/system/sounds`), levelled with BS.1770 loudness and soft filters
// matching `system/src/chime.rs` and `Sounds.swift`, played off the main thread without interrupting music.
package pe.corx.bruh.device

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sqrt
import kotlin.math.tan
import pe.corx.bruh.R

class Sounds(private val context: Context) {
    enum class Kind(
        val label: Int,
        val files: List<String>,
        val levelDb: Double,
        val weight: Int,
    ) {
        SEND(R.string.sound_send, listOf("manda-0", "manda-1"), -32.0, 2),
        QUEUE(R.string.sound_queue, listOf("encola-0", "encola-1"), -35.0, 1),
        RECEIVE(R.string.sound_receive, listOf("receive-0", "receive-1"), -32.0, 2),
        ASK(R.string.sound_ask, listOf("ask-0", "ask-1"), -30.0, 3),
        FAIL(R.string.sound_fail, listOf("fail-0", "fail-1"), -30.0, 3),
        STOP(R.string.sound_stop, listOf("golpe-1"), -32.0, 2),
        OPEN(R.string.sound_open, listOf("abre-0", "abre-1"), -35.0, 1),
        CLOSE(R.string.sound_close, listOf("cierra-0", "cierra-1"), -35.0, 1),
        PICK(R.string.sound_pick, listOf("clic-0", "clic-1"), -35.0, 1),
        ON(R.string.sound_on, listOf("enciende-0", "enciende-1"), -35.0, 1),
        OFF(R.string.sound_off, listOf("apaga-0", "apaga-1"), -35.0, 1),
        REACT(R.string.sound_react, listOf("reacciona-0", "reacciona-1"), -35.0, 2),
        ERASE(R.string.sound_erase, listOf("borra-0", "borra-1"), -35.0, 2),
        COPY(R.string.sound_copy, listOf("copia-0", "copia-1"), -35.0, 2),
        LINK(R.string.sound_link, listOf("enlace-0", "enlace-1"), -32.0, 2),
        TAP(R.string.sound_tap, listOf("tap-2", "tap-1"), -35.0, 1),
        NOTICE(R.string.sound_notice, listOf("notice-0", "notice-1"), -32.0, 1),
    }

    data class Timbre(val key: String, val label: Int, val file: String)

    private val executor = Executors.newSingleThreadExecutor { r -> Thread(r, "bruh-sounds").apply { isDaemon = true } }
    private val cache = ConcurrentHashMap<String, ByteArray>()
    private val activeTracks = mutableListOf<AudioTrack>()
    private var turn = 0
    private var lastAtMs = 0L
    private var lastWeight = 0

    fun play(kind: Kind, enabled: Boolean, always: Boolean = false) {
        if (!enabled && !always) return
        dispatch(kind.files, kind.levelDb, kind.weight)
    }

    fun playAgent(sound: String?, tone: Int, enabled: Boolean, always: Boolean = false) {
        if (!enabled && !always) return
        val chosen = sound.orEmpty()
        if (chosen == "ninguno" || chosen == "silencio") return
        val found = TIMBRES.find { it.key == chosen } ?: TIMBRES[abs(tone) % TIMBRES.size]
        dispatch(listOf(found.file), -32.0, 2)
    }

    private fun dispatch(files: List<String>, levelDb: Double, weight: Int) {
        executor.execute {
            val now = System.currentTimeMillis()
            if (now - lastAtMs < 70L && lastWeight >= weight) return@execute
            // Respect silent / vibrate ringer mode so UI sounds stay polite.
            val audio = context.getSystemService(AudioManager::class.java)
            if (audio != null && audio.ringerMode != AudioManager.RINGER_MODE_NORMAL) return@execute
            if (Voice.reading != null) return@execute
            lastAtMs = now
            lastWeight = weight
            turn++
            val chosen = files[turn % files.size]
            val pcm = loadPcm(chosen, levelDb) ?: return@execute
            playPcm(pcm)
        }
    }

    private fun loadPcm(name: String, levelDb: Double): ByteArray? {
        val key = "$name:$levelDb"
        cache[key]?.let { return it }
        val raw = runCatching { context.assets.open("sounds/$name.wav").use { it.readBytes() } }.getOrNull() ?: return null
        val pcm = levelPcm(raw, levelDb) ?: return null
        cache[key] = pcm
        return pcm
    }

    private fun playPcm(pcm: ByteArray) {
        // Release finished tracks so AudioTrack resources never leak.
        activeTracks.removeAll { track ->
            if (track.playState != AudioTrack.PLAYSTATE_PLAYING) {
                runCatching { track.release() }
                true
            } else false
        }
        runCatching {
            val track = AudioTrack.Builder()
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build(),
                )
                .setAudioFormat(
                    AudioFormat.Builder()
                        .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                        .setSampleRate(SAMPLE_RATE)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                        .build(),
                )
                .setTransferMode(AudioTrack.MODE_STATIC)
                .setBufferSizeInBytes(pcm.size)
                .build()
            track.write(pcm, 0, pcm.size)
            track.setVolume(0.65f)
            track.play()
            activeTracks += track
            while (activeTracks.size > 6) {
                val oldest = activeTracks.removeAt(0)
                runCatching { oldest.stop(); oldest.release() }
            }
        }
    }

    companion object {
        const val SAMPLE_RATE = 44_100

        val TIMBRES: List<Timbre> = listOf(
            Timbre("gota", R.string.timbre_gota, "gota-0"),
            Timbre("kalimba", R.string.timbre_kalimba, "kalimba-0"),
            Timbre("cristal", R.string.timbre_cristal, "cristal-0"),
            Timbre("madera", R.string.timbre_madera, "madera-0"),
            Timbre("arpa", R.string.timbre_arpa, "glis-2"),
            Timbre("robot", R.string.timbre_robot, "droide-0"),
            Timbre("pajaro", R.string.timbre_pajaro, "pajaro-0"),
            Timbre("piano", R.string.timbre_piano, "teclas-2"),
            Timbre("burbuja", R.string.timbre_burbuja, "burbuja-1"),
            Timbre("cuerda", R.string.timbre_cuerda, "cuerda-1"),
        )

        /**
         * Levels a 16-bit mono 44.1 kHz WAV file using BS.1770 K-weighted loudness and 70 Hz–5 kHz softening,
         * returning raw 16-bit little-endian PCM bytes ready for [AudioTrack].
         */
        fun levelPcm(wav: ByteArray, levelDb: Double): ByteArray? {
            if (wav.size <= 46) return null
            val rate = SAMPLE_RATE.toDouble()
            val count = (wav.size - 44) / 2
            if (count <= 0) return null
            val samples = DoubleArray(count)
            for (n in 0 until count) {
                val off = 44 + n * 2
                val lo = wav[off].toInt() and 0xFF
                val hi = wav[off + 1].toInt()
                val raw = (hi shl 8) or lo
                val fadeIn = min(1.0, n / (0.0015 * rate))
                val fadeOut = min(1.0, (count - 1 - n) / (0.030 * rate))
                samples[n] = (raw / 32768.0) * fadeIn * fadeOut
            }
            // Nothing under 70 Hz, and soften sharp edges above 5 kHz.
            val low = exp(-2.0 * PI * 70.0 / rate)
            val high = 1.0 - exp(-2.0 * PI * 5000.0 / rate)
            var floor = 0.0
            var before = 0.0
            var round = 0.0
            var peak = 0.0
            for (n in 0 until count) {
                floor = low * (floor + samples[n] - before)
                before = samples[n]
                round += high * (floor - round)
                samples[n] = round
                peak = max(peak, abs(round))
            }
            val loud = loudness(samples, rate)
            if (peak <= 0.0 || loud <= 0.0) return null
            val gain = min(10.0.pow(levelDb / 20.0) / loud, 0.22 / peak)
            val out = ByteArray(count * 2)
            for (n in 0 until count) {
                val fade = min(1.0, n / 22.0) * min(1.0, (count - 1 - n) / 220.0)
                val v = (samples[n] * gain * fade).coerceIn(-1.0, 1.0)
                val s = (v * 32767.0).toInt()
                out[n * 2] = (s and 0xFF).toByte()
                out[n * 2 + 1] = ((s shr 8) and 0xFF).toByte()
            }
            return out
        }

        private fun loudness(samples: DoubleArray, rate: Double): Double {
            val weighed = samples.copyOf()
            biquad(weighed, rate, shelf = true)
            biquad(weighed, rate, shelf = false)
            val window = (0.1 * rate).toInt().coerceAtLeast(1)
            val hop = (0.01 * rate).toInt().coerceAtLeast(1)
            var most = 0.0
            var start = 0
            do {
                val end = min(start + window, weighed.size)
                var sum = 0.0
                for (n in start until end) sum += weighed[n] * weighed[n]
                most = max(most, sqrt(sum / window))
                start += hop
            } while (start + window <= weighed.size)
            return most
        }

        private fun biquad(x: DoubleArray, rate: Double, shelf: Boolean) {
            val freq = if (shelf) 1681.974450955533 else 38.13547087602444
            val q = if (shelf) 0.7071752369554196 else 0.5003270373238773
            val k = tan(PI * freq / rate)
            val a0 = 1.0 + k / q + k * k
            val gain = 10.0.pow(3.999843853973347 / 20.0)
            val mid = gain.pow(0.4996667741545416)
            val b0 = if (shelf) (gain + mid * k / q + k * k) / a0 else 1.0
            val b1 = if (shelf) 2.0 * (k * k - gain) / a0 else -2.0
            val b2 = if (shelf) (gain - mid * k / q + k * k) / a0 else 1.0
            val a1 = 2.0 * (k * k - 1.0) / a0
            val a2 = (1.0 - k / q + k * k) / a0
            var x1 = 0.0; var x2 = 0.0; var y1 = 0.0; var y2 = 0.0
            for (n in x.indices) {
                val y = b0 * x[n] + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2
                x2 = x1; x1 = x[n]; y2 = y1; y1 = y; x[n] = y
            }
        }
    }
}
