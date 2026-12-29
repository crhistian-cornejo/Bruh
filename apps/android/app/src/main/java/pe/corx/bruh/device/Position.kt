// Where this phone is, once and with no Google services. What it finds is returned and nothing more: it is not kept or logged.
package pe.corx.bruh.device

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationManager
import android.os.Build
import android.os.CancellationSignal
import android.os.SystemClock
import androidx.core.content.ContextCompat
import androidx.core.location.LocationManagerCompat
import kotlin.coroutines.resume
import kotlinx.coroutines.*
import kotlinx.coroutines.channels.Channel

object Position {
    val permissions = arrayOf(Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION)
    private fun has(context: Context, permission: String) = ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED
    /** An approximate place is a yes too. */
    fun allowed(context: Context) = permissions.any { has(context, it) }

    /** The computer waits 40 seconds, and the user has spent some answering the system. */
    private const val PATIENCE = 20_000L
    /** One found a moment ago still says where one is. */
    private const val FRESH = 60_000L

    @SuppressLint("MissingPermission")
    suspend fun find(context: Context): Location? {
        val manager = context.getSystemService(LocationManager::class.java) ?: return null
        if (!allowed(context) || !LocationManagerCompat.isLocationEnabled(manager)) return null
        val known = manager.allProviders
        val fine = has(context, Manifest.permission.ACCESS_FINE_LOCATION)
        val ways = buildList {
            if (Build.VERSION.SDK_INT >= 31 && LocationManager.FUSED_PROVIDER in known) add(LocationManager.FUSED_PROVIDER)
            if (LocationManager.NETWORK_PROVIDER in known) add(LocationManager.NETWORK_PROVIDER)
            // Before Android 12 the satellites only answer who has the exact permission.
            if (LocationManager.GPS_PROVIDER in known && (fine || Build.VERSION.SDK_INT >= 31)) add(LocationManager.GPS_PROVIDER)
        }.filter { runCatching { manager.isProviderEnabled(it) }.getOrDefault(false) }
        if (ways.isEmpty()) return null
        ways.mapNotNull { runCatching { manager.getLastKnownLocation(it) }.getOrNull() }
            .filter { SystemClock.elapsedRealtimeNanos() - it.elapsedRealtimeNanos < FRESH * 1_000_000 }.minByOrNull { it.accuracy }?.let { return it }
        // All at once, and the first that knows.
        return withTimeoutOrNull(PATIENCE) {
            coroutineScope {
                val found = Channel<Location?>(ways.size)
                val asked = ways.map { way -> launch { found.send(runCatching { one(context, manager, way) }.getOrElse { if (it is CancellationException) throw it; null }) } }
                var answer: Location? = null
                for (i in ways.indices) { answer = found.receive(); if (answer != null) break }
                asked.forEach { it.cancel() }
                answer
            }
        }
    }

    @SuppressLint("MissingPermission")
    private suspend fun one(context: Context, manager: LocationManager, way: String): Location? = suspendCancellableCoroutine { wait ->
        val stop = CancellationSignal()
        wait.invokeOnCancellation { stop.cancel() }
        LocationManagerCompat.getCurrentLocation(manager, way, stop, ContextCompat.getMainExecutor(context)) { if (wait.isActive) wait.resume(it) }
    }
}
