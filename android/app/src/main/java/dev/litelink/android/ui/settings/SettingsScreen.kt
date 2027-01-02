package dev.litelink.android.ui.settings

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.unit.dp
import dev.litelink.android.AndroidUpdateState
import dev.litelink.android.LiteLinkColors
import dev.litelink.android.MirroredNotifItem

enum class SettingsTab(val label: String) {
    Appearance("Appearance"),
    Device("Device"),
    Notifications("Notifications"),
    Sync("Sync"),
    Updates("Updates"),
    Changelog("Changelog")
}

@Composable
fun SettingsScreen(
    themeMode: String,
    batteryStyle: String,
    keepBg: Boolean,
    deviceName: String,
    hasCustomName: Boolean,
    notifGranted: Boolean,
    notifMediaControls: Boolean,
    batteryUnrestricted: Boolean,
    hasPairedPc: Boolean,
    pairedPcName: String? = null,
    runtimePermsGranted: Boolean = false,
    missingPermsSummary: String? = null,
    successColor: Color = Color.Unspecified,
    updateState: AndroidUpdateState,
    mirroredNotifs: List<MirroredNotifItem>,
    onSelectTheme: (String) -> Unit,
    onSelectBatteryStyle: (String) -> Unit,
    onToggleNotifMediaControls: (Boolean) -> Unit,
    onToggleKeepBg: (Boolean) -> Unit,
    onSaveDeviceName: (String) -> Unit,
    onResetDeviceName: () -> Unit,
    onSendTestNotif: () -> Unit,
    onOpenNotifSettings: () -> Unit,
    onOpenAppDetails: () -> Unit,
    onRequestBatteryOptimization: () -> Unit,
    onRequestPerms: () -> Unit,
    onCheckUpdate: () -> Unit,
    onOpenUrl: (String) -> Unit,
    onCopyText: (String, String) -> Unit,
    onUnpair: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    val resolvedSuccess = if (successColor != Color.Unspecified) {
        successColor
    } else if (cs.background.luminance() > 0.5f) {
        LiteLinkColors.SuccessLight
    } else {
        LiteLinkColors.SuccessDark
    }
    var activeTab by remember { mutableStateOf(SettingsTab.Appearance) }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        SettingsTab.entries.forEach { tab ->
            FilterChip(
                selected = activeTab == tab,
                onClick = { activeTab = tab },
                shape = RoundedCornerShape(99.dp),
                colors = FilterChipDefaults.filterChipColors(
                    selectedContainerColor = cs.primaryContainer,
                    selectedLabelColor = cs.onPrimaryContainer,
                    containerColor = cs.surfaceContainer,
                    labelColor = cs.onSurface
                ),
                border = FilterChipDefaults.filterChipBorder(
                    enabled = true,
                    selected = activeTab == tab,
                    borderColor = cs.outlineVariant,
                    selectedBorderColor = cs.primaryContainer
                ),
                label = { Text(tab.label) }
            )
        }
    }

    when (activeTab) {
        SettingsTab.Appearance -> AppearanceSection(
            themeMode = themeMode,
            batteryStyle = batteryStyle,
            successColor = resolvedSuccess,
            onSelectTheme = onSelectTheme,
            onSelectBatteryStyle = onSelectBatteryStyle
        )

        SettingsTab.Device -> DeviceSection(
            deviceName = deviceName,
            hasCustomName = hasCustomName,
            hasPairedPc = hasPairedPc,
            pairedPcName = pairedPcName,
            runtimePermsGranted = runtimePermsGranted,
            missingPermsSummary = missingPermsSummary,
            successColor = resolvedSuccess,
            onSaveDeviceName = onSaveDeviceName,
            onResetDeviceName = onResetDeviceName,
            onRequestPerms = onRequestPerms,
            onUnpair = onUnpair
        )

        SettingsTab.Notifications -> NotificationsSection(
            notifGranted = notifGranted,
            notifMediaControls = notifMediaControls,
            hasPairedPc = hasPairedPc,
            mirroredNotifs = mirroredNotifs,
            onToggleNotifMediaControls = onToggleNotifMediaControls,
            onOpenNotifSettings = onOpenNotifSettings,
            onOpenAppDetails = onOpenAppDetails,
            onSendTestNotif = onSendTestNotif
        )

        SettingsTab.Sync -> SyncSection(
            keepBg = keepBg,
            batteryUnrestricted = batteryUnrestricted,
            onToggleKeepBg = onToggleKeepBg,
            onRequestBatteryOptimization = onRequestBatteryOptimization,
            onCopyText = onCopyText
        )

        SettingsTab.Updates -> UpdatesSection(
            updateState = updateState,
            onCheckUpdate = onCheckUpdate,
            onOpenUrl = onOpenUrl
        )

        SettingsTab.Changelog -> ChangelogSection()
    }
}
