package pe.corx.bruh.device

import pe.corx.bruh.R
import pe.corx.bruh.logic.Meter
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** What one says, turned into text by the phone's own recogniser, on the device when it can. */
class Dictation(private val context: Context, private val said: (String) -> Unit, private val failed: (String) -> Unit) {
    var on by mutableStateOf(false); private set
    private var ear: SpeechRecognizer? = null
    val meter = Meter()
    /** What there was before speaking, to leave it as it was. */
    var before = ""; private set

    fun start(after: String) {
        val own = Build.VERSION.SDK_INT >= 31 && SpeechRecognizer.isOnDeviceRecognitionAvailable(context)
        if (!own && !SpeechRecognizer.isRecognitionAvailable(context)) return failed(context.getString(R.string.no_dictation))
        before = after
        meter.clear()
        val before = if (after.isEmpty()) "" else "$after "
        ear = if (own && Build.VERSION.SDK_INT >= 31) SpeechRecognizer.createOnDeviceSpeechRecognizer(context) else SpeechRecognizer.createSpeechRecognizer(context)
        ear?.setRecognitionListener(object : RecognitionListener {
            private fun hear(results: Bundle?) { results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.takeIf { it.isNotEmpty() }?.let { said(before + it) } }
            override fun onPartialResults(partial: Bundle?) = hear(partial)
            override fun onResults(results: Bundle?) { hear(results); stop() }
            override fun onError(error: Int) {
                if (error != SpeechRecognizer.ERROR_NO_MATCH && error != SpeechRecognizer.ERROR_SPEECH_TIMEOUT) failed(context.getString(R.string.cannot_dictate))
                stop()
            }
            override fun onReadyForSpeech(params: Bundle?) = Unit
            override fun onBeginningOfSpeech() = Unit
            override fun onRmsChanged(rms: Float) = meter.hear(rms, Meter.now())
            override fun onBufferReceived(buffer: ByteArray?) = Unit
            override fun onEndOfSpeech() = Unit
            override fun onEvent(type: Int, params: Bundle?) = Unit
        })
        ear?.startListening(Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true))
        on = true
    }

    fun stop() { on = false; ear?.destroy(); ear = null }
}
