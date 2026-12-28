package dev.litelink.android.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.BatteryChargingFull
import androidx.compose.material.icons.rounded.BatteryStd
import androidx.compose.material.icons.rounded.Bolt
import androidx.compose.material.icons.rounded.Computer
import androidx.compose.material.icons.rounded.ContentPasteGo
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.NotificationsActive
import androidx.compose.material.icons.rounded.PhonelinkSetup
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.RingVolume
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.UploadFile
import androidx.compose.material.icons.rounded.VolumeDown
import androidx.compose.material.icons.rounded.VolumeOff
import androidx.compose.material.icons.rounded.VolumeUp
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.litelink.android.LiteLinkColors
import dev.litelink.android.PairedPc
import dev.litelink.android.PcBatteryInfo
import dev.litelink.android.PhoneBatteryInfo
import dev.litelink.android.TransferProgress
import dev.litelink.android.ui.common.TransferProgressCard

@Composable
fun HomeScreen(
    paired: PairedPc?,
    connected: Boolean,
    lastError: String?,
    recentEvents: List<String>,
    activeTransfer: TransferProgress?,
    phoneBattery: PhoneBatteryInfo,
    pcBattery: PcBatteryInfo?,
    notifGranted: Boolean,
    successColor: Color,
    successBg: Color,
    onGoConnect: () -> Unit,
    onReconnect: () -> Unit,
    onRefreshStatus: () -> Unit,
    onRingPc: () -> Unit,
    onPcMedia: (String) -> Unit,
    onPushClipboard: () -> Unit,
    onSendFile: () -> Unit,
    onOpenNotifSettings: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    val haptics = LocalHapticFeedback.current

    if (paired == null) {
        Card(
            colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
            shape = RoundedCornerShape(22.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(Modifier.padding(22.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Icon(
                    Icons.Rounded.PhonelinkSetup,
                    contentDescription = null,
                    tint = cs.primary,
                    modifier = Modifier.size(38.dp)
                )
                Text("Pair your PC in seconds", fontSize = 21.sp, fontWeight = FontWeight.Bold, color = cs.onSurface)
                Text(
                    "Scan the QR code in LiteLink on your PC, paste a QR link, or discover your PC on Wi-Fi.",
                    fontSize = 13.5.sp,
                    color = cs.onSurfaceVariant
                )
                Button(
                    onClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onGoConnect()
                    },
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth().height(50.dp)
                ) {
                    Icon(Icons.Rounded.QrCodeScanner, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(8.dp))
                    Text("Connect to PC", fontWeight = FontWeight.SemiBold)
                }
            }
        }
        return
    }

    // Connected PC Hero Card
    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(24.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                    Box(
                        modifier = Modifier
                            .size(48.dp)
                            .clip(RoundedCornerShape(14.dp))
                            .background(cs.primaryContainer),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(Icons.Rounded.Computer, contentDescription = null, tint = cs.onPrimaryContainer)
                    }
                    Spacer(Modifier.width(12.dp))
                    Column {
                        Text(paired.name, fontSize = 19.sp, fontWeight = FontWeight.Bold, color = cs.onSurface)
                        Text(
                            "${paired.ip}:${paired.port}",
                            fontSize = 12.sp,
                            fontFamily = FontFamily.Monospace,
                            color = cs.onSurfaceVariant
                        )
                    }
                }
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(99.dp))
                        .background(if (connected) successBg else cs.surfaceContainerHigh)
                        .padding(horizontal = 10.dp, vertical = 5.dp)
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(
                            Modifier
                                .size(7.dp)
                                .clip(CircleShape)
                                .background(if (connected) successColor else LiteLinkColors.AccentAmber)
                        )
                        Spacer(Modifier.width(5.dp))
                        Text(
                            if (connected) "Online" else "Offline",
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = if (connected) successColor else cs.onSurfaceVariant
                        )
                    }
                }
            }

            pcBattery?.let { pc ->
                if (pc.percent != null) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Icon(
                            if (pc.isCharging) Icons.Rounded.BatteryChargingFull else Icons.Rounded.BatteryStd,
                            contentDescription = null,
                            tint = if (pc.isCharging) successColor else cs.onSurfaceVariant,
                            modifier = Modifier.size(18.dp)
                        )
                        LinearProgressIndicator(
                            progress = { (pc.percent / 100f).coerceIn(0f, 1f) },
                            modifier = Modifier.weight(1f).height(7.dp).clip(RoundedCornerShape(99.dp))
                        )
                        Text(
                            "${pc.percent}%${if (pc.isCharging) " • Charging" else if (pc.onAcPower) " • Plugged" else ""}",
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = cs.onSurface
                        )
                    }
                }
            }

            if (!connected && lastError != null) {
                Text(lastError, fontSize = 12.sp, color = cs.error)
            }

            if (!connected) {
                FilledTonalButton(
                    onClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onReconnect()
                    },
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("Reconnect Now")
                }
            }
        }
    }

    // 2x2 Quick Actions Grid (Send File, Push Clipboard, Ring PC, Refresh)
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            ActionTile(
                modifier = Modifier.weight(1f),
                icon = Icons.Rounded.UploadFile,
                title = "Send File",
                subtitle = "Stream to PC",
                onClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onSendFile()
                }
            )
            ActionTile(
                modifier = Modifier.weight(1f),
                icon = Icons.Rounded.ContentPasteGo,
                title = "Push Clipboard",
                subtitle = "Send copied text",
                onClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onPushClipboard()
                }
            )
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            ActionTile(
                modifier = Modifier.weight(1f),
                icon = Icons.Rounded.RingVolume,
                title = "Ring PC",
                subtitle = "Find your laptop",
                onClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onRingPc()
                }
            )
            ActionTile(
                modifier = Modifier.weight(1f),
                icon = Icons.Rounded.Refresh,
                title = "Refresh",
                subtitle = if (connected) "Verify live sync" else "Check status",
                onClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onRefreshStatus()
                }
            )
        }
    }

    activeTransfer?.let { TransferProgressCard(it) }

    // Phone Battery Telemetry Card
    if (phoneBattery.percent >= 0) {
        val isFast = phoneBattery.isCharging && phoneBattery.chargingSpeed == "fast"
        val badgeText = when {
            isFast -> "Fast${phoneBattery.watts?.let { " • %.1fW".format(it) } ?: ""}"
            phoneBattery.isCharging -> "Charging${phoneBattery.watts?.let { " • %.1fW".format(it) } ?: ""}"
            else -> "On Battery"
        }
        val badgeBg = when {
            isFast -> cs.secondaryContainer
            phoneBattery.isCharging -> successBg
            else -> cs.surfaceContainerHigh
        }
        val badgeFg = when {
            isFast -> LiteLinkColors.AccentAmber
            phoneBattery.isCharging -> successColor
            else -> cs.onSurfaceVariant
        }
        Card(
            colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(
                            if (isFast) Icons.Rounded.Bolt else if (phoneBattery.isCharging) Icons.Rounded.BatteryChargingFull else Icons.Rounded.BatteryStd,
                            contentDescription = null,
                            tint = badgeFg,
                            modifier = Modifier.size(18.dp)
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(
                            "Phone Battery • ${phoneBattery.percent}%",
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 14.sp,
                            color = cs.onSurface
                        )
                    }
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(badgeBg)
                            .padding(horizontal = 10.dp, vertical = 4.dp)
                    ) {
                        Text(badgeText, color = badgeFg, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                    }
                }
                LinearProgressIndicator(
                    progress = { (phoneBattery.percent / 100f).coerceIn(0f, 1f) },
                    color = if (isFast) LiteLinkColors.AccentAmber else if (phoneBattery.isCharging) successColor else cs.primary,
                    modifier = Modifier.fillMaxWidth().height(7.dp).clip(RoundedCornerShape(99.dp))
                )
                val metaParts = buildList {
                    if (phoneBattery.pluggedType.isNotEmpty()) add(phoneBattery.pluggedType.uppercase())
                    phoneBattery.tempC?.let { add("%.0f°C".format(it)) }
                }
                if (metaParts.isNotEmpty()) {
                    Text(metaParts.joinToString(" • "), fontSize = 11.5.sp, color = cs.onSurfaceVariant)
                }
            }
        }
    }

    // Compact PC Media Remote
    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(20.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Rounded.MusicNote, contentDescription = null, tint = cs.primary, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(8.dp))
                Text("PC Media Remote", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = cs.onSurface)
            }
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically
            ) {
                FilledTonalIconButton(onClick = { onPcMedia("prev") }) {
                    Icon(Icons.Rounded.SkipPrevious, contentDescription = "Previous")
                }
                FilledIconButton(
                    onClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onPcMedia("play_pause")
                    },
                    modifier = Modifier.size(48.dp)
                ) {
                    Icon(Icons.Rounded.PlayArrow, contentDescription = "Play / Pause", modifier = Modifier.size(26.dp))
                }
                FilledTonalIconButton(onClick = { onPcMedia("next") }) {
                    Icon(Icons.Rounded.SkipNext, contentDescription = "Next")
                }
                OutlinedButton(onClick = { onPcMedia("vol_down") }, shape = RoundedCornerShape(10.dp)) {
                    Icon(Icons.Rounded.VolumeDown, contentDescription = "Volume Down", modifier = Modifier.size(18.dp))
                }
                OutlinedButton(onClick = { onPcMedia("mute") }, shape = RoundedCornerShape(10.dp)) {
                    Icon(Icons.Rounded.VolumeOff, contentDescription = "Mute", modifier = Modifier.size(18.dp))
                }
                OutlinedButton(onClick = { onPcMedia("vol_up") }, shape = RoundedCornerShape(10.dp)) {
                    Icon(Icons.Rounded.VolumeUp, contentDescription = "Volume Up", modifier = Modifier.size(18.dp))
                }
            }
        }
    }

    if (!notifGranted) {
        Card(
            onClick = onOpenNotifSettings,
            colors = CardDefaults.cardColors(containerColor = cs.secondaryContainer),
            shape = RoundedCornerShape(16.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Row(
                Modifier.padding(14.dp).fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Icon(Icons.Rounded.NotificationsActive, contentDescription = null, tint = cs.onSecondaryContainer)
                Column(modifier = Modifier.weight(1f)) {
                    Text("Notification mirroring is off", fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp, color = cs.onSecondaryContainer)
                    Text("Tap to allow Notification Access", fontSize = 12.sp, color = cs.onSecondaryContainer.copy(alpha = 0.85f))
                }
            }
        }
    }

    if (recentEvents.isNotEmpty()) {
        Card(
            colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("Recent Activity", fontWeight = FontWeight.SemiBold, fontSize = 14.sp, color = cs.onSurface)
                recentEvents.take(5).forEach { ev ->
                    Text("• $ev", fontSize = 12.5.sp, color = cs.onSurfaceVariant)
                }
            }
        }
    }
}

@Composable
private fun ActionTile(
    modifier: Modifier,
    icon: ImageVector,
    title: String,
    subtitle: String,
    onClick: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    Card(
        onClick = onClick,
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(18.dp),
        modifier = modifier
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Icon(icon, contentDescription = null, tint = cs.primary, modifier = Modifier.size(22.dp))
            Text(title, fontWeight = FontWeight.SemiBold, fontSize = 14.sp, color = cs.onSurface)
            Text(subtitle, fontSize = 11.5.sp, color = cs.onSurfaceVariant)
        }
    }
}
