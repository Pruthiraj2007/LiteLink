package dev.litelink.android.ui.onboarding

import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.BatterySaver
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Devices
import androidx.compose.material.icons.rounded.NotificationsActive
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Security
import androidx.compose.material.icons.rounded.Speed
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.litelink.android.LITELINK_THEMES
import dev.litelink.android.Prefs
import dev.litelink.android.core.AppInfo
import dev.litelink.android.core.LiteLinkLogo

@Composable
fun WelcomeWizard(
    themeMode: String,
    deviceName: String,
    notifGranted: Boolean,
    batteryUnrestricted: Boolean,
    onSelectTheme: (String) -> Unit,
    onSaveDeviceName: (String) -> Unit,
    onOpenNotifSettings: () -> Unit,
    onRequestBatteryOptimization: () -> Unit,
    onFinishToHome: () -> Unit,
    onFinishToConnect: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    var step by remember { mutableIntStateOf(0) }
    var draftName by remember(deviceName) { mutableStateOf(deviceName) }
    val totalSteps = 4

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(cs.background)
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(horizontal = 20.dp, vertical = 16.dp),
        verticalArrangement = Arrangement.SpaceBetween
    ) {
        // Header + step indicators
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    LiteLinkLogo(size = 28.dp, cornerRadius = 8.dp)
                    Spacer(Modifier.width(8.dp))
                    Text(
                        AppInfo.APP_NAME,
                        color = cs.onBackground,
                        fontWeight = FontWeight.Bold,
                        fontSize = 16.sp
                    )
                }
                TextButton(onClick = onFinishToHome) {
                    Text("Skip")
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                repeat(totalSteps) { index ->
                    val active = index <= step
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(4.dp)
                            .clip(RoundedCornerShape(99.dp))
                            .background(if (active) cs.primary else cs.surfaceContainerHigh)
                    )
                }
            }
        }

        // Scrollable step content
        Column(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(vertical = 20.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            when (step) {
                0 -> WelcomeStepIntro()
                1 -> WelcomeStepTheme(
                    themeMode = themeMode,
                    onSelectTheme = onSelectTheme
                )
                2 -> WelcomeStepPermissionsAndName(
                    draftName = draftName,
                    notifGranted = notifGranted,
                    batteryUnrestricted = batteryUnrestricted,
                    onDraftNameChange = { draftName = it.take(Prefs.MAX_DEVICE_NAME_LEN) },
                    onSaveName = {
                        if (draftName.isNotBlank()) onSaveDeviceName(draftName)
                    },
                    onOpenNotifSettings = onOpenNotifSettings,
                    onRequestBatteryOptimization = onRequestBatteryOptimization
                )
                3 -> WelcomeStepPair(
                    onFinishToConnect = {
                        if (draftName.isNotBlank() && draftName.trim() != deviceName.trim()) {
                            onSaveDeviceName(draftName)
                        }
                        onFinishToConnect()
                    },
                    onFinishToHome = {
                        if (draftName.isNotBlank() && draftName.trim() != deviceName.trim()) {
                            onSaveDeviceName(draftName)
                        }
                        onFinishToHome()
                    }
                )
            }
        }

        // Navigation footer
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (step > 0) {
                OutlinedButton(
                    onClick = { step -= 1 },
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.weight(1f).height(50.dp)
                ) {
                    Text("Back")
                }
            }
            if (step < totalSteps - 1) {
                Button(
                    onClick = {
                        if (step == 2 && draftName.isNotBlank() && draftName.trim() != deviceName.trim()) {
                            onSaveDeviceName(draftName)
                        }
                        step += 1
                    },
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.weight(if (step > 0) 1.5f else 1f).height(50.dp)
                ) {
                    Text(if (step == 0) "Get Started" else "Next", fontWeight = FontWeight.SemiBold)
                }
            } else {
                Button(
                    onClick = {
                        if (draftName.isNotBlank() && draftName.trim() != deviceName.trim()) {
                            onSaveDeviceName(draftName)
                        }
                        onFinishToHome()
                    },
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.weight(1.5f).height(50.dp)
                ) {
                    Text("Finish", fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

@Composable
private fun WelcomeStepIntro() {
    val cs = MaterialTheme.colorScheme
    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Spacer(Modifier.height(12.dp))
        LiteLinkLogo(size = 80.dp, cornerRadius = 22.dp)
        Text(
            "Welcome to LiteLink",
            color = cs.onBackground,
            fontSize = 26.sp,
            fontWeight = FontWeight.Bold,
            textAlign = TextAlign.Center
        )
        Text(
            "Seamless, local-first sync between your Android phone and PC — zero cloud accounts, zero trackers.",
            color = cs.onSurfaceVariant,
            fontSize = 14.sp,
            textAlign = TextAlign.Center
        )
    }

    Spacer(Modifier.height(6.dp))

    FeatureCard(
        icon = Icons.Rounded.Wifi,
        title = "Direct over Local Wi-Fi",
        body = "Your clipboard, notifications, and files travel straight between your devices on your LAN."
    )
    FeatureCard(
        icon = Icons.Rounded.Security,
        title = "Private & Zero Cloud",
        body = "Every connection is authenticated by a per-device token generated right on your PC."
    )
    FeatureCard(
        icon = Icons.Rounded.Speed,
        title = "Lightweight 64 KB Streaming",
        body = "Send large files smoothly with minimal RAM and battery impact."
    )
}

@Composable
private fun FeatureCard(icon: ImageVector, title: String, body: String) {
    val cs = MaterialTheme.colorScheme
    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Row(
            modifier = Modifier.padding(16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(42.dp)
                    .clip(RoundedCornerShape(12.dp))
                    .background(cs.primaryContainer),
                contentAlignment = Alignment.Center
            ) {
                Icon(icon, contentDescription = null, tint = cs.onPrimaryContainer)
            }
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(title, color = cs.onSurface, fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp)
                Text(body, color = cs.onSurfaceVariant, fontSize = 12.5.sp)
            }
        }
    }
}

@Composable
private fun WelcomeStepTheme(
    themeMode: String,
    onSelectTheme: (String) -> Unit
) {
    val cs = MaterialTheme.colorScheme
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Icon(Icons.Rounded.Palette, contentDescription = null, tint = cs.primary, modifier = Modifier.size(30.dp))
        Text("Pick Your Theme", color = cs.onBackground, fontSize = 24.sp, fontWeight = FontWeight.Bold)
        Text(
            "Preview any of the 7 themes live right now. You can change it anytime in Settings.",
            color = cs.onSurfaceVariant,
            fontSize = 13.5.sp
        )
    }

    val rows = LITELINK_THEMES.chunked(2)
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        rows.forEach { rowItems ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                rowItems.forEach { opt ->
                    val selected = themeMode == opt.id
                    Card(
                        colors = CardDefaults.cardColors(
                            containerColor = if (selected) cs.primaryContainer else cs.surfaceContainer
                        ),
                        shape = RoundedCornerShape(16.dp),
                        modifier = Modifier
                            .weight(1f)
                            .border(
                                width = if (selected) 2.dp else 1.dp,
                                color = if (selected) cs.primary else cs.outlineVariant,
                                shape = RoundedCornerShape(16.dp)
                            )
                            .clickable { onSelectTheme(opt.id) }
                    ) {
                        Row(
                            modifier = Modifier.padding(14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(30.dp)
                                    .clip(CircleShape)
                                    .background(opt.swatchBg)
                                    .border(3.dp, opt.swatchAccent, CircleShape)
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    opt.label.split(" ").first(),
                                    color = if (selected) cs.onPrimaryContainer else cs.onSurface,
                                    fontWeight = FontWeight.SemiBold,
                                    fontSize = 13.5.sp,
                                    maxLines = 1
                                )
                                Text(
                                    if (opt.isDark) "Dark" else "Light",
                                    color = if (selected) cs.onPrimaryContainer.copy(alpha = 0.8f) else cs.onSurfaceVariant,
                                    fontSize = 11.sp
                                )
                            }
                        }
                    }
                }
                if (rowItems.size == 1) {
                    Spacer(Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun WelcomeStepPermissionsAndName(
    draftName: String,
    notifGranted: Boolean,
    batteryUnrestricted: Boolean,
    onDraftNameChange: (String) -> Unit,
    onSaveName: () -> Unit,
    onOpenNotifSettings: () -> Unit,
    onRequestBatteryOptimization: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Icon(Icons.Rounded.Devices, contentDescription = null, tint = cs.primary, modifier = Modifier.size(30.dp))
        Text("Device Name & Reliability", color = cs.onBackground, fontSize = 24.sp, fontWeight = FontWeight.Bold)
        Text(
            "Give your phone a friendly name and optionally enable background permissions.",
            color = cs.onSurfaceVariant,
            fontSize = 13.5.sp
        )
    }

    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text("Phone Display Name", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
            OutlinedTextField(
                value = draftName,
                onValueChange = onDraftNameChange,
                singleLine = true,
                placeholder = { Text(Build.MODEL) },
                supportingText = { Text("${draftName.length}/${Prefs.MAX_DEVICE_NAME_LEN} chars • Defaults to ${Build.MODEL}") },
                modifier = Modifier.fillMaxWidth()
            )
            FilledTonalButton(
                onClick = onSaveName,
                enabled = draftName.isNotBlank(),
                shape = RoundedCornerShape(12.dp)
            ) {
                Text("Save Name")
            }
        }
    }

    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Row(
            Modifier.padding(16.dp).fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                modifier = Modifier.weight(1f)
            ) {
                Icon(Icons.Rounded.NotificationsActive, contentDescription = null, tint = cs.primary)
                Column {
                    Text("Notification Access", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
                    Text(
                        if (notifGranted) "Granted — alerts mirror to PC" else "Optional: mirror phone alerts to PC",
                        fontSize = 12.sp,
                        color = cs.onSurfaceVariant
                    )
                }
            }
            if (notifGranted) {
                Icon(Icons.Rounded.CheckCircle, contentDescription = "Enabled", tint = cs.primary)
            } else {
                FilledTonalButton(onClick = onOpenNotifSettings, shape = RoundedCornerShape(10.dp)) {
                    Text("Enable")
                }
            }
        }
    }

    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Row(
            Modifier.padding(16.dp).fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                modifier = Modifier.weight(1f)
            ) {
                Icon(Icons.Rounded.BatterySaver, contentDescription = null, tint = cs.primary)
                Column {
                    Text("Unrestricted Battery", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
                    Text(
                        if (batteryUnrestricted) "Granted — stays alive screen-off" else "Keeps sync connected with screen off",
                        fontSize = 12.sp,
                        color = cs.onSurfaceVariant
                    )
                }
            }
            if (batteryUnrestricted) {
                Icon(Icons.Rounded.CheckCircle, contentDescription = "Enabled", tint = cs.primary)
            } else {
                FilledTonalButton(onClick = onRequestBatteryOptimization, shape = RoundedCornerShape(10.dp)) {
                    Text("Allow")
                }
            }
        }
    }
}

@Composable
private fun WelcomeStepPair(
    onFinishToConnect: () -> Unit,
    onFinishToHome: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Spacer(Modifier.height(10.dp))
        Box(
            modifier = Modifier
                .size(72.dp)
                .clip(RoundedCornerShape(22.dp))
                .background(cs.primaryContainer),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                Icons.Rounded.QrCodeScanner,
                contentDescription = null,
                tint = cs.onPrimaryContainer,
                modifier = Modifier.size(36.dp)
            )
        }
        Text(
            "Pair Your First PC",
            color = cs.onBackground,
            fontSize = 24.sp,
            fontWeight = FontWeight.Bold,
            textAlign = TextAlign.Center
        )
        Text(
            "Open LiteLink on your Windows or Linux PC, go to Connect, and scan its QR code or enter the 6-digit PIN.",
            color = cs.onSurfaceVariant,
            fontSize = 13.5.sp,
            textAlign = TextAlign.Center
        )
        Spacer(Modifier.height(6.dp))
        Button(
            onClick = onFinishToConnect,
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth().height(52.dp)
        ) {
            Icon(Icons.Rounded.QrCodeScanner, contentDescription = null)
            Spacer(Modifier.width(8.dp))
            Text("Scan QR / Pair PC", fontWeight = FontWeight.SemiBold)
        }
        OutlinedButton(
            onClick = onFinishToHome,
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth().height(48.dp)
        ) {
            Text("Go to Home Instead")
        }
    }
}
