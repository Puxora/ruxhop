package app.ruxhop.android

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import app.ruxhop.android.platform.sharedFiles
import app.ruxhop.android.ui.RuxHopApp
import app.ruxhop.android.ui.theme.RuxHopTheme

class MainActivity : ComponentActivity() {
    private val devices get() = (application as RuxHopApplication).devices

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) devices.enqueueShare(sharedFiles(intent))
        setContent { RuxHopTheme { RuxHopApp(devices) } }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        devices.enqueueShare(sharedFiles(intent))
    }

    override fun onStart() {
        super.onStart()
        devices.setForeground(true)
    }

    override fun onStop() {
        devices.setForeground(false)
        super.onStop()
    }
}
