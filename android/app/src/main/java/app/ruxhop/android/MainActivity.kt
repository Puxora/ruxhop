package app.ruxhop.android

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import app.ruxhop.android.platform.DefaultNetworkMonitor
import app.ruxhop.android.platform.OPEN_TRANSFERS
import app.ruxhop.android.platform.sharedFiles
import app.ruxhop.android.ui.RuxHopApp
import app.ruxhop.android.ui.theme.RuxHopTheme

class MainActivity : ComponentActivity() {
    private val devices get() = (application as RuxHopApplication).devices
    private val networkMonitor by lazy { DefaultNetworkMonitor(this) { devices.onNetworkChanged() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) handleIntent(intent)
        setContent { RuxHopTheme { RuxHopApp(devices) } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntent(intent)
    }

    private fun handleIntent(intent: Intent) {
        if (intent.action == OPEN_TRANSFERS) devices.openTransfersFromNotification()
        else devices.enqueueShare(sharedFiles(intent))
    }

    override fun onStart() {
        super.onStart()
        devices.setForeground(true)
        networkMonitor.start()
    }

    override fun onStop() {
        networkMonitor.stop()
        devices.setForeground(false)
        super.onStop()
    }
}
