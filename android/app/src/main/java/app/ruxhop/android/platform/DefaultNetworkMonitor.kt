package app.ruxhop.android.platform

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Handler
import android.os.Looper

internal class DefaultNetworkMonitor(context: Context, private val onChanged: () -> Unit) {
    private val connectivity = context.getSystemService(ConnectivityManager::class.java)
    private val main = Handler(Looper.getMainLooper())
    private var started = false
    private var current: Network? = null
    private var validated: Boolean? = null

    private val callback = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            if (!started || network == current) return
            current = network
            validated = null
            onChanged()
        }

        override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) {
            if (!started || network != current) return
            val available = capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
            val recovered = validated == false && available
            validated = available
            if (recovered) onChanged()
        }

        override fun onLost(network: Network) {
            if (network == current) current = null
        }
    }

    fun start() {
        if (started || connectivity == null) return
        current = connectivity.activeNetwork
        validated = current?.let { connectivity.getNetworkCapabilities(it) }
            ?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
        connectivity.registerDefaultNetworkCallback(callback, main)
        started = true
    }

    fun stop() {
        if (!started) return
        started = false
        current = null
        connectivity?.unregisterNetworkCallback(callback)
    }
}
