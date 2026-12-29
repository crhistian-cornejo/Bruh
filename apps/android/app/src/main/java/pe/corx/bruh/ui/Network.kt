// The yes the phone asks for before it can reach the computer on the same network.
package pe.corx.bruh.ui

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.core.content.edit
import pe.corx.bruh.R
import pe.corx.bruh.Store
import pe.corx.bruh.device.Network

/** Returns how to ask; `done` hears the answer, also at once if it was already given. Refused for good, Android shows nothing
 *  more: with `settings` the app's page there opens, which is the only place left to say yes. */
@Composable fun rememberNetworkPermission(settings: Boolean = false, done: (Boolean) -> Unit): () -> Unit {
    val context = LocalContext.current
    val activity = LocalActivity.current
    val heard by rememberUpdatedState(done)
    val kept = remember { context.getSharedPreferences("bruh", Context.MODE_PRIVATE) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        // Only a real "no" is remembered: before the first one, Android also says there is nothing to explain.
        if (!ok && Network.permission?.let { activity?.shouldShowRequestPermissionRationale(it) } == true) kept.edit { putBoolean("network-refused", true) }
        heard(ok)
    }
    return {
        val permission = Network.permission
        if (permission == null || Network.allowed(context)) heard(true)
        else if (settings && kept.getBoolean("network-refused", false) && activity?.shouldShowRequestPermissionRationale(permission) == false)
            context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null)))
        else launcher.launch(permission)
    }
}

@Composable fun AllowNetwork(store: Store) {
    val ask = rememberNetworkPermission(settings = true) { if (it) store.unblocked() }
    Pill(stringResource(R.string.allow), ask)
}
