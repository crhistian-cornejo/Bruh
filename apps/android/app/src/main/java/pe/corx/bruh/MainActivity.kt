package pe.corx.bruh

import android.content.Intent
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.LaunchedEffect
import pe.corx.bruh.ui.Root
import pe.corx.bruh.ui.Splash
import pe.corx.bruh.ui.Theme
import pe.corx.bruh.ui.ThemeMode

class MainActivity : ComponentActivity() {
    private val store get() = (application as App).store

    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        enableEdgeToEdge()
        // The first frame of the app has the same face in the same place: nothing has to fade between them.
        if (Build.VERSION.SDK_INT >= 31) splashScreen.setOnExitAnimationListener { it.remove() }
        if (saved == null) take(intent)
        setContent {
            val mode = store.themeMode
            val systemDark = isSystemInDarkTheme()
            val night = when (mode) {
                ThemeMode.SYSTEM -> systemDark
                ThemeMode.LIGHT -> false
                ThemeMode.DARK -> true
            }
            LaunchedEffect(night) {
                val bar = if (night) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                enableEdgeToEdge(statusBarStyle = bar, navigationBarStyle = bar)
            }
            Theme(mode = mode, computerTheme = store.computerTheme) { Splash(store, starting = saved == null) { Root(store) } }
        }
    }

    override fun onNewIntent(intent: Intent) { super.onNewIntent(intent); take(intent) }

    /** The code read with another camera only fills the field. */
    private fun take(intent: Intent) { intent.data?.takeIf { it.scheme == "bruh" }?.let { store.offered = it.toString() } }

    override fun onStart() { super.onStart(); store.enter() }
    override fun onStop() { super.onStop(); if (!isChangingConfigurations) store.leave() }
}
