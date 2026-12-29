// The computer asks where the user is: the permission of the phone, only now and only here, and the answer.
package pe.corx.bruh.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import pe.corx.bruh.R
import pe.corx.bruh.Store
import pe.corx.bruh.device.Position
import pe.corx.bruh.link.Locate

@Composable fun Locating(store: Store) {
    val context = LocalContext.current
    val lost = stringResource(R.string.not_located)
    /** The question whose permission is in front of the user. */
    var asking by remember { mutableStateOf<Locate?>(null) }
    val find = { asked: Locate ->
        store.later {
            val at = Position.find(context)
            // Not knowing is not a no: nothing false is said, and the computer goes on by itself in a moment.
            if (at == null) store.notice = lost else store.tell(asked, at.latitude, at.longitude, if (at.hasAccuracy()) at.accuracy.toDouble() else 0.0)
        }
    }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { given ->
        val asked = asking ?: return@rememberLauncherForActivityResult
        asking = null
        if (given.values.any { it }) find(asked) else store.tell(asked)
    }
    // Only with the app in front: from behind, Android would not let it and the user would not know why.
    val here = LocalLifecycleOwner.current.lifecycle.currentStateAsState().value.isAtLeast(Lifecycle.State.RESUMED)
    val asked = store.locating
    LaunchedEffect(asked?.id, here) {
        if (asked == null || !here || asking != null) return@LaunchedEffect
        if (!store.located(asked)) return@LaunchedEffect
        if (Position.allowed(context)) find(asked) else { asking = asked; launcher.launch(Position.permissions) }
    }
}
