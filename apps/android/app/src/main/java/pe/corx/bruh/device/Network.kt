package pe.corx.bruh.device

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build

/** From Android 17 nothing on the network answers an app without the user's yes, and the computer is there. Over a VPN such as
 *  Tailscale it may answer all the same, so the link is always tried. */
object Network {
    val permission: String? = if (Build.VERSION.SDK_INT >= 37) Manifest.permission.ACCESS_LOCAL_NETWORK else null
    fun allowed(context: Context) = permission == null || context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED
}
