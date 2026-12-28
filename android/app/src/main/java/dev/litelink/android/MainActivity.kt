package dev.litelink.android

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.OpenableColumns
import android.provider.Settings
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONObject
import java.util.concurrent.TimeUnit

private enum class AppTab(val label: String, val icon: ImageVector) {
    Home("Home", Icons.Rounded.Home),
    Connect("Connect", Icons.Rounded.QrCodeScanner),
    Files("Files", Icons.Rounded.FolderOpen),
    Settings("Settings", Icons.Rounded.Settings)
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        LiteLinkService.start(this)

        setContent {
            var themeMode by remember { mutableStateOf(Prefs.themeMode(this)) }
            val darkTheme = !isLightTheme(themeMode)
            var keepBg by remember { mutableStateOf(Prefs.keepRunningInBackground(this)) }
            var currentTab by remember { mutableStateOf(if (Prefs.loadPairedPc(this) != null) AppTab.Home else AppTab.Connect) }
            val servicePaired by LiteLinkService.pairedPc.collectAsState()
            val servicePairedInitialized by LiteLinkService.pairedPcInitialized.collectAsState()
            var localPaired by remember { mutableStateOf(Prefs.loadPairedPc(this)) }
            val paired = if (servicePairedInitialized) servicePaired else localPaired
            LaunchedEffect(servicePairedInitialized, servicePaired) {
                if (servicePairedInitialized) {
                    localPaired = servicePaired
                }
            }
            var manualIp by remember { mutableStateOf("") }
            var manualPort by remember { mutableStateOf("47890") }
            var laptopPin by remember { mutableStateOf("") }
            var statusBanner by remember { mutableStateOf<String?>(null) }

            val scope = rememberCoroutineScope()
            val discovered by DiscoveryClient.pcs.collectAsState()
            val btDevices by DiscoveryClient.btDevices.collectAsState()
            val isScanning by DiscoveryClient.isScanning.collectAsState()
            val scanStatus by DiscoveryClient.scanStatus.collectAsState()
            val connected by LiteLinkService.connected.collectAsState()
            val lastError by LiteLinkService.lastError.collectAsState()
            val recentEvents by LiteLinkService.recentEvents.collectAsState()
            val activeTransfer by LiteLinkService.activeTransfer.collectAsState()
            val phoneBattery by LiteLinkService.phoneBattery.collectAsState()
            val pcBattery by LiteLinkService.pcBattery.collectAsState()
            val clipboardHistory by LiteLinkService.clipboardHistory.collectAsState()
            val mirroredNotifs by LiteLinkService.mirroredNotifs.collectAsState()
            val pendingCode by LiteLinkService.pendingPairCode.collectAsState()
            val pairMessage by LiteLinkService.pairMessage.collectAsState()
            val isPairing by LiteLinkService.isPairing.collectAsState()
            var updateState by remember { mutableStateOf<AndroidUpdateState>(AndroidUpdateState.Idle) }

            // Refresh notification access & battery optimization state on ON_RESUME
            var notifGranted by remember { mutableStateOf(LiteLinkService.hasNotificationAccess(this)) }
            var batteryUnrestricted by remember { mutableStateOf(isBatteryOptimizationIgnored()) }
            val lifecycleOwner = LocalLifecycleOwner.current
            DisposableEffect(lifecycleOwner) {
                val obs = LifecycleEventObserver { _, event ->
                    if (event == Lifecycle.Event.ON_RESUME) {
                        notifGranted = LiteLinkService.hasNotificationAccess(this@MainActivity)
                        if (notifGranted) NotificationMirrorService.rebindIfNeeded(this@MainActivity)
                        batteryUnrestricted = isBatteryOptimizationIgnored()
                        localPaired = Prefs.loadPairedPc(this@MainActivity)
                    }
                }
                lifecycleOwner.lifecycle.addObserver(obs)
                onDispose { lifecycleOwner.lifecycle.removeObserver(obs) }
            }

            // Update status bar & navigation bar icon colors for Light/Dark theme
            val view = LocalView.current
            SideEffect {
                val controller = WindowInsetsControllerCompat(window, view)
                controller.isAppearanceLightStatusBars = !darkTheme
                controller.isAppearanceLightNavigationBars = !darkTheme
            }

            val http = remember {
                OkHttpClient.Builder()
                    .connectTimeout(10, TimeUnit.SECONDS)
                    .readTimeout(12, TimeUnit.SECONDS)
                    .build()
            }

            val safeStartActivity: (Intent, String) -> Unit = { intent, fallbackMsg ->
                runCatching { startActivity(intent) }.onFailure {
                    statusBanner = fallbackMsg
                    Toast.makeText(this@MainActivity, fallbackMsg, Toast.LENGTH_SHORT).show()
                }
            }

            // Runtime permission launcher for notifications & Bluetooth
            val permsLauncher = rememberLauncherForActivityResult(
                ActivityResultContracts.RequestMultiplePermissions()
            ) {
                DiscoveryClient.refreshBluetooth(this)
            }

            // QR Scanner launcher
            val qrLauncher = rememberLauncherForActivityResult(ScanContract()) { result ->
                val raw = result.contents ?: return@rememberLauncherForActivityResult
                scope.launch {
                    statusBanner = "Connecting via QR code…"
                    val outcome = pairFromQrUri(http, raw)
                    outcome.onSuccess { newPc ->
                        Prefs.savePairedPc(this@MainActivity, newPc)
                        localPaired = newPc
                        statusBanner = null
                        LiteLinkService.start(this@MainActivity)
                        LiteLinkService.notifyPairedPcUpdated(newPc)
                        currentTab = AppTab.Home
                        Toast.makeText(this@MainActivity, "Connected to ${newPc.name}!", Toast.LENGTH_SHORT).show()
                    }.onFailure { err ->
                        statusBanner = err.message ?: "Invalid LiteLink QR code"
                    }
                }
            }

            // Camera permission launcher for QR scan
            val cameraLauncher = rememberLauncherForActivityResult(
                ActivityResultContracts.RequestPermission()
            ) { granted ->
                if (granted) {
                    launchQrScanner(qrLauncher)
                } else {
                    statusBanner = "Camera permission is required to scan the PC QR code."
                }
            }

            // Native file picker to send files to PC (reuses LiteLinkService.uploadFileToPc)
            val filePicker = rememberLauncherForActivityResult(
                ActivityResultContracts.OpenDocument()
            ) { uri ->
                val pc = paired
                if (uri != null && pc != null) {
                    scope.launch {
                        val name = resolveFileName(uri) ?: "file"
                        statusBanner = "Sending $name…"
                        val res = LiteLinkService.uploadFileToPc(this@MainActivity, pc, uri, name)
                        statusBanner = if (res.isSuccess) {
                            "Sent $name to ${pc.name}!"
                        } else {
                            "Failed to send $name"
                        }
                    }
                }
            }

            // Start discovery & ask permissions once on launch
            LaunchedEffect(Unit) {
                val needed = mutableListOf<String>()
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    if (ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                        needed.add(Manifest.permission.POST_NOTIFICATIONS)
                    }
                }
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                    if (ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.BLUETOOTH_CONNECT) != PackageManager.PERMISSION_GRANTED) {
                        needed.add(Manifest.permission.BLUETOOTH_CONNECT)
                    }
                }
                if (needed.isNotEmpty()) permsLauncher.launch(needed.toTypedArray())
                DiscoveryClient.refreshBluetooth(this@MainActivity)
                DiscoveryClient.listenLoop(this@MainActivity)
            }

            LiteLinkTheme(themeId = themeMode) {
                val cs = MaterialTheme.colorScheme
                val successColor = if (darkTheme) LiteLinkColors.SuccessDark else LiteLinkColors.SuccessLight
                val successBg = if (darkTheme) LiteLinkColors.SuccessContainerDark else LiteLinkColors.SuccessContainerLight

                Scaffold(
                    containerColor = cs.background,
                    topBar = {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .statusBarsPadding()
                                .padding(horizontal = 20.dp, vertical = 14.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Box(
                                    modifier = Modifier
                                        .size(36.dp)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(
                                            Brush.linearGradient(
                                                colorStops = arrayOf(
                                                    0.0f to Color(0xFF3B7BFF),
                                                    0.55f to Color(0xFF1D56C9),
                                                    1.0f to Color(0xFF0F3A96)
                                                ),
                                                start = Offset.Zero,
                                                end = Offset.Infinite
                                            )
                                        ),
                                    contentAlignment = Alignment.Center
                                ) {
                                    Image(
                                        painter = painterResource(id = R.drawable.ic_launcher_foreground),
                                        contentDescription = "LiteLink Logo",
                                        contentScale = ContentScale.Fit,
                                        modifier = Modifier.requiredSize(58.dp)
                                    )
                                }
                                Spacer(Modifier.width(10.dp))
                                Column {
                                    Text("LiteLink", color = cs.onBackground, fontSize = 20.sp, fontWeight = FontWeight.Bold)
                                    Text(
                                        if (connected) "Synced live" else "Ecosystem Companion",
                                        color = if (connected) successColor else cs.onSurfaceVariant,
                                        fontSize = 11.5.sp
                                    )
                                }
                            }
                            IconButton(onClick = {
                                val next = if (darkTheme) "light" else "dark"
                                themeMode = next
                                Prefs.setThemeMode(this@MainActivity, next)
                            }) {
                                Icon(
                                    if (darkTheme) Icons.Rounded.LightMode else Icons.Rounded.DarkMode,
                                    contentDescription = "Toggle theme",
                                    tint = cs.onSurface
                                )
                            }
                        }
                    },
                    bottomBar = {
                        NavigationBar(containerColor = cs.surfaceContainerLow) {
                            AppTab.entries.forEach { tab ->
                                NavigationBarItem(
                                    selected = currentTab == tab,
                                    onClick = { currentTab = tab },
                                    icon = { Icon(tab.icon, contentDescription = tab.label) },
                                    label = { Text(tab.label, fontSize = 11.sp) }
                                )
                            }
                        }
                    }
                ) { padding ->
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(padding)
                            .verticalScroll(rememberScrollState())
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp)
                    ) {
                        statusBanner?.let { msg ->
                            Card(
                                colors = CardDefaults.cardColors(containerColor = cs.secondaryContainer),
                                shape = RoundedCornerShape(14.dp),
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Row(
                                    Modifier.padding(12.dp).fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Text(msg, color = cs.onSecondaryContainer, fontSize = 13.sp, modifier = Modifier.weight(1f))
                                    IconButton(onClick = { statusBanner = null }, modifier = Modifier.size(24.dp)) {
                                        Icon(Icons.Rounded.Close, contentDescription = "Close", tint = cs.onSecondaryContainer, modifier = Modifier.size(16.dp))
                                    }
                                }
                            }
                        }

                        when (currentTab) {
                            AppTab.Home -> HomeTab(
                                paired = paired,
                                connected = connected,
                                lastError = lastError,
                                recentEvents = recentEvents,
                                activeTransfer = activeTransfer,
                                phoneBattery = phoneBattery,
                                pcBattery = pcBattery,
                                notifGranted = notifGranted,
                                successColor = successColor,
                                successBg = successBg,
                                onGoConnect = { currentTab = AppTab.Connect },
                                onReconnect = {
                                    LiteLinkService.start(this@MainActivity)
                                    LiteLinkService.activeInstance?.reconnectNow()
                                },
                                onRefreshStatus = {
                                    LiteLinkService.start(this@MainActivity)
                                    NotificationMirrorService.rebindIfNeeded(this@MainActivity)
                                    LiteLinkService.activeInstance?.checkConnectionNow()
                                    scope.launch {
                                        DiscoveryClient.activeSubnetScan(this@MainActivity, manualPort.toIntOrNull() ?: 47890)
                                    }
                                    statusBanner = if (connected) "Connection verified — online" else "Refreshing connection status…"
                                },
                                onRingPc = {
                                    LiteLinkService.activeInstance?.ringPc()
                                    statusBanner = "Ringing ${paired?.name ?: "PC"}…"
                                },
                                onPcMedia = { action ->
                                    LiteLinkService.activeInstance?.sendPcMediaCommand(action)
                                },
                                onPushClipboard = {
                                    LiteLinkService.start(this@MainActivity)
                                    val ok = LiteLinkService.activeInstance?.pushClipboardNow(auto = false) == true
                                    statusBanner = if (ok) "Clipboard sent to PC!" else "Copy text first (or connect to PC)"
                                },
                                onSendFile = { filePicker.launch(arrayOf("*/*")) },
                                onOpenNotifSettings = {
                                    safeStartActivity(
                                        Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS),
                                        "Could not open Notification Access settings"
                                    )
                                }
                            )

                            AppTab.Connect -> ConnectTab(
                                paired = paired,
                                connected = connected,
                                isScanning = isScanning,
                                scanStatus = scanStatus,
                                discovered = discovered,
                                btDevices = btDevices,
                                pendingCode = pendingCode,
                                pairMessage = pairMessage,
                                isPairing = isPairing,
                                manualIp = manualIp,
                                manualPort = manualPort,
                                laptopPin = laptopPin,
                                successColor = successColor,
                                successBg = successBg,
                                onManualIpChange = { manualIp = it },
                                onManualPortChange = { manualPort = it },
                                onLaptopPinChange = { laptopPin = it },
                                onPairWithPin = { targetIp, targetPort ->
                                    val ip = targetIp.trim().ifBlank { manualIp.trim() }.ifBlank { discovered.firstOrNull()?.ip.orEmpty() }
                                    if (ip.isBlank()) {
                                        statusBanner = "Enter your PC's IP address below (or tap Search Devices first)."
                                    } else {
                                        LiteLinkService.start(this@MainActivity)
                                        val svc = LiteLinkService.activeInstance
                                        if (svc == null) {
                                            statusBanner = "Starting sync service — tap Pair with PIN again in a moment."
                                        } else {
                                            svc.pairWithPin(
                                                ip = ip,
                                                port = targetPort,
                                                pin = laptopPin,
                                                onApproved = { newPaired ->
                                                    laptopPin = ""
                                                    localPaired = newPaired
                                                    currentTab = AppTab.Home
                                                    Toast.makeText(this@MainActivity, "Connected to ${newPaired.name}!", Toast.LENGTH_SHORT).show()
                                                },
                                                onError = { msg -> statusBanner = msg }
                                            )
                                        }
                                    }
                                },
                                onScanQr = {
                                    if (ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
                                        launchQrScanner(qrLauncher)
                                    } else {
                                        cameraLauncher.launch(Manifest.permission.CAMERA)
                                    }
                                },
                                onSearchDevices = {
                                    scope.launch {
                                        DiscoveryClient.activeSubnetScan(this@MainActivity, manualPort.toIntOrNull() ?: 47890)
                                    }
                                },
                                onCancelPair = {
                                    LiteLinkService.activeInstance?.cancelPairing()
                                },
                                onPairPc = { pc ->
                                    LiteLinkService.start(this@MainActivity)
                                    val svc = LiteLinkService.activeInstance
                                    if (svc == null) {
                                        statusBanner = "Starting sync service — tap Pair again in a moment."
                                    } else {
                                        svc.startPairing(
                                            pc = pc,
                                            onApproved = { newPaired ->
                                                localPaired = newPaired
                                                currentTab = AppTab.Home
                                                Toast.makeText(this@MainActivity, "Connected to ${newPaired.name}!", Toast.LENGTH_SHORT).show()
                                            },
                                            onError = { msg -> statusBanner = msg }
                                        )
                                    }
                                },
                                onBluetoothDeviceTap = { dev ->
                                    statusBanner = "${dev.name} is paired via Bluetooth. LiteLink sync runs over Wi-Fi — tap Scan PC QR Code or Search Devices."
                                },
                                onManualConnect = {
                                    val ip = manualIp.trim()
                                    val port = manualPort.toIntOrNull() ?: 47890
                                    if (ip.isEmpty()) {
                                        statusBanner = "Enter your PC's IP address (shown in LiteLink on your PC)."
                                    } else if (!isPairing) {
                                        scope.launch {
                                            statusBanner = "Checking $ip:$port…"
                                            val found = DiscoveryClient.probePc(ip, port)
                                            if (found == null) {
                                                statusBanner = "Could not reach $ip:$port. Check same Wi-Fi and switch PC Wi-Fi to Private."
                                            } else {
                                                statusBanner = null
                                                LiteLinkService.start(this@MainActivity)
                                                val svc = LiteLinkService.activeInstance
                                                if (svc == null) {
                                                    statusBanner = "Starting sync service — tap Connect again in a moment."
                                                } else {
                                                    svc.startPairing(
                                                        pc = found,
                                                        onApproved = { newPaired ->
                                                            localPaired = newPaired
                                                            currentTab = AppTab.Home
                                                            Toast.makeText(this@MainActivity, "Connected to ${newPaired.name}!", Toast.LENGTH_SHORT).show()
                                                        },
                                                        onError = { msg -> statusBanner = msg }
                                                    )
                                                }
                                            }
                                        }
                                    }
                                }
                            )

                            AppTab.Files -> FilesTab(
                                paired = paired,
                                activeTransfer = activeTransfer,
                                clipboardHistory = clipboardHistory,
                                onPickFile = { filePicker.launch(arrayOf("*/*")) },
                                onPushClipboard = {
                                    LiteLinkService.start(this@MainActivity)
                                    val ok = LiteLinkService.activeInstance?.pushClipboardNow(auto = false) == true
                                    statusBanner = if (ok) "Clipboard sent to PC!" else "Copy text first (or connect to PC)"
                                },
                                onGoConnect = { currentTab = AppTab.Connect },
                                onCopyClip = { text ->
                                    val cm = getSystemService(android.content.ClipboardManager::class.java)
                                    cm?.setPrimaryClip(android.content.ClipData.newPlainText("LiteLink", text))
                                    statusBanner = "Copied to clipboard!"
                                },
                                onClearClip = { LiteLinkService.clearClipboardHistory() }
                            )

                            AppTab.Settings -> SettingsTab(
                                themeMode = themeMode,
                                keepBg = keepBg,
                                deviceName = Prefs.deviceName(this@MainActivity),
                                notifGranted = notifGranted,
                                batteryUnrestricted = batteryUnrestricted,
                                hasPairedPc = paired != null,
                                updateState = updateState,
                                mirroredNotifs = mirroredNotifs,
                                onSelectTheme = { next ->
                                    themeMode = next
                                    Prefs.setThemeMode(this@MainActivity, next)
                                },
                                onToggleKeepBg = { enabled ->
                                    keepBg = enabled
                                    Prefs.setKeepRunningInBackground(this@MainActivity, enabled)
                                    statusBanner = if (enabled) "LiteLink will stay running in the background" else "LiteLink will stop when closed"
                                },
                                onSendTestNotif = {
                                    LiteLinkService.start(this@MainActivity)
                                    val sent = LiteLinkService.activeInstance?.sendTestNotificationToPc() == true
                                    statusBanner = if (sent) "Test notification sent to PC!" else "Connect to your PC first to test mirroring."
                                },
                                onOpenNotifSettings = {
                                    safeStartActivity(
                                        Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS),
                                        "Could not open Notification Access settings"
                                    )
                                },
                                onOpenAppDetails = {
                                    val intent = Intent(
                                        Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                                        Uri.parse("package:$packageName")
                                    )
                                    safeStartActivity(intent, "Could not open App Info settings")
                                },
                                onRequestBatteryOptimization = {
                                    val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS).apply {
                                        data = Uri.parse("package:$packageName")
                                    }
                                    runCatching { startActivity(intent) }.onFailure {
                                        safeStartActivity(
                                            Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS),
                                            "Open Battery settings manually and set LiteLink to Unrestricted"
                                        )
                                    }
                                },
                                onRequestPerms = {
                                    val req = mutableListOf<String>()
                                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) req.add(Manifest.permission.POST_NOTIFICATIONS)
                                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                                        req.add(Manifest.permission.BLUETOOTH_CONNECT)
                                    }
                                    if (req.isNotEmpty()) permsLauncher.launch(req.toTypedArray())
                                },
                                onCheckUpdate = {
                                    scope.launch {
                                        updateState = AndroidUpdateState.Checking
                                        updateState = GitHubUpdater.checkLatest()
                                    }
                                },
                                onOpenUrl = { url ->
                                    safeStartActivity(
                                        Intent(Intent.ACTION_VIEW, Uri.parse(url)),
                                        "No browser app found to open link"
                                    )
                                },
                                onUnpair = {
                                    Prefs.clearPairedPc(this@MainActivity)
                                    LiteLinkService.activeInstance?.disconnect()
                                    LiteLinkService.notifyPairedPcUpdated(null)
                                    localPaired = null
                                    currentTab = AppTab.Connect
                                }
                            )
                        }
                        Spacer(Modifier.height(12.dp))
                    }
                }
            }
        }
    }

    private fun launchQrScanner(launcher: androidx.activity.result.ActivityResultLauncher<ScanOptions>) {
        val opts = ScanOptions().apply {
            setPrompt("Scan the QR code shown in LiteLink on your PC")
            setBeepEnabled(false)
            setOrientationLocked(true)
            setDesiredBarcodeFormats(ScanOptions.QR_CODE)
        }
        launcher.launch(opts)
    }

    private suspend fun pairFromQrUri(http: OkHttpClient, raw: String): Result<PairedPc> = withContext(Dispatchers.IO) {
        runCatching {
            val uri = Uri.parse(raw.trim())
            if (uri.scheme != "litelink" || uri.host != "pair") {
                error("Not a LiteLink QR code. Open Devices & QR on your PC.")
            }
            val ip = uri.getQueryParameter("ip")?.trim().orEmpty()
            if (ip.isBlank()) error("QR missing PC IP")
            val port = uri.getQueryParameter("port")?.trim()?.toIntOrNull() ?: 47890
            val qrToken = uri.getQueryParameter("token")?.trim().orEmpty()
            if (qrToken.isBlank()) error("QR missing pairing token")

            val body = JSONObject().apply {
                put("qr_token", qrToken)
                put("device_id", Prefs.deviceId(this@MainActivity))
                put("device_name", Prefs.deviceName(this@MainActivity))
                put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
                put("platform", "android")
            }.toString()

            val req = Request.Builder()
                .url("http://$ip:$port/api/pair/qr")
                .post(body.toRequestBody("application/json".toMediaType()))
                .build()

            try {
                http.newCall(req).execute().use { r ->
                    val text = r.body?.string().orEmpty()
                    val json = runCatching { JSONObject(text) }.getOrNull()
                    if (!r.isSuccessful || json == null || !json.optBoolean("ok")) {
                        error(json?.optString("error")?.ifBlank { null } ?: "QR pairing rejected by $ip:$port (HTTP ${r.code})")
                    }
                    val token = json.optString("token")
                    if (token.isBlank()) error("PC approved QR without returning a token.")
                    PairedPc(
                        deviceId = json.optString("pc_device_id"),
                        name = json.optString("pc_name", "LiteLink PC"),
                        ip = ip,
                        port = port,
                        token = token
                    )
                }
            } catch (t: java.net.SocketTimeoutException) {
                error("Timed out reaching $ip:$port. Check same Wi-Fi and switch PC Wi-Fi profile to Private.")
            } catch (t: java.net.ConnectException) {
                error("Connection refused at $ip:$port. Make sure LiteLink is open on your PC.")
            }
        }
    }

    private fun isBatteryOptimizationIgnored(): Boolean {
        val pm = getSystemService(PowerManager::class.java) ?: return false
        return pm.isIgnoringBatteryOptimizations(packageName)
    }

    private fun resolveFileName(uri: Uri): String? = runCatching {
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
    }.getOrNull()
}

private fun formatBytes(bytes: Long): String {
    if (bytes < 1024) return "$bytes B"
    val kb = bytes / 1024.0
    if (kb < 1024) return "%.1f KB".format(kb)
    val mb = kb / 1024.0
    if (mb < 1024) return "%.1f MB".format(mb)
    return "%.2f GB".format(mb / 1024.0)
}

@Composable
private fun TransferProgressCard(transfer: TransferProgress) {
    val cs = MaterialTheme.colorScheme
    val pctText = if (transfer.totalBytes > 0) "${(transfer.percent * 100).toInt()}%" else "…"
    val detail = if (transfer.totalBytes > 0) {
        "${formatBytes(transfer.transferredBytes)} / ${formatBytes(transfer.totalBytes)}"
    } else {
        formatBytes(transfer.transferredBytes)
    }
    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainerHigh),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                    Icon(
                        if (transfer.direction == "Uploading") Icons.Rounded.CloudUpload else Icons.Rounded.CloudDownload,
                        contentDescription = null,
                        tint = cs.primary,
                        modifier = Modifier.size(18.dp)
                    )
                    Spacer(Modifier.width(8.dp))
                    Text("${transfer.direction} ${transfer.fileName}", color = cs.onSurface, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
                }
                Spacer(Modifier.width(8.dp))
                Text(pctText, color = cs.primary, fontSize = 13.sp, fontWeight = FontWeight.Bold)
            }
            if (transfer.totalBytes > 0) {
                LinearProgressIndicator(
                    progress = { transfer.percent },
                    modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(99.dp))
                )
            } else {
                LinearProgressIndicator(
                    modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(99.dp))
                )
            }
            Text(detail, color = cs.onSurfaceVariant, fontSize = 11.5.sp, fontFamily = FontFamily.Monospace)
        }
    }
}

@Composable
private fun HomeTab(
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
    if (paired == null) {
        Card(
            colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
            shape = RoundedCornerShape(22.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(Modifier.padding(22.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Icon(Icons.Rounded.PhonelinkSetup, contentDescription = null, tint = cs.primary, modifier = Modifier.size(36.dp))
                Text("Pair your PC in seconds", fontSize = 21.sp, fontWeight = FontWeight.Bold, color = cs.onSurface)
                Text(
                    "Scan the QR code in LiteLink on your PC, or search for your PC on Wi-Fi.",
                    fontSize = 13.5.sp,
                    color = cs.onSurfaceVariant
                )
                Button(
                    onClick = onGoConnect,
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth().height(48.dp)
                ) {
                    Icon(Icons.Rounded.QrCodeScanner, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(8.dp))
                    Text("Connect to PC", fontWeight = FontWeight.SemiBold)
                }
            }
        }
        return
    }

    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(24.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween, modifier = Modifier.fillMaxWidth()) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(
                        modifier = Modifier.size(48.dp).clip(RoundedCornerShape(14.dp)).background(cs.primaryContainer),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(Icons.Rounded.Computer, contentDescription = null, tint = cs.onPrimaryContainer)
                    }
                    Spacer(Modifier.width(12.dp))
                    Column {
                        Text(paired.name, fontSize = 19.sp, fontWeight = FontWeight.Bold, color = cs.onSurface)
                        Text("${paired.ip}:${paired.port}", fontSize = 12.sp, fontFamily = FontFamily.Monospace, color = cs.onSurfaceVariant)
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    IconButton(onClick = onRefreshStatus, modifier = Modifier.size(32.dp)) {
                        Icon(Icons.Rounded.Refresh, contentDescription = "Refresh connection status", tint = cs.primary, modifier = Modifier.size(20.dp))
                    }
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(99.dp))
                            .background(if (connected) successBg else cs.surfaceContainerHigh)
                            .padding(horizontal = 10.dp, vertical = 4.dp)
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.size(7.dp).clip(CircleShape).background(if (connected) successColor else LiteLinkColors.AccentAmber))
                            Spacer(Modifier.width(5.dp))
                            Text(if (connected) "Online" else "Offline", fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold, color = if (connected) successColor else cs.onSurfaceVariant)
                        }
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
                FilledTonalButton(onClick = onReconnect, shape = RoundedCornerShape(12.dp), modifier = Modifier.fillMaxWidth()) {
                    Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("Reconnect Now")
                }
            }
        }
    }

    // Phone Battery & Charging Speed Card (shows Fast vs Normal charging + Watts + Temp!)
    if (phoneBattery.percent >= 0) {
        val isFast = phoneBattery.isCharging && phoneBattery.chargingSpeed == "fast"
        val badgeText = when {
            isFast -> "⚡ Fast Charging${phoneBattery.watts?.let { " • %.1fW".format(it) } ?: ""}"
            phoneBattery.isCharging -> "Normal Charging${phoneBattery.watts?.let { " • %.1fW".format(it) } ?: ""}"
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
                            modifier = Modifier.size(20.dp)
                        )
                        Spacer(Modifier.width(6.dp))
                        Text("Phone Battery • ${phoneBattery.percent}%", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = cs.onSurface)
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
                    modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(99.dp))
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

    activeTransfer?.let { TransferProgressCard(it) }

    // Quick Action prominent Clipboard button + 2x2 grid
    Button(
        onClick = onPushClipboard,
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier.fillMaxWidth().height(48.dp)
    ) {
        Icon(Icons.Rounded.ContentPasteGo, contentDescription = null, modifier = Modifier.size(19.dp))
        Spacer(Modifier.width(8.dp))
        Text("Send Clipboard to PC", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp)
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        ActionTile(Modifier.weight(1f), Icons.Rounded.UploadFile, "Send File", "Stream to PC", onSendFile)
        ActionTile(Modifier.weight(1f), Icons.Rounded.RingVolume, "Ring PC", "Find your laptop", onRingPc)
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        ActionTile(
            Modifier.weight(1f),
            Icons.Rounded.NotificationsActive,
            "Alerts Mirror",
            if (notifGranted) "Enabled" else "Tap to enable",
            onOpenNotifSettings
        )
        ActionTile(
            Modifier.weight(1f),
            Icons.Rounded.Refresh,
            "Reconnect",
            if (connected) "Connected" else "Retry sync",
            onReconnect
        )
    }

    // PC Media Remote Card
    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(20.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Rounded.MusicNote, contentDescription = null, tint = cs.primary, modifier = Modifier.size(20.dp))
                Spacer(Modifier.width(8.dp))
                Text("PC Media Remote", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onSurface)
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
                    onClick = { onPcMedia("play_pause") },
                    modifier = Modifier.size(52.dp)
                ) {
                    Icon(Icons.Rounded.PlayArrow, contentDescription = "Play / Pause", modifier = Modifier.size(28.dp))
                }
                FilledTonalIconButton(onClick = { onPcMedia("next") }) {
                    Icon(Icons.Rounded.SkipNext, contentDescription = "Next")
                }
            }
            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedButton(onClick = { onPcMedia("vol_down") }, shape = RoundedCornerShape(10.dp)) {
                    Icon(Icons.Rounded.VolumeDown, contentDescription = "Volume Down", modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Vol-")
                }
                OutlinedButton(onClick = { onPcMedia("mute") }, shape = RoundedCornerShape(10.dp)) {
                    Icon(Icons.Rounded.VolumeOff, contentDescription = "Mute", modifier = Modifier.size(18.dp))
                }
                OutlinedButton(onClick = { onPcMedia("vol_up") }, shape = RoundedCornerShape(10.dp)) {
                    Icon(Icons.Rounded.VolumeUp, contentDescription = "Volume Up", modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Vol+")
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
                Text("Recent Activity", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = cs.onSurface)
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

@Composable
private fun ConnectTab(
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
    laptopPin: String,
    successColor: Color,
    successBg: Color,
    onManualIpChange: (String) -> Unit,
    onManualPortChange: (String) -> Unit,
    onLaptopPinChange: (String) -> Unit,
    onPairWithPin: (String, Int) -> Unit,
    onScanQr: () -> Unit,
    onSearchDevices: () -> Unit,
    onCancelPair: () -> Unit,
    onPairPc: (DiscoveredPc) -> Unit,
    onBluetoothDeviceTap: (PairedBluetoothItem) -> Unit,
    onManualConnect: () -> Unit
) {
    val cs = MaterialTheme.colorScheme

    if (paired != null) {
        Card(
            colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Row(
                Modifier.padding(14.dp).fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                    Icon(Icons.Rounded.Computer, contentDescription = null, tint = cs.primary)
                    Spacer(Modifier.width(12.dp))
                    Column {
                        Text("Paired: ${paired.name}", color = cs.onSurface, fontWeight = FontWeight.SemiBold)
                        Text("${paired.ip}:${paired.port}", color = cs.onSurfaceVariant, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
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
        }
    }

    // Hero QR Scanner CTA
    Button(
        onClick = onScanQr,
        shape = RoundedCornerShape(16.dp),
        modifier = Modifier.fillMaxWidth().height(54.dp)
    ) {
        Icon(Icons.Rounded.QrCodeScanner, contentDescription = null, modifier = Modifier.size(22.dp))
        Spacer(Modifier.width(10.dp))
        Text("Scan PC QR Code", fontSize = 15.5.sp, fontWeight = FontWeight.SemiBold)
    }

    // Active Wi-Fi + Bluetooth Search button
    FilledTonalButton(
        onClick = onSearchDevices,
        enabled = !isScanning,
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier.fillMaxWidth().height(48.dp)
    ) {
        if (isScanning) {
            CircularProgressIndicator(modifier = Modifier.size(18.dp), strokeWidth = 2.dp)
            Spacer(Modifier.width(10.dp))
            Text("Searching Wi-Fi & Bluetooth…")
        } else {
            Icon(Icons.Rounded.Search, contentDescription = null, modifier = Modifier.size(20.dp))
            Spacer(Modifier.width(8.dp))
            Text("Search Devices")
        }
    }

    Text(scanStatus, fontSize = 12.5.sp, color = cs.onSurfaceVariant, modifier = Modifier.padding(horizontal = 4.dp))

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
                    Text(pendingCode, color = cs.onSecondaryContainer, fontSize = 36.sp, fontWeight = FontWeight.Bold, letterSpacing = 4.sp)
                }
                if (pairMessage.isNotBlank()) {
                    Text(pairMessage, color = cs.onSecondaryContainer, fontSize = 12.5.sp)
                }
                OutlinedButton(onClick = onCancelPair, shape = RoundedCornerShape(10.dp)) {
                    Text("Cancel")
                }
            }
        }
    }

    Text("Nearby PCs on Wi-Fi", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onBackground)
    if (discovered.isEmpty()) {
        Card(
            colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
            shape = RoundedCornerShape(16.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Text(
                "No PCs found yet. Tap Search Devices, or use Scan PC QR Code above for instant pairing.",
                color = cs.onSurfaceVariant,
                fontSize = 13.sp,
                modifier = Modifier.padding(16.dp)
            )
        }
    } else {
        discovered.forEach { pc ->
            Card(
                colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    Modifier.padding(14.dp).fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Rounded.Computer, contentDescription = null, tint = cs.primary)
                        Spacer(Modifier.width(12.dp))
                        Column {
                            Text(pc.name, color = cs.onSurface, fontWeight = FontWeight.SemiBold)
                            Text("${pc.ip}:${pc.port}", color = cs.onSurfaceVariant, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
                        }
                    }
                    Button(
                        onClick = { onPairPc(pc) },
                        enabled = !isPairing,
                        shape = RoundedCornerShape(10.dp)
                    ) {
                        Text(if (isPairing) "Pairing…" else "Pair")
                    }
                }
            }
        }
    }

    Text("Paired Bluetooth Devices", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onBackground)
    Text(
        "Shown for reference only — LiteLink syncs over local Wi-Fi.",
        color = cs.onSurfaceVariant,
        fontSize = 11.5.sp
    )
    if (btDevices.isEmpty()) {
        Text("Grant Bluetooth permission or pair your PC in Android Bluetooth settings.", color = cs.onSurfaceVariant, fontSize = 12.5.sp)
    } else {
        btDevices.forEach { dev ->
            Card(
                colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth().clickable { onBluetoothDeviceTap(dev) }
            ) {
                Row(Modifier.padding(14.dp).fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Icon(
                        if (dev.isComputer) Icons.Rounded.Laptop else Icons.Rounded.Bluetooth,
                        contentDescription = null,
                        tint = if (dev.isComputer) cs.primary else cs.onSurfaceVariant
                    )
                    Spacer(Modifier.width(12.dp))
                    Column {
                        Text(dev.name, color = cs.onSurface, fontWeight = FontWeight.Medium)
                        Text(dev.address, color = cs.onSurfaceVariant, fontSize = 11.5.sp, fontFamily = FontFamily.Monospace)
                    }
                }
            }
        }
    }

    // Enter Laptop's 6-Digit PIN Card (calls POST /api/pair/pin)
    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text("Enter Laptop's 6-Digit PIN", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = cs.onSurface)
            Text(
                "Type the 6-digit Pair PIN shown in LiteLink on your laptop, plus your PC IP below (auto-filled from nearby PCs if found).",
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
                    placeholder = { Text(discovered.firstOrNull()?.ip ?: "192.168.31.75") },
                    singleLine = true,
                    modifier = Modifier.weight(1.7f)
                )
                OutlinedTextField(
                    value = manualPort,
                    onValueChange = { value -> onManualPortChange(value.filter { it.isDigit() }.take(5)) },
                    placeholder = { Text("47890") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.weight(1f)
                )
            }
            Button(
                onClick = {
                    onPairWithPin(
                        manualIp.ifBlank { discovered.firstOrNull()?.ip.orEmpty() },
                        manualPort.toIntOrNull() ?: discovered.firstOrNull()?.port ?: 47890
                    )
                },
                enabled = !isPairing && laptopPin.length == 6,
                shape = RoundedCornerShape(12.dp),
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(if (isPairing) "Verifying…" else "Pair with Laptop PIN")
            }
            TextButton(
                onClick = onManualConnect,
                enabled = !isPairing,
                modifier = Modifier.fillMaxWidth()
            ) {
                Text("Or request code from PC instead")
            }
            Text(
                "Same Wi-Fi • On Windows, set Wi-Fi profile to Private so port 47890 is reachable.",
                fontSize = 11.5.sp,
                color = cs.onSurfaceVariant
            )
        }
    }
}

@Composable
private fun FilesTab(
    paired: PairedPc?,
    activeTransfer: TransferProgress?,
    clipboardHistory: List<ClipboardItem>,
    onPickFile: () -> Unit,
    onPushClipboard: () -> Unit,
    onGoConnect: () -> Unit,
    onCopyClip: (String) -> Unit,
    onClearClip: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    activeTransfer?.let { TransferProgressCard(it) }
    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(20.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Icon(Icons.Rounded.CloudUpload, contentDescription = null, tint = cs.primary, modifier = Modifier.size(32.dp))
            Text("Send Files to PC", fontSize = 18.sp, fontWeight = FontWeight.Bold, color = cs.onSurface)
            Text(
                "Files stream directly over Wi-Fi with minimal memory usage. Incoming files from your PC save automatically to Downloads/LiteLink.",
                fontSize = 13.sp,
                color = cs.onSurfaceVariant
            )
            if (paired != null) {
                Button(onClick = onPickFile, shape = RoundedCornerShape(12.dp), modifier = Modifier.fillMaxWidth().height(48.dp)) {
                    Icon(Icons.Rounded.UploadFile, contentDescription = null)
                    Spacer(Modifier.width(8.dp))
                    Text("Pick & Send to ${paired.name}")
                }
            } else {
                FilledTonalButton(onClick = onGoConnect, shape = RoundedCornerShape(12.dp), modifier = Modifier.fillMaxWidth()) {
                    Text("Connect a PC First")
                }
            }
        }
    }

    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
        Text("Clipboard History", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onBackground)
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            if (paired != null) {
                TextButton(onClick = onPushClipboard) { Text("Send Clipboard") }
            }
            if (clipboardHistory.isNotEmpty()) {
                TextButton(onClick = onClearClip) { Text("Clear") }
            }
        }
    }
    if (clipboardHistory.isEmpty()) {
        Card(colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer), shape = RoundedCornerShape(16.dp), modifier = Modifier.fillMaxWidth()) {
            Text("Synced clipboard items between your phone and PC will appear here.", color = cs.onSurfaceVariant, fontSize = 13.sp, modifier = Modifier.padding(16.dp))
        }
    } else {
        clipboardHistory.forEach { item ->
            Card(colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer), shape = RoundedCornerShape(14.dp), modifier = Modifier.fillMaxWidth()) {
                Row(Modifier.padding(14.dp).fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                    Column(Modifier.weight(1f)) {
                        Text(item.source, fontSize = 11.sp, color = cs.primary, fontWeight = FontWeight.SemiBold)
                        Text(item.text.take(160), fontSize = 13.sp, color = cs.onSurface)
                    }
                    TextButton(onClick = { onCopyClip(item.text) }) { Text("Copy") }
                }
            }
        }
    }
}

@Composable
private fun SettingsTab(
    themeMode: String,
    keepBg: Boolean,
    deviceName: String,
    notifGranted: Boolean,
    batteryUnrestricted: Boolean,
    hasPairedPc: Boolean,
    updateState: AndroidUpdateState,
    mirroredNotifs: List<MirroredNotifItem>,
    onSelectTheme: (String) -> Unit,
    onToggleKeepBg: (Boolean) -> Unit,
    onSendTestNotif: () -> Unit,
    onOpenNotifSettings: () -> Unit,
    onOpenAppDetails: () -> Unit,
    onRequestBatteryOptimization: () -> Unit,
    onRequestPerms: () -> Unit,
    onCheckUpdate: () -> Unit,
    onOpenUrl: (String) -> Unit,
    onUnpair: () -> Unit
) {
    val cs = MaterialTheme.colorScheme
    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text("Appearance & Theme", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
            Row(
                modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                LITELINK_THEMES.forEach { opt ->
                    val selected = themeMode == opt.id
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        modifier = Modifier
                            .clip(RoundedCornerShape(12.dp))
                            .background(if (selected) cs.primaryContainer else cs.surfaceContainerHigh)
                            .border(
                                width = if (selected) 2.dp else 1.dp,
                                color = if (selected) cs.primary else cs.outlineVariant,
                                shape = RoundedCornerShape(12.dp)
                            )
                            .clickable { onSelectTheme(opt.id) }
                            .padding(horizontal = 12.dp, vertical = 10.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(28.dp)
                                .clip(CircleShape)
                                .background(opt.swatchBg)
                                .border(3.dp, opt.swatchAccent, CircleShape)
                        )
                        Spacer(Modifier.height(6.dp))
                        Text(
                            opt.label.split(" ").first(),
                            fontSize = 11.5.sp,
                            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                            color = if (selected) cs.onPrimaryContainer else cs.onSurface
                        )
                    }
                }
            }
            HorizontalDivider(color = cs.outlineVariant)
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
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
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                    Column(Modifier.weight(1f)) {
                        Text("Notification Access", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
                        Text(if (notifGranted) "Mirroring active" else "Required to mirror alerts to PC", fontSize = 12.sp, color = cs.onSurfaceVariant)
                    }
                    FilledTonalButton(onClick = onOpenNotifSettings) {
                        Text(if (notifGranted) "Manage" else "Enable")
                    }
                }
                if (hasPairedPc) {
                    OutlinedButton(onClick = onSendTestNotif, shape = RoundedCornerShape(10.dp)) {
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
            HorizontalDivider(color = cs.outlineVariant)
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                Column {
                    Text("Device Name", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
                    Text(deviceName, fontSize = 12.sp, color = cs.onSurfaceVariant)
                }
                TextButton(onClick = onRequestPerms) { Text("Permissions") }
            }
            if (hasPairedPc) {
                HorizontalDivider(color = cs.outlineVariant)
                TextButton(onClick = onUnpair, modifier = Modifier.fillMaxWidth()) {
                    Icon(Icons.Rounded.LinkOff, contentDescription = null, tint = cs.error)
                    Spacer(Modifier.width(8.dp))
                    Text("Unpair PC", color = cs.error)
                }
            }
        }
    }

    // Battery Optimization Exemption Card (keeps sync alive when screen is off)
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
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text("Background Sync Reliability", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onSurface)
                Text(
                    if (batteryUnrestricted) "Battery optimization disabled — stays connected with screen off."
                    else "Allow unrestricted battery usage so Android doesn't disconnect LiteLink when the screen turns off.",
                    fontSize = 12.sp,
                    color = cs.onSurfaceVariant
                )
            }
            Spacer(Modifier.width(10.dp))
            if (batteryUnrestricted) {
                Icon(Icons.Rounded.CheckCircle, contentDescription = "Unrestricted", tint = cs.primary)
            } else {
                FilledTonalButton(onClick = onRequestBatteryOptimization, shape = RoundedCornerShape(10.dp)) {
                    Text("Allow")
                }
            }
        }
    }

    // InkMD-style Software Updates Card
    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                Text("Software Updates", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onSurface)
                Text("v${BuildConfig.VERSION_NAME}", fontSize = 12.sp, color = cs.primary, fontWeight = FontWeight.SemiBold)
            }
            when (updateState) {
                AndroidUpdateState.Idle -> {
                    Text("Checks GitHub Releases for newer signed LiteLink APKs.", fontSize = 12.sp, color = cs.onSurfaceVariant)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(onClick = onCheckUpdate, shape = RoundedCornerShape(10.dp)) { Text("Check for Updates") }
                        OutlinedButton(onClick = { onOpenUrl(GitHubUpdater.RELEASES_URL) }, shape = RoundedCornerShape(10.dp)) { Text("Releases") }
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
                    OutlinedButton(onClick = onCheckUpdate, shape = RoundedCornerShape(10.dp)) { Text("Check Again") }
                }
                is AndroidUpdateState.Available -> {
                    Text("New version available: v${updateState.version}", fontWeight = FontWeight.SemiBold, color = LiteLinkColors.AccentAmber)
                    if (updateState.notes.isNotBlank()) Text(updateState.notes, fontSize = 12.sp, color = cs.onSurfaceVariant)
                    Button(onClick = { onOpenUrl(updateState.pageUrl) }, shape = RoundedCornerShape(10.dp)) { Text("Download v${updateState.version}") }
                }
                is AndroidUpdateState.Error -> {
                    Text(updateState.message, fontSize = 12.sp, color = cs.error)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = onCheckUpdate, shape = RoundedCornerShape(10.dp)) { Text("Retry") }
                        Button(onClick = { onOpenUrl(GitHubUpdater.RELEASES_URL) }, shape = RoundedCornerShape(10.dp)) { Text("Releases") }
                    }
                }
            }
        }
    }

    if (mirroredNotifs.isNotEmpty()) {
        Card(
            colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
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
