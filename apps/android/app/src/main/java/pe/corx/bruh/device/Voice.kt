// Reads a message aloud using Android's native TextToSpeech, stripping Markdown and code fences.
package pe.corx.bruh.device

import android.content.Context
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.Locale
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.launch

object Voice {
    private val main = MainScope()
    private var tts: TextToSpeech? = null
    private var ready = false
    private var pending: Pair<String, String>? = null

    /** The key (`talk/item`) of the message currently being read aloud, or null. */
    var reading by mutableStateOf<String?>(null)
        private set

    fun toggle(context: Context, key: String, text: String) {
        if (reading == key) {
            stop()
            return
        }
        stop()
        val words = plain(text)
        if (words.isEmpty()) return
        val engine = tts
        if (engine != null && ready) {
            speak(engine, key, words)
        } else {
            reading = key
            pending = key to words
            if (tts == null) {
                val app = context.applicationContext
                lateinit var created: TextToSpeech
                created = TextToSpeech(app) { status ->
                    main.launch {
                        if (status == TextToSpeech.SUCCESS) {
                            ready = true
                            created.setOnUtteranceProgressListener(
                                object : UtteranceProgressListener() {
                                    override fun onStart(utteranceId: String?) = Unit
                                    override fun onDone(utteranceId: String?) {
                                        main.launch { if (reading == utteranceId) reading = null }
                                    }
                                    @Deprecated("Deprecated in Java")
                                    override fun onError(utteranceId: String?) {
                                        main.launch { if (reading == utteranceId) reading = null }
                                    }
                                    override fun onError(utteranceId: String?, errorCode: Int) {
                                        main.launch { if (reading == utteranceId) reading = null }
                                    }
                                },
                            )
                            val waiting = pending
                            pending = null
                            if (waiting != null && reading == waiting.first) {
                                speak(created, waiting.first, waiting.second)
                            }
                        } else {
                            ready = false
                            pending = null
                            reading = null
                        }
                    }
                }
                tts = created
            }
        }
    }

    private fun speak(engine: TextToSpeech, key: String, words: String) {
        runCatching { engine.language = Locale.getDefault() }
        reading = key
        val res = engine.speak(words, TextToSpeech.QUEUE_FLUSH, null, key)
        if (res != TextToSpeech.SUCCESS) reading = null
    }

    fun stop() {
        pending = null
        if (reading != null) {
            runCatching { tts?.stop() }
            reading = null
        }
    }

    /** Strips Markdown formatting and fenced code/special blocks so speech sounds natural. */
    fun plain(text: String): String {
        var fenced = false
        val lines = mutableListOf<String>()
        for (raw in text.lineSequence()) {
            val trimmed = raw.trim()
            if (trimmed.startsWith("```")) {
                fenced = !fenced
                continue
            }
            if (fenced) continue
            val bare = trimmed
                .dropWhile { it in "#>-*| " }
                .replace(Regex("!\\[([^\\]]*)]\\([^)]*\\)"), "$1")
                .replace(Regex("\\[([^\\]]+)]\\([^)]*\\)"), "$1")
                .replace(Regex("[*_~`]+"), "")
                .trim()
            if (bare.isNotEmpty()) lines += bare
        }
        return lines.joinToString(".\n")
            .replace("..\n", ".\n")
            .replace(":.\n", ":\n")
            .replace("?.\n", "?\n")
            .replace("!.\n", "!\n")
    }
}
