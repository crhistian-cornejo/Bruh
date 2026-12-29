// The pairing, sealed with a key that lives in the Android Keystore and never leaves it. It goes in no backup.
package pe.corx.bruh.link

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

class Vault(context: Context) {
    private val file = AtomicFile(File(context.noBackupFilesDir, "pairing"))
    private val alias = "bruh.pairing"

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(alias, null) as? SecretKey)?.let { return it }
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply { init(spec) }.generateKey()
    }

    fun read(): Pairing? = runCatching {
        val bytes = file.readFully()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, bytes, 0, 12)) }
        Words.decodeFromString(Pairing.serializer(), cipher.doFinal(bytes, 12, bytes.size - 12).decodeToString())
    }.getOrNull()

    /** False if it could not be kept. */
    fun write(pairing: Pairing?): Boolean = runCatching {
        if (pairing == null) { file.delete(); return true }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key()) }
        val sealed = cipher.iv + cipher.doFinal(Words.encodeToString(Pairing.serializer(), pairing).encodeToByteArray())
        val out = file.startWrite()
        try { out.write(sealed); file.finishWrite(out) } catch (why: Exception) { file.failWrite(out); throw why }
        true
    }.getOrDefault(false)
}
