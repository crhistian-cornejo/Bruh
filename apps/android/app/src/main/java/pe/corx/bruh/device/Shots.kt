// Where a picture made here goes: the gallery, or a copy that lives only while another app takes it.
package pe.corx.bruh.device

import android.content.ClipData
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.os.Environment
import android.provider.MediaStore
import androidx.core.content.FileProvider
import java.io.File
import java.io.IOException

object Shots {
    private fun file(name: String) = name.replace(Regex("[\\\\/:*?\"<>|\\p{Cntrl}]"), "-").trim('.', ' ').take(80).ifEmpty { "Bruh" } + ".png"

    /** From Android 10 an app adds its own pictures without asking for anything. */
    fun save(context: Context, picture: Bitmap, name: String) {
        val photos = context.contentResolver
        val about = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, file(name)); put(MediaStore.Images.Media.MIME_TYPE, "image/png")
            put(MediaStore.Images.Media.RELATIVE_PATH, Environment.DIRECTORY_PICTURES + "/Bruh"); put(MediaStore.Images.Media.IS_PENDING, 1)
        }
        val at = photos.insert(MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY), about) ?: throw IOException()
        try {
            photos.openOutputStream(at)?.use { if (!picture.compress(Bitmap.CompressFormat.PNG, 100, it)) throw IOException() } ?: throw IOException()
            photos.update(at, ContentValues().apply { put(MediaStore.Images.Media.IS_PENDING, 0) }, null, null)
        } catch (why: Exception) { photos.delete(at, null, null); throw why }
    }

    /** The system's own list of who can take it. Only that picture is lent, and the one before is no longer kept. */
    fun share(context: Context, picture: Bitmap, name: String): Intent {
        val folder = File(context.cacheDir, "shared").apply { deleteRecursively(); mkdirs() }
        val made = File(folder, file(name))
        made.outputStream().use { if (!picture.compress(Bitmap.CompressFormat.PNG, 100, it)) throw IOException() }
        val at = FileProvider.getUriForFile(context, "${context.packageName}.shared", made)
        val send = Intent(Intent.ACTION_SEND).setType("image/png").putExtra(Intent.EXTRA_STREAM, at).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        send.clipData = ClipData.newRawUri(null, at)
        return Intent.createChooser(send, null)
    }
}
