package dev.litelink.android.ui.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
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
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.NotificationsActive
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PhonelinkSetup
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.VolumeDown
import androidx.compose.material.icons.rounded.VolumeOff
import androidx.compose.material.icons.rounded.VolumeUp
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.litelink.android.ClipboardItem
import dev.litelink.android.MirroredNotifItem
import dev.litelink.android.PairedPc
import dev.litelink.android.PcBatteryInfo
import dev.litelink.android.PcMediaInfo
import dev.litelink.android.PhoneBatteryInfo
import dev.litelink.android.TransferProgress
import dev.litelink.android.ui.common.AiryCard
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
    pcMedia: PcMediaInfo,
    latestClipboard: ClipboardItem?,
    mirroredNotifs: List<MirroredNotifItem>,
    notifGranted: Boolean,
    successColor: Color,
    successBg: Color,
    successOnBg: Color,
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
        AiryCard(cornerRadius = 22.dp) {
            Column(Modifier.padding(22.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .background(cs.primaryContainer),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        Icons.Rounded.PhonelinkSetup,
                        contentDescription = null,
                        tint = cs.onPrimaryContainer,
                        modifier = Modifier.size(26.dp)
                    )
                }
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
                    shape = RoundedCornerShape(99.dp),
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

    // 1. Calm Hero Card (matches Bento Variant 1 — Soft-Depth / Airy Android)
    AiryCard(cornerRadius = 20.dp) {
        Column(Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(
                verticalAlignment = Alignment.Top,
                horizontalArrangement = Arrangement.SpaceBetween,
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Text(
                            paired.name,
                            fontSize = 19.sp,
                            fontWeight = FontWeight.Bold,
                            color = cs.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(99.dp))
                                .background(if (connected) successBg else cs.surfaceContainerHigh)
                                .padding(horizontal = 9.dp, vertical = 3.dp)
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Box(
                                    Modifier
                                        .size(6.dp)
                                        .clip(CircleShape)
                                        .background(if (connected) successColor else cs.secondary)
                                )
                                Spacer(Modifier.width(4.dp))
                                Text(
                                    if (connected) "Online" else "Offline",
                                    fontSize = 11.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    color = if (connected) successOnBg else cs.onSurfaceVariant
                                )
                            }
                        }
                    }

                    val phoneTelemetryLine = if (phoneBattery.percent >= 0) {
                        buildList {
                            add("${phoneBattery.percent}%")
                            if (phoneBattery.isCharging) {
                                add(if (phoneBattery.chargingSpeed == "fast") "Fast Charging" else "Charging")
                                phoneBattery.watts?.takeIf { it >= 1f }?.let { add("%.0fW".format(it)) }
                            } else {
                                add("On Battery")
                            }
                            phoneBattery.tempC?.takeIf { it > 0f }?.let { add("%.0f°C".format(it)) }
                        }.joinToString(" • ")
                    } else {
                        "Local Wi-Fi companion"
                    }
                    Text(
                        phoneTelemetryLine,
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.Medium,
                        color = if (phoneBattery.isCharging) cs.secondary else cs.onSurfaceVariant
                    )
                }

                Spacer(Modifier.width(8.dp))
                FilledTonalButton(
                    onClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        if (connected) onRefreshStatus() else onReconnect()
                    },
                    shape = RoundedCornerShape(99.dp),
                    colors = ButtonDefaults.filledTonalButtonColors(
                        containerColor = cs.surfaceContainerHigh,
                        contentColor = cs.onSurface
                    ),
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
                    modifier = Modifier.height(34.dp)
                ) {
                    Text(if (connected) "Refresh" else "Retry", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                }
            }

            pcBattery?.percent?.let { pct ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Icon(
                        if (pcBattery.isCharging) Icons.Rounded.BatteryChargingFull else Icons.Rounded.BatteryStd,
                        contentDescription = null,
                        tint = if (pcBattery.isCharging) successColor else cs.onSurfaceVariant,
                        modifier = Modifier.size(16.dp)
                    )
                    LinearProgressIndicator(
                        progress = { (pct / 100f).coerceIn(0f, 1f) },
                        color = if (pcBattery.isCharging) successColor else cs.primary,
                        trackColor = cs.surfaceContainerHighest,
                        modifier = Modifier.weight(1f).height(7.dp).clip(RoundedCornerShape(99.dp))
                    )
                    Text(
                        "PC $pct%${if (pcBattery.isCharging) " • Charging" else ""}",
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.Medium,
                        color = cs.onSurfaceVariant
                    )
                }
            }

            Text(
                "${paired.ip}:${paired.port}",
                fontSize = 12.sp,
                fontFamily = FontFamily.Monospace,
                color = cs.onSurfaceVariant
            )

            if (!connected && lastError != null) {
                Text(lastError, fontSize = 12.sp, color = cs.error)
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Button(
                    onClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onSendFile()
                    },
                    shape = RoundedCornerShape(99.dp),
                    modifier = Modifier.weight(1f).height(44.dp)
                ) {
                    Text("Send File", fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold)
                }
                FilledTonalButton(
                    onClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onRingPc()
                    },
                    shape = RoundedCornerShape(99.dp),
                    colors = ButtonDefaults.filledTonalButtonColors(
                        containerColor = cs.surfaceContainerHigh,
                        contentColor = cs.onSurface
                    ),
                    modifier = Modifier.weight(1f).height(44.dp)
                ) {
                    Text("Ring PC", fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }

    // 2. Soft PC Media Player Card (shows live track title, artist, source app & play/pause state)
    AiryCard(cornerRadius = 18.dp) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            val hasTrack = pcMedia.title.isNotBlank() || pcMedia.artist.isNotBlank()
            val displayTitle = if (pcMedia.title.isNotBlank()) pcMedia.title else if (hasTrack) "Playing Media" else "PC Media Ready"
            val subtitleParts = buildList {
                if (pcMedia.artist.isNotBlank()) add(pcMedia.artist)
                if (pcMedia.app.isNotBlank()) add(pcMedia.app)
                else add(paired.name)
            }
            val displaySubtitle = if (hasTrack) subtitleParts.joinToString(" • ") else "Spotify, YouTube, VLC & browsers"

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(cs.secondaryContainer),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        Icons.Rounded.MusicNote,
                        contentDescription = null,
                        tint = cs.onSecondaryContainer,
                        modifier = Modifier.size(22.dp)
                    )
                }
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                    Text(
                        displayTitle,
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 14.5.sp,
                        color = cs.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        displaySubtitle,
                        fontSize = 12.sp,
                        color = cs.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                if (pcMedia.app.isNotBlank()) {
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(cs.surfaceContainerHigh)
                            .border(BorderStroke(1.dp, cs.outlineVariant), RoundedCornerShape(99.dp))
                            .padding(horizontal = 9.dp, vertical = 3.dp)
                    ) {
                        Text(
                            pcMedia.app,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = cs.onSurfaceVariant,
                            maxLines = 1
                        )
                    }
                }
            }

            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                FilledTonalIconButton(
                    onClick = { onPcMedia("prev") },
                    colors = IconButtonDefaults.filledTonalIconButtonColors(
                        containerColor = cs.surfaceContainerHigh,
                        contentColor = cs.onSurface
                    ),
                    modifier = Modifier.size(42.dp)
                ) {
                    Icon(Icons.Rounded.SkipPrevious, contentDescription = "Previous", modifier = Modifier.size(20.dp))
                }
                FilledIconButton(
                    onClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        onPcMedia("play_pause")
                    },
                    colors = IconButtonDefaults.filledIconButtonColors(
                        containerColor = cs.primary,
                        contentColor = cs.onPrimary
                    ),
                    modifier = Modifier.size(46.dp)
                ) {
                    Icon(
                        if (pcMedia.playing) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                        contentDescription = if (pcMedia.playing) "Pause" else "Play",
                        modifier = Modifier.size(24.dp)
                    )
                }
                FilledTonalIconButton(
                    onClick = { onPcMedia("next") },
                    colors = IconButtonDefaults.filledTonalIconButtonColors(
                        containerColor = cs.surfaceContainerHigh,
                        contentColor = cs.onSurface
                    ),
                    modifier = Modifier.size(42.dp)
                ) {
                    Icon(Icons.Rounded.SkipNext, contentDescription = "Next", modifier = Modifier.size(20.dp))
                }
                FilledTonalIconButton(
                    onClick = { onPcMedia("vol_down") },
                    colors = IconButtonDefaults.filledTonalIconButtonColors(
                        containerColor = cs.surfaceContainerHigh,
                        contentColor = cs.onSurface
                    ),
                    modifier = Modifier.size(42.dp)
                ) {
                    Icon(Icons.Rounded.VolumeDown, contentDescription = "Volume Down", modifier = Modifier.size(20.dp))
                }
                FilledTonalIconButton(
                    onClick = { onPcMedia("mute") },
                    colors = IconButtonDefaults.filledTonalIconButtonColors(
                        containerColor = cs.surfaceContainerHigh,
                        contentColor = cs.onSurface
                    ),
                    modifier = Modifier.size(42.dp)
                ) {
                    Icon(Icons.Rounded.VolumeOff, contentDescription = "Mute", modifier = Modifier.size(19.dp))
                }
                FilledTonalIconButton(
                    onClick = { onPcMedia("vol_up") },
                    colors = IconButtonDefaults.filledTonalIconButtonColors(
                        containerColor = cs.surfaceContainerHigh,
                        contentColor = cs.onSurface
                    ),
                    modifier = Modifier.size(42.dp)
                ) {
                    Icon(Icons.Rounded.VolumeUp, contentDescription = "Volume Up", modifier = Modifier.size(20.dp))
                }
            }
        }
    }

    // 3. Active Transfer + Synced Clipboard Card (matches Bento Variant 1 Android)
    activeTransfer?.let { TransferProgressCard(it) }

    AiryCard(cornerRadius = 18.dp) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Synced Clipboard", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = cs.onSurface)
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(99.dp))
                        .background(successBg)
                        .padding(horizontal = 9.dp, vertical = 3.dp)
                ) {
                    Text("Ready", fontSize = 11.sp, fontWeight = FontWeight.SemiBold, color = successOnBg)
                }
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(cs.surfaceContainerLow)
                    .padding(horizontal = 12.dp, vertical = 10.dp)
            ) {
                Text(
                    latestClipboard?.text?.replace('\n', ' ') ?: "Clipboard ready — tap Push Clipboard to send",
                    fontSize = 12.sp,
                    fontFamily = if (latestClipboard != null) FontFamily.Monospace else FontFamily.Default,
                    color = if (latestClipboard != null) cs.onSurface else cs.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            FilledTonalButton(
                onClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    onPushClipboard()
                },
                shape = RoundedCornerShape(99.dp),
                colors = ButtonDefaults.filledTonalButtonColors(
                    containerColor = cs.surfaceContainerHigh,
                    contentColor = cs.onSurface
                ),
                modifier = Modifier.fillMaxWidth().height(40.dp)
            ) {
                Text("Push Clipboard", fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            }
        }
    }

    // 4. Phone Battery Telemetry Card (subtle fast-charging indicator)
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
            isFast -> cs.onSecondaryContainer
            phoneBattery.isCharging -> successOnBg
            else -> cs.onSurfaceVariant
        }
        AiryCard(cornerRadius = 18.dp) {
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
                            tint = if (isFast) cs.secondary else if (phoneBattery.isCharging) successColor else cs.onSurfaceVariant,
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
                    color = if (isFast) cs.secondary else if (phoneBattery.isCharging) successColor else cs.primary,
                    trackColor = cs.surfaceContainerHighest,
                    modifier = Modifier.fillMaxWidth().height(7.dp).clip(RoundedCornerShape(99.dp))
                )
            }
        }
    }

    // 5. Mirrored Notifications Card (or Notification Access prompt)
    if (!notifGranted) {
        AiryCard(cornerRadius = 18.dp) {
            Row(
                Modifier.padding(16.dp).fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(cs.secondaryContainer),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(Icons.Rounded.NotificationsActive, contentDescription = null, tint = cs.onSecondaryContainer)
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text("Notification mirroring is off", fontWeight = FontWeight.SemiBold, fontSize = 13.5.sp, color = cs.onSurface)
                    Text("Allow Notification Access to mirror alerts & media", fontSize = 12.sp, color = cs.onSurfaceVariant)
                }
                FilledTonalButton(
                    onClick = onOpenNotifSettings,
                    shape = RoundedCornerShape(99.dp),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                ) {
                    Text("Allow", fontSize = 12.sp)
                }
            }
        }
    } else if (mirroredNotifs.isNotEmpty()) {
        AiryCard(cornerRadius = 18.dp) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("Notifications", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = cs.onSurface)
                    Text("Mirrored", fontSize = 11.5.sp, color = cs.onSurfaceVariant)
                }
                mirroredNotifs.take(3).forEachIndexed { idx, n ->
                    if (idx > 0) HorizontalDivider(color = cs.outlineVariant.copy(alpha = 0.6f))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                "${n.app} • ${n.title}",
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium,
                                color = cs.onSurface,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            if (n.body.isNotBlank()) {
                                Text(
                                    n.body,
                                    fontSize = 12.sp,
                                    color = cs.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    // 6. Recent Activity (shows live volume / transfer / sync logs)
    if (recentEvents.isNotEmpty()) {
        AiryCard(cornerRadius = 18.dp) {
            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("Recent Activity", fontWeight = FontWeight.SemiBold, fontSize = 14.sp, color = cs.onSurface)
                recentEvents.take(5).forEach { ev ->
                    Text("• $ev", fontSize = 12.sp, color = cs.onSurfaceVariant)
                }
            }
        }
    }
}
