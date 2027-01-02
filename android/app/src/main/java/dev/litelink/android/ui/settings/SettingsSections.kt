package dev.litelink.android.ui.settings

import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.LinkOff
import androidx.compose.material.icons.rounded.Restore
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.litelink.android.AndroidUpdateState
import dev.litelink.android.BuildConfig
import dev.litelink.android.GitHubUpdater
import dev.litelink.android.LITELINK_THEMES
import dev.litelink.android.LiteLinkColors
import dev.litelink.android.MirroredNotifItem
import dev.litelink.android.Prefs
import dev.litelink.android.core.BatteryStyle
import dev.litelink.android.core.ChangelogData
import dev.litelink.android.ui.common.AiryCard
import dev.litelink.android.ui.common.PcBatteryIndicator

@Composable
fun AppearanceSection(
    themeMode: String,
    batteryStyle: String,
    successColor: Color = Color.Unspecified,
    onSelectTheme: (String) -> Unit,
    onSelectBatteryStyle: (String) -> Unit
) {
    val cs = MaterialTheme.colorScheme
    val resolvedSuccess = if (successColor != Color.Unspecified) {
        successColor
    } else if (cs.background.luminance() > 0.5f) {
        LiteLinkColors.SuccessLight
    } else {
        LiteLinkColors.SuccessDark
    }
    AiryCard(cornerRadius = 18.dp) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("Theme Palette", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onSurface)
            Text("Tap any swatch to apply live across LiteLink.", fontSize = 12.sp, color = cs.onSurfaceVariant)
            LITELINK_THEMES.chunked(2).forEach { rowItems ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    rowItems.forEach { opt ->
                        val selected = themeMode == opt.id
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(14.dp))
                                .background(if (selected) cs.primaryContainer else cs.surfaceContainerHigh)
                                .border(
                                    width = if (selected) 2.dp else 1.dp,
                                    color = if (selected) cs.primary else cs.outlineVariant,
                                    shape = RoundedCornerShape(14.dp)
                                )
                                .clickable { onSelectTheme(opt.id) }
                                .padding(horizontal = 12.dp, vertical = 12.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(28.dp)
                                    .clip(CircleShape)
                                    .background(opt.swatchBg)
                                    .border(3.dp, opt.swatchAccent, CircleShape)
                                    .let {
                                        if (selected) it.border(1.5.dp, cs.onPrimaryContainer.copy(alpha = 0.85f), CircleShape)
                                        else it
                                    }
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    if (opt.id == "emerald") "Emerald" else opt.label.split(" ").first(),
                                    fontSize = 13.sp,
                                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                    color = if (selected) cs.onPrimaryContainer else cs.onSurface,
                                    maxLines = 1
                                )
                                Text(
                                    if (opt.isDark) "Dark" else "Light",
                                    fontSize = 11.sp,
                                    color = if (selected) cs.onPrimaryContainer.copy(alpha = 0.8f) else cs.onSurfaceVariant
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    AiryCard(cornerRadius = 18.dp) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("PC Battery Indicator", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onSurface)
            Text(
                "Choose how your PC's battery level appears on Home and in the Android notification shade.",
                fontSize = 12.sp,
                color = cs.onSurfaceVariant
            )
            BatteryStyle.entries.forEach { style ->
                val selected = batteryStyle == style.id
                Column(
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(14.dp))
                        .background(if (selected) cs.primaryContainer.copy(alpha = 0.28f) else cs.surfaceContainerHigh)
                        .border(
                            width = if (selected) 2.dp else 1.dp,
                            color = if (selected) cs.primary else cs.outlineVariant,
                            shape = RoundedCornerShape(14.dp)
                        )
                        .clickable { onSelectBatteryStyle(style.id) }
                        .padding(horizontal = 14.dp, vertical = 12.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                style.label,
                                fontSize = 13.5.sp,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.SemiBold,
                                color = cs.onSurface
                            )
                            Text(
                                style.subtitle,
                                fontSize = 11.5.sp,
                                color = cs.onSurfaceVariant
                            )
                        }
                        if (selected) {
                            Icon(
                                Icons.Rounded.CheckCircle,
                                contentDescription = "Selected",
                                tint = cs.primary,
                                modifier = Modifier.size(18.dp)
                            )
                        }
                    }
                    PcBatteryIndicator(
                        style = style,
                        percent = 60,
                        isCharging = false,
                        successColor = resolvedSuccess,
                        compact = true
                    )
                }
            }
        }
    }
}

@Composable
fun DeviceSection(
    deviceName: String,
    hasCustomName: Boolean,
    hasPairedPc: Boolean,
    pairedPcName: String? = null,
    runtimePermsGranted: Boolean = false,
    missingPermsSummary: String? = null,
    successColor: Color = Color.Unspecified,
    onSaveDeviceName: (String) -> Unit,
    onResetDeviceName: () -> Unit,
    onRequestPerms: () -> Unit,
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
    var showRenameDialog by remember { mutableStateOf(false) }
    var showUnpairDialog by remember { mutableStateOf(false) }
    var draftName by remember(deviceName) { mutableStateOf(deviceName) }
    var validationError by remember { mutableStateOf<String?>(null) }

    if (showUnpairDialog) {
        AlertDialog(
            onDismissRequest = { showUnpairDialog = false },
            title = { Text("Unpair PC?") },
            text = {
                Text(
                    "Disconnect from ${pairedPcName ?: "your paired PC"}? You will need to scan the QR code or enter a PIN again to reconnect."
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        showUnpairDialog = false
                        onUnpair()
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = cs.error,
                        contentColor = cs.onError
                    )
                ) {
                    Text("Unpair")
                }
            },
            dismissButton = {
                TextButton(onClick = { showUnpairDialog = false }) {
                    Text("Cancel")
                }
            }
        )
    }

    if (showRenameDialog) {
        AlertDialog(
            onDismissRequest = {
                showRenameDialog = false
                validationError = null
            },
            title = { Text("Rename This Phone") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "Updates immediately on your paired PC without re-pairing.",
                        fontSize = 12.5.sp,
                        color = cs.onSurfaceVariant
                    )
                    OutlinedTextField(
                        value = draftName,
                        onValueChange = {
                            draftName = it.take(Prefs.MAX_DEVICE_NAME_LEN)
                            validationError = null
                        },
                        singleLine = true,
                        isError = validationError != null,
                        placeholder = { Text(Build.MODEL) },
                        supportingText = {
                            Text(
                                validationError
                                    ?: "${draftName.trim().length}/${Prefs.MAX_DEVICE_NAME_LEN} chars • Model: ${Build.MODEL}"
                            )
                        },
                        modifier = Modifier.fillMaxWidth()
                    )
                    if (hasCustomName) {
                        TextButton(
                            onClick = {
                                showRenameDialog = false
                                validationError = null
                                onResetDeviceName()
                            },
                            contentPadding = PaddingValues(0.dp)
                        ) {
                            Icon(Icons.Rounded.Restore, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text("Reset to ${Build.MODEL}")
                        }
                    }
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        val cleaned = draftName.trim()
                        if (cleaned.isBlank()) {
                            validationError = "Device name cannot be blank"
                        } else {
                            showRenameDialog = false
                            validationError = null
                            onSaveDeviceName(cleaned)
                        }
                    }
                ) {
                    Text("Save & Sync")
                }
            },
            dismissButton = {
                TextButton(
                    onClick = {
                        showRenameDialog = false
                        validationError = null
                    }
                ) {
                    Text("Cancel")
                }
            }
        )
    }

    AiryCard(cornerRadius = 18.dp) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Device Name", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
                    Text(
                        if (hasCustomName) "$deviceName (default: ${Build.MODEL})" else "$deviceName (default model)",
                        fontSize = 12.sp,
                        color = cs.onSurfaceVariant
                    )
                }
                FilledTonalButton(
                    onClick = {
                        draftName = deviceName
                        validationError = null
                        showRenameDialog = true
                    },
                    shape = RoundedCornerShape(99.dp)
                ) {
                    Icon(Icons.Rounded.Edit, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("Rename")
                }
            }
            HorizontalDivider(color = cs.outlineVariant)
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Runtime Permissions", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
                    Text(
                        when {
                            runtimePermsGranted && Build.VERSION.SDK_INT <= Build.VERSION_CODES.P ->
                                "Notifications, Bluetooth, Camera & storage"
                            runtimePermsGranted ->
                                "Notifications, Bluetooth & Camera"
                            !missingPermsSummary.isNullOrBlank() ->
                                missingPermsSummary
                            else ->
                                "Notifications, Bluetooth & Camera"
                        },
                        fontSize = 12.sp,
                        color = cs.onSurfaceVariant
                    )
                }
                Spacer(Modifier.width(10.dp))
                if (runtimePermsGranted) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(
                            Icons.Rounded.CheckCircle,
                            contentDescription = "All runtime permissions granted",
                            tint = resolvedSuccess,
                            modifier = Modifier.size(18.dp)
                        )
                        Spacer(Modifier.width(5.dp))
                        Text(
                            "Granted",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = resolvedSuccess,
                            maxLines = 1,
                            softWrap = false
                        )
                    }
                } else {
                    TextButton(onClick = onRequestPerms) { Text("Grant") }
                }
            }
            if (hasPairedPc) {
                HorizontalDivider(color = cs.outlineVariant)
                TextButton(onClick = { showUnpairDialog = true }, modifier = Modifier.fillMaxWidth()) {
                    Icon(Icons.Rounded.LinkOff, contentDescription = null, tint = cs.error)
                    Spacer(Modifier.width(8.dp))
                    Text("Unpair PC", color = cs.error)
                }
            }
        }
    }
}

@Composable
fun NotificationsSection(
    notifGranted: Boolean,
    notifMediaControls: Boolean,
    hasPairedPc: Boolean,
    mirroredNotifs: List<MirroredNotifItem>,
    onToggleNotifMediaControls: (Boolean) -> Unit,
    onOpenNotifSettings: () -> Unit,
    onOpenAppDetails: () -> Unit,
    onSendTestNotif: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    AiryCard(cornerRadius = 18.dp) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("Notification Center Hub", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = cs.onSurface)
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Column(Modifier.weight(1f)) {
                    Text("PC Media Controls Card", fontWeight = FontWeight.Medium, color = cs.onSurface)
                    Text(
                        "Show Prev, Play/Pause & Next when your PC is playing media",
                        fontSize = 12.sp,
                        color = cs.onSurfaceVariant
                    )
                }
                Switch(checked = notifMediaControls, onCheckedChange = onToggleNotifMediaControls)
            }
        }
    }

    AiryCard(cornerRadius = 18.dp) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Column(Modifier.weight(1f)) {
                    Text("Notification Access", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
                    Text(
                        if (notifGranted) "Mirroring active" else "Required to mirror alerts to PC",
                        fontSize = 12.sp,
                        color = cs.onSurfaceVariant
                    )
                }
                FilledTonalButton(onClick = onOpenNotifSettings, shape = RoundedCornerShape(99.dp)) {
                    Text(if (notifGranted) "Manage" else "Enable")
                }
            }
            if (hasPairedPc) {
                OutlinedButton(onClick = onSendTestNotif, shape = RoundedCornerShape(99.dp)) {
                    Text("Send Test Notification to PC", fontSize = 12.sp)
                }
            }
            if (!notifGranted && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                Text(
                    "Android 13+ tip: if Notification Access is greyed out (Restricted setting), open App Info → ⋮ menu → Allow restricted settings.",
                    fontSize = 11.5.sp,
                    color = cs.onSurfaceVariant
                )
                TextButton(onClick = onOpenAppDetails, contentPadding = PaddingValues(0.dp)) {
                    Text("Open App Info", fontSize = 12.sp)
                }
            }
        }
    }

    if (mirroredNotifs.isNotEmpty()) {
        AiryCard(cornerRadius = 18.dp) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Recent Mirrored Alerts", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = cs.onSurface)
                mirroredNotifs.take(6).forEach { n ->
                    Column {
                        Text("${n.app} • ${n.title}", fontSize = 12.5.sp, fontWeight = FontWeight.Medium, color = cs.onSurface)
                        Text(n.body.take(120), fontSize = 11.5.sp, color = cs.onSurfaceVariant)
                    }
                }
            }
        }
    }
}

@Composable
fun SyncSection(
    keepBg: Boolean,
    batteryUnrestricted: Boolean,
    onToggleKeepBg: (Boolean) -> Unit,
    onRequestBatteryOptimization: () -> Unit,
    onCopyText: (String, String) -> Unit
) {
    val cs = MaterialTheme.colorScheme
    AiryCard(cornerRadius = 18.dp) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Column(Modifier.weight(1f)) {
                    Text("Keep Running in Background", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
                    Text(
                        if (keepBg) "Stays active after swiping app away" else "Stops service cleanly when app is closed",
                        fontSize = 12.sp,
                        color = cs.onSurfaceVariant
                    )
                }
                Switch(checked = keepBg, onCheckedChange = onToggleKeepBg)
            }
            HorizontalDivider(color = cs.outlineVariant)
            Row(
                Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("Background Sync Reliability", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
                    Text(
                        if (batteryUnrestricted) "Battery optimization disabled — stays connected screen-off."
                        else "Allow unrestricted battery usage so Android doesn't pause sync.",
                        fontSize = 12.sp,
                        color = cs.onSurfaceVariant
                    )
                }
                Spacer(Modifier.width(10.dp))
                if (batteryUnrestricted) {
                    Icon(Icons.Rounded.CheckCircle, contentDescription = "Unrestricted", tint = cs.primary)
                } else {
                    FilledTonalButton(onClick = onRequestBatteryOptimization, shape = RoundedCornerShape(99.dp)) {
                        Text("Allow")
                    }
                }
            }
        }
    }

    if (Build.VERSION.SDK_INT >= 35) {
        val pkg = BuildConfig.APPLICATION_ID
        val psCmd = "adb shell cmd appops set $pkg CONTROL_AUDIO allow; adb shell cmd appops set $pkg CONTROL_AUDIO_PARTIAL allow"
        val bashCmd = "adb shell cmd appops set $pkg CONTROL_AUDIO allow && adb shell cmd appops set $pkg CONTROL_AUDIO_PARTIAL allow"
        AiryCard(cornerRadius = 18.dp) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Background Volume Control (Android 16+)", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = cs.onSurface)
                Text(
                    "Android 16's Background Audio Hardening restricts volume changes from minimized apps (including Link to Windows). To let your PC change phone volume in the background, optionally grant Audio Control once via ADB:",
                    fontSize = 12.sp,
                    color = cs.onSurfaceVariant
                )
                Text("PowerShell 5.1+ / macOS / Linux", fontSize = 11.sp, fontWeight = FontWeight.SemiBold, color = cs.onSurfaceVariant)
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(cs.surfaceContainerLow)
                        .padding(horizontal = 12.dp, vertical = 8.dp)
                ) {
                    Text(psCmd, fontSize = 11.sp, color = cs.onSurface)
                }
                OutlinedButton(
                    onClick = { onCopyText(psCmd, "PowerShell ADB command") },
                    shape = RoundedCornerShape(99.dp)
                ) {
                    Text("Copy PowerShell Command", fontSize = 12.sp)
                }
                Text("Windows cmd / bash", fontSize = 11.sp, fontWeight = FontWeight.SemiBold, color = cs.onSurfaceVariant)
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(cs.surfaceContainerLow)
                        .padding(horizontal = 12.dp, vertical = 8.dp)
                ) {
                    Text(bashCmd, fontSize = 11.sp, color = cs.onSurface)
                }
                OutlinedButton(
                    onClick = { onCopyText(bashCmd, "cmd/bash ADB command") },
                    shape = RoundedCornerShape(99.dp)
                ) {
                    Text("Copy cmd/bash Command", fontSize = 12.sp)
                }
            }
        }
    }
}

@Composable
fun UpdatesSection(
    updateState: AndroidUpdateState,
    onCheckUpdate: () -> Unit,
    onOpenUrl: (String) -> Unit
) {
    val cs = MaterialTheme.colorScheme
    AiryCard(cornerRadius = 18.dp) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    "Software Updates",
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 15.sp,
                    color = cs.onSurface,
                    modifier = Modifier.weight(1f)
                )
                Spacer(Modifier.width(8.dp))
                Text(
                    "v${BuildConfig.VERSION_NAME}",
                    fontSize = 12.sp,
                    color = cs.primary,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    softWrap = false
                )
            }
            when (updateState) {
                AndroidUpdateState.Idle -> {
                    Text("Checks GitHub Releases for newer signed LiteLink APKs.", fontSize = 12.sp, color = cs.onSurfaceVariant)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(onClick = onCheckUpdate, shape = RoundedCornerShape(99.dp)) { Text("Check for Updates") }
                        OutlinedButton(onClick = { onOpenUrl(GitHubUpdater.RELEASES_URL) }, shape = RoundedCornerShape(99.dp)) { Text("Releases") }
                    }
                }
                AndroidUpdateState.Checking -> {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        CircularProgressIndicator(Modifier.size(16.dp), strokeWidth = 2.dp)
                        Text("Checking GitHub Releases…", fontSize = 12.5.sp, color = cs.primary)
                    }
                }
                is AndroidUpdateState.UpToDate -> {
                    Text("You're on the latest version (v${updateState.version}).", fontSize = 12.5.sp, color = cs.onSurfaceVariant)
                    OutlinedButton(onClick = onCheckUpdate, shape = RoundedCornerShape(99.dp)) { Text("Check Again") }
                }
                is AndroidUpdateState.Available -> {
                    Text("New version available: v${updateState.version}", fontWeight = FontWeight.SemiBold, color = cs.secondary)
                    if (updateState.notes.isNotBlank()) Text(updateState.notes, fontSize = 12.sp, color = cs.onSurfaceVariant)
                    Button(onClick = { onOpenUrl(updateState.pageUrl) }, shape = RoundedCornerShape(99.dp)) { Text("Download v${updateState.version}") }
                }
                is AndroidUpdateState.Error -> {
                    Text(updateState.message, fontSize = 12.sp, color = cs.error)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = onCheckUpdate, shape = RoundedCornerShape(99.dp)) { Text("Retry") }
                        Button(onClick = { onOpenUrl(GitHubUpdater.RELEASES_URL) }, shape = RoundedCornerShape(99.dp)) { Text("Releases") }
                    }
                }
            }
        }
    }
}

@Composable
fun ChangelogSection() {
    val cs = MaterialTheme.colorScheme
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        ChangelogData.entries.forEach { entry ->
            AiryCard(cornerRadius = 18.dp) {
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            entry.title,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 14.sp,
                            color = cs.onSurface,
                            modifier = Modifier.weight(1f)
                        )
                        Spacer(Modifier.width(12.dp))
                        Text(
                            "v${entry.version}",
                            fontSize = 12.sp,
                            fontWeight = FontWeight.Bold,
                            color = cs.primary,
                            maxLines = 1,
                            softWrap = false
                        )
                    }
                    entry.highlights.forEach { line ->
                        Text("• $line", fontSize = 12.5.sp, color = cs.onSurfaceVariant)
                    }
                }
            }
        }
    }
}
