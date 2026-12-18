package app.ruxhop.android.ui.screen

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.PhoneAndroid
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import app.ruxhop.android.R
import app.ruxhop.android.core.DeviceState
import app.ruxhop.android.ui.ActionRow
import app.ruxhop.android.ui.ConfirmDialog
import app.ruxhop.android.ui.Panel
import app.ruxhop.android.ui.SectionTitle
import app.ruxhop.android.ui.theme.Spacing

@Composable
internal fun SettingsScreen(
    state: DeviceState,
    deviceName: String,
    busy: Boolean,
    login: () -> Unit,
    rename: (String) -> Unit,
    internet: (Boolean) -> Unit,
    signOut: () -> Unit,
    leave: () -> Unit,
    auto: (Boolean) -> Unit,
) {
    val center = state.center
    var confirming by remember { mutableStateOf(false) }
    var label by remember(deviceName) { mutableStateOf(deviceName) }
    LazyColumn(
        modifier = Modifier.fillMaxSize().padding(horizontal = Spacing.content),
        verticalArrangement = Arrangement.spacedBy(Spacing.content),
    ) {
        item {
            Panel {
                SectionTitle(R.string.this_device)
                ActionRow(Icons.Outlined.PhoneAndroid, state.me ?: deviceName)
                if (state.me == null) {
                    OutlinedTextField(label, { label = it }, label = { Text(stringResource(R.string.device_name)) },
                        singleLine = true, modifier = Modifier.fillMaxWidth())
                    TextButton(onClick = { rename(label) }, enabled = label.isNotBlank()) {
                        Text(stringResource(R.string.save))
                    }
                }
            }
        }
        item {
            Panel {
                SectionTitle(R.string.center)
                if (center != null) {
                    ActionRow(Icons.Outlined.Language, center.account, center.url)
                    OutlinedButton(onClick = { confirming = true }, enabled = !busy) {
                        Text(stringResource(R.string.sign_out))
                    }
                } else {
                    OutlinedButton(onClick = login, enabled = !busy) { Text(stringResource(R.string.login_center)) }
                    if (state.owner != null) {
                        TextButton(onClick = { confirming = true }, enabled = !busy) {
                            Text(stringResource(R.string.leave_group))
                        }
                    }
                }
            }
        }
        item {
            Panel {
                SectionTitle(R.string.transfer_preferences)
                ActionRow(Icons.Outlined.Language, stringResource(R.string.internet)) {
                    Switch(checked = state.internet, onCheckedChange = internet, enabled = !busy)
                }
                ActionRow(Icons.Outlined.Shield, stringResource(R.string.auto_receive_all)) {
                    Switch(checked = state.autoAll, onCheckedChange = auto, enabled = !busy)
                }
            }
        }
    }
    if (confirming) {
        val title = if (center != null) R.string.sign_out else R.string.leave_group
        ConfirmDialog(title, stringResource(R.string.disconnect_body), title, { confirming = false }) {
            confirming = false
            if (center != null) signOut() else leave()
        }
    }
}
