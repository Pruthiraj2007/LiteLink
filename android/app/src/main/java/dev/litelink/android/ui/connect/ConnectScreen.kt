package dev.litelink.android.ui.connect

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Bluetooth
import androidx.compose.material.icons.rounded.Computer
import androidx.compose.material.icons.rounded.ContentPaste
import androidx.compose.material.icons.rounded.DesktopWindows
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Laptop
import androidx.compose.material.icons.rounded.LaptopMac
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Restore
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Terminal
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.litelink.android.DiscoveredPc
import dev.litelink.android.PairedBluetoothItem
import dev.litelink.android.PairedPc
import dev.litelink.android.ui.common.AiryCard

private fun osIconForPc(name: String): ImageVector {
    val lower = name.lowercase()
    return when {
        "mac" in lower || "darwin" in lower || "imac" in lower -> Icons.Rounded.LaptopMac
        "linux" in lower || "ubuntu" in lower || "arch" in lower ||
            "fedora" in lower || "debian" in lower || "omarchy" in lower -> Icons.Rounded.Terminal
        "win" in lower || "desktop-" in lower -> Icons.Rounded.DesktopWindows
        else -> Icons.Rounded.Computer
    }
}

@Composable
fun ConnectScreen(
    paired: PairedPc?,
    connected: Boolean,
    isScanning: Boolean,
    scanStatus: String,
    discovered: List<DiscoveredPc>,
    btDevices: List<PairedBluetoothItem>,
    pendingCode: String?,
    pairMessage: String,
    isPairing: Boolean,
    manualIp: String,
    manualPort: String,
    manualIpError: String? = null,
    laptopPin: String,
    successColor: Color,
    successBg: Color,
    onManualIpChange: (String) -> Unit,
    onManualPortChange: (String) -> Unit,
    onLaptopPinChange: (String) -> Unit,
    onPairWithPin: (String, Int) -> Unit,
    onScanQr: () -> Unit,
    onPasteQrLink: (String) -> Unit,
    onSearchDevices: () -> Unit,
    onCancelPair: () -> Unit,
    onPairPc: (DiscoveredPc) -> Unit,
    onRenamePairedPc: (String?) -> Unit,
    onBluetoothDeviceTap: (PairedBluetoothItem) -> Unit,
    onManualConnect: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    var showPasteDialog by remember { mutableStateOf(false) }
    var pastedLink by remember { mutableStateOf("") }
    var showRenameDialog by remember { mutableStateOf(false) }
    var renameDraft by remember { mutableStateOf("") }

    // Auto-scan once when opening Connect tab
    LaunchedEffect(Unit) {
        onSearchDevices()
    }

    val pulseTransition = rememberInfiniteTransition(label = "scanPulse")
    val pulseAlpha by pulseTransition.animateFloat(
        initialValue = 0.35f,
        targetValue = 1.0f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 850),
            repeatMode = RepeatMode.Reverse
        ),
        label = "pulseAlpha"
    )

    if (showPasteDialog) {
        AlertDialog(
            onDismissRequest = { showPasteDialog = false },
            title = { Text("Paste QR Link") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "Paste the link copied from LiteLink on your PC (litelink://pair?… or http://<ip>:<port>/?token=…).",
                        fontSize = 13.sp,
                        color = cs.onSurfaceVariant
                    )
                    OutlinedTextField(
                        value = pastedLink,
                        onValueChange = { pastedLink = it },
                        placeholder = { Text("litelink://pair?ip=192.168.1.10&port=47890&token=…") },
                        singleLine = false,
                        maxLines = 3,
                        modifier = Modifier.fillMaxWidth()
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        val value = pastedLink.trim()
                        showPasteDialog = false
                        pastedLink = ""
                        onPasteQrLink(value)
                    },
                    enabled = pastedLink.isNotBlank()
                ) {
                    Text("Pair Now")
                }
            },
            dismissButton = {
                TextButton(onClick = { showPasteDialog = false }) {
                    Text("Cancel")
                }
            }
        )
    }

    if (showRenameDialog && paired != null) {
        AlertDialog(
            onDismissRequest = { showRenameDialog = false },
            title = { Text("Rename Paired PC") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        "Set a custom display name for this PC on your phone (does not require re-pairing).",
                        fontSize = 13.sp,
                        color = cs.onSurfaceVariant
                    )
                    OutlinedTextField(
                        value = renameDraft,
                        onValueChange = { renameDraft = it.take(48) },
                        singleLine = true,
                        placeholder = { Text(paired.name) },
                        supportingText = {
                            Text("${renameDraft.trim().length}/48 chars • Original: ${paired.name}")
                        },
                        modifier = Modifier.fillMaxWidth()
                    )
                    if (!paired.customName.isNullOrBlank()) {
                        TextButton(
                            onClick = {
                                showRenameDialog = false
                                onRenamePairedPc(null)
                            }
                        ) {
                            Icon(Icons.Rounded.Restore, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text("Reset to ${paired.name}")
                        }
                    }
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        val cleaned = renameDraft.trim()
                        showRenameDialog = false
                        onRenamePairedPc(cleaned.ifBlank { null })
                    }
                ) {
                    Text("Save")
                }
            },
            dismissButton = {
                TextButton(onClick = { showRenameDialog = false }) {
                    Text("Cancel")
                }
            }
        )
    }

    if (paired != null) {
        AiryCard(cornerRadius = 18.dp) {
            Column(Modifier.padding(14.dp).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(
                    Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                        Icon(osIconForPc(paired.name), contentDescription = null, tint = cs.primary)
                        Spacer(Modifier.width(12.dp))
                        Column {
                            Text("Paired: ${paired.displayName}", color = cs.onSurface, fontWeight = FontWeight.SemiBold)
                            val meta = if (!paired.customName.isNullOrBlank()) {
                                "${paired.ip}:${paired.port} • Original: ${paired.name}"
                            } else {
                                "${paired.ip}:${paired.port}"
                            }
                            Text(
                                meta,
                                color = cs.onSurfaceVariant,
                                fontSize = 12.sp,
                                fontFamily = FontFamily.Monospace
                            )
                        }
                    }
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(if (connected) successBg else cs.surfaceContainerHigh)
                            .padding(horizontal = 10.dp, vertical = 4.dp)
                    ) {
                        Text(
                            if (connected) "Online" else "Offline",
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = if (connected) successColor else cs.onSurfaceVariant
                        )
                    }
                }
                OutlinedButton(
                    onClick = {
                        renameDraft = paired.displayName
                        showRenameDialog = true
                    },
                    shape = RoundedCornerShape(99.dp)
                ) {
                    Icon(Icons.Rounded.Edit, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("Rename PC")
                }
            }
        }
    }

    // Prominent Scan QR Code CTA + Paste QR Link Fallback
    Button(
        onClick = onScanQr,
        shape = RoundedCornerShape(99.dp),
        modifier = Modifier.fillMaxWidth().height(52.dp)
    ) {
        Icon(Icons.Rounded.QrCodeScanner, contentDescription = null, modifier = Modifier.size(22.dp))
        Spacer(Modifier.width(10.dp))
        Text("Scan PC QR Code", fontSize = 15.5.sp, fontWeight = FontWeight.SemiBold)
    }

    OutlinedButton(
        onClick = { showPasteDialog = true },
        shape = RoundedCornerShape(99.dp),
        modifier = Modifier.fillMaxWidth().height(46.dp)
    ) {
        Icon(Icons.Rounded.ContentPaste, contentDescription = null, modifier = Modifier.size(18.dp))
        Spacer(Modifier.width(8.dp))
        Text("Paste QR Link")
    }

    // Active Wi-Fi + Bluetooth Search button
    FilledTonalButton(
        onClick = onSearchDevices,
        enabled = !isScanning,
        shape = RoundedCornerShape(99.dp),
        modifier = Modifier.fillMaxWidth().height(46.dp)
    ) {
        if (isScanning) {
            CircularProgressIndicator(
                modifier = Modifier.size(18.dp),
                strokeWidth = 2.dp,
                color = cs.primary,
                trackColor = cs.primary.copy(alpha = 0.25f)
            )
            Spacer(Modifier.width(10.dp))
            Text("Searching Wi-Fi & Bluetooth…")
        } else {
            Icon(Icons.Rounded.Search, contentDescription = null, modifier = Modifier.size(20.dp))
            Spacer(Modifier.width(8.dp))
            Text("Rescan Nearby PCs")
        }
    }

    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        modifier = Modifier.padding(horizontal = 4.dp)
    ) {
        if (isScanning) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .alpha(pulseAlpha)
                    .clip(CircleShape)
                    .background(cs.primary)
            )
        }
        Text(scanStatus, fontSize = 12.5.sp, color = cs.onSurfaceVariant)
    }

    if (pendingCode != null || isPairing) {
        Card(
            colors = CardDefaults.cardColors(containerColor = cs.secondaryContainer),
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                Modifier.padding(18.dp).fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Text(
                    if (pendingCode != null) "Confirm code on your PC" else "Starting pairing…",
                    color = cs.onSecondaryContainer,
                    fontWeight = FontWeight.SemiBold
                )
                if (pendingCode != null) {
                    Text(
                        pendingCode,
                        color = cs.onSecondaryContainer,
                        fontSize = 36.sp,
                        fontWeight = FontWeight.Bold,
                        letterSpacing = 4.sp
                    )
                }
                if (pairMessage.isNotBlank()) {
                    Text(pairMessage, color = cs.onSecondaryContainer, fontSize = 12.5.sp)
                }
                OutlinedButton(onClick = onCancelPair, shape = RoundedCornerShape(99.dp)) {
                    Text("Cancel")
                }
            }
        }
    }

    Text("Nearby PCs on Wi-Fi", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onBackground)
    if (discovered.isEmpty()) {
        AiryCard(cornerRadius = 18.dp) {
            Text(
                if (isScanning) "Scanning your local network for LiteLink PCs…"
                else "No PCs found yet. Tap Rescan, Scan PC QR Code, or Paste QR Link above.",
                color = cs.onSurfaceVariant,
                fontSize = 13.sp,
                modifier = Modifier.padding(16.dp)
            )
        }
    } else {
        discovered.forEach { pc ->
            val isAlreadyPaired = paired != null && (
                (paired.deviceId.isNotBlank() && paired.deviceId == pc.deviceId) ||
                    (paired.ip == pc.ip && paired.port == pc.port)
                )
            AiryCard(
                cornerRadius = 18.dp,
                modifier = Modifier.clickable {
                    onManualIpChange(pc.ip)
                    onManualPortChange(pc.port.toString())
                }
            ) {
                Row(
                    Modifier.padding(14.dp).fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                        Box(
                            modifier = Modifier
                                .size(38.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .background(cs.primaryContainer),
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(osIconForPc(pc.name), contentDescription = null, tint = cs.onPrimaryContainer)
                        }
                        Spacer(Modifier.width(12.dp))
                        Column {
                            Text(pc.name, color = cs.onSurface, fontWeight = FontWeight.SemiBold)
                            Text(
                                "${pc.ip}:${pc.port}",
                                color = cs.onSurfaceVariant,
                                fontSize = 12.sp,
                                fontFamily = FontFamily.Monospace
                            )
                        }
                    }
                    if (isAlreadyPaired) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(99.dp))
                                .background(if (connected) successBg else cs.surfaceContainerHigh)
                                .padding(horizontal = 12.dp, vertical = 6.dp)
                        ) {
                            Text(
                                if (connected) "Paired" else "Saved",
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = if (connected) successColor else cs.onSurfaceVariant
                            )
                        }
                    } else {
                        Button(
                            onClick = { onPairPc(pc) },
                            enabled = !isPairing,
                            shape = RoundedCornerShape(99.dp)
                        ) {
                            Text(if (isPairing) "Pairing…" else "Pair")
                        }
                    }
                }
            }
        }
    }

    // 6-Digit PIN Card
    AiryCard(cornerRadius = 18.dp) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text("Enter PC's 6-Digit PIN", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = cs.onSurface)
            Text(
                "Type the 6-digit Pair PIN shown in LiteLink on your PC, plus your PC IP below (auto-filled if discovered).",
                fontSize = 12.sp,
                color = cs.onSurfaceVariant
            )
            OutlinedTextField(
                value = laptopPin,
                onValueChange = { value -> onLaptopPinChange(value.filter { it.isDigit() }.take(6)) },
                placeholder = { Text("e.g. 482910") },
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.fillMaxWidth()
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = manualIp,
                    onValueChange = onManualIpChange,
                    placeholder = { Text(discovered.firstOrNull()?.ip ?: "192.168.1.10") },
                    isError = manualIpError != null,
                    singleLine = true,
                    modifier = Modifier.weight(1.7f)
                )
                OutlinedTextField(
                    value = manualPort,
                    onValueChange = { value -> onManualPortChange(value.filter { it.isDigit() }.take(5)) },
                    placeholder = { Text(discovered.firstOrNull()?.port?.toString() ?: "47890") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.weight(1f)
                )
            }
            if (manualIpError != null) {
                Text(
                    manualIpError,
                    fontSize = 12.sp,
                    color = cs.error
                )
            }
            Button(
                onClick = {
                    val targetIp = manualIp.ifBlank { discovered.firstOrNull()?.ip.orEmpty() }
                    val matchedPort = discovered.firstOrNull { it.ip == targetIp.trim() }?.port
                    val targetPort = manualPort.toIntOrNull()?.takeIf { it in 1..65535 }
                        ?: matchedPort
                        ?: discovered.firstOrNull()?.port
                        ?: 47890
                    onPairWithPin(targetIp, targetPort)
                },
                enabled = !isPairing && laptopPin.length == 6,
                colors = ButtonDefaults.buttonColors(
                    disabledContainerColor = cs.surfaceContainerHigh,
                    disabledContentColor = cs.onSurfaceVariant.copy(alpha = 0.85f)
                ),
                shape = RoundedCornerShape(99.dp),
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(if (isPairing) "Verifying…" else "Pair with PC PIN")
            }
            TextButton(
                onClick = onManualConnect,
                enabled = !isPairing,
                modifier = Modifier.fillMaxWidth()
            ) {
                Text("Or request code from PC instead")
            }
            val displayPort = manualPort.toIntOrNull()?.takeIf { it in 1..65535 }
                ?: discovered.firstOrNull()?.port
                ?: 47890
            Text(
                "Same Wi-Fi • Allow port $displayPort/tcp in your PC firewall if pairing times out.",
                fontSize = 11.5.sp,
                color = cs.onSurfaceVariant
            )
        }
    }

    val sortedBtDevices = remember(btDevices) {
        btDevices.sortedWith(
            compareByDescending<PairedBluetoothItem> { it.isComputer }
                .thenBy { it.name.lowercase() }
        )
    }

    Text("Paired Bluetooth Devices", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onBackground)
    Text(
        "PCs are listed first — shown for reference only; LiteLink syncs over local Wi-Fi.",
        color = cs.onSurfaceVariant,
        fontSize = 11.5.sp
    )
    if (sortedBtDevices.isEmpty()) {
        Text(
            "Grant Bluetooth permission or pair your PC in Android Bluetooth settings.",
            color = cs.onSurfaceVariant,
            fontSize = 12.5.sp
        )
    } else {
        sortedBtDevices.forEach { dev ->
            AiryCard(
                cornerRadius = 16.dp,
                modifier = Modifier.clickable { onBluetoothDeviceTap(dev) }
            ) {
                Row(
                    Modifier.padding(14.dp).fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                        Icon(
                            if (dev.isComputer) Icons.Rounded.Laptop else Icons.Rounded.Bluetooth,
                            contentDescription = null,
                            tint = if (dev.isComputer) cs.primary else cs.onSurfaceVariant
                        )
                        Spacer(Modifier.width(12.dp))
                        Column {
                            Text(dev.name, color = cs.onSurface, fontWeight = FontWeight.Medium)
                            Text(
                                dev.address,
                                color = cs.onSurfaceVariant,
                                fontSize = 11.5.sp,
                                fontFamily = FontFamily.Monospace
                            )
                        }
                    }
                    if (dev.isComputer) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(99.dp))
                                .background(cs.primaryContainer)
                                .padding(horizontal = 8.dp, vertical = 3.dp)
                        ) {
                            Text(
                                "PC",
                                fontSize = 10.5.sp,
                                fontWeight = FontWeight.SemiBold,
                                color = cs.onPrimaryContainer
                            )
                        }
                    }
                }
            }
        }
    }
}
