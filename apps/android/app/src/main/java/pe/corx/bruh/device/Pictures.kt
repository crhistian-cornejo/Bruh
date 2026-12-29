package pe.corx.bruh.device

import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import java.net.URL
import javax.net.ssl.HttpsURLConnection
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

object Pictures {
    /** The sites whose photos the user asked to see, until the app closes. */
    var allowed by mutableStateOf(emptySet<String>())

    private val kept = object : LruCache<String, ImageBitmap>(16 * 1024 * 1024) { override fun sizeOf(key: String, value: ImageBitmap) = value.width * value.height * 4 }
    fun kept(url: String): ImageBitmap? = kept.get(url)
    suspend fun load(url: String) = withContext(Dispatchers.IO) { download(url) }?.also { kept.put(url, it) }
}

/** An https picture, small and capped. One that does not come leaves no hole with an error in it: just the grey. */
private fun download(url: String): ImageBitmap? = runCatching {
    val line = URL(url).openConnection() as HttpsURLConnection
    line.connectTimeout = 6_000; line.readTimeout = 6_000
    try {
        val bytes = line.inputStream.use { input ->
            val out = java.io.ByteArrayOutputStream()
            val some = ByteArray(16 * 1024)
            while (true) { val n = input.read(some); if (n < 0) break; out.write(some, 0, n); if (out.size() > 4 * 1024 * 1024) return null }
            out.toByteArray()
        }
        val look = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, look)
        var down = 1
        while (look.outWidth / down > 900 || look.outHeight / down > 900) down *= 2
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = down })?.asImageBitmap()
    } finally { line.disconnect() }
}.getOrNull()
