package app.ruxhop.android

import android.app.Application
import app.ruxhop.android.data.DeviceController

class RuxHopApplication : Application() {
    internal val devices by lazy { DeviceController(this) }
}
