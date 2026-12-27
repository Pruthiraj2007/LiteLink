package dev.litelink.android

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.provider.Settings
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okio.BufferedSink
import okio.source
import org.json.JSONObject
import java.net.URLEncoder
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
            var darkTheme by remember { mutableStateOf(Prefs.isDarkTheme(this)) }
            var currentTab by remember { mutableStateOf(if (Prefs.loadPairedPc(this) != null) AppTab.Home else AppTab.Connect) }
            var paired by remember { mutableStateOf(Prefs.loadPairedPc(this)) }
            var pendingCode by remember { mutableStateOf<String?>(null) }
            var pairMessage by remember { mutableStateOf("") }
            var manualIp by remember { mutableStateOf("") }
            var manualPort by remember { mutableStateOf("47890") }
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
            var updateState by remember { mutableStateOf<AndroidUpdateState>(AndroidUpdateState.Idle) }

            val http = remember {
                OkHttpClient.Builder()
                    .connectTimeout(6, TimeUnit.SECONDS)
                    .readTimeout(10, TimeUnit.SECONDS)
                    .build()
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
                        paired = newPc
                        pendingCode = null
                        statusBanner = null
                        LiteLinkService.start(this@MainActivity)
                        LiteLinkService.activeInstance?.reconnectNow()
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

            // Native file picker to send files to PC
            val filePicker = rememberLauncherForActivityResult(
                ActivityResultContracts.OpenDocument()
            ) { uri ->
                val pc = paired
                if (uri != null && pc != null) {
                    scope.launch {
                        val name = resolveFileName(uri) ?: "file"
                        statusBanner = "Sending $name…"
                        val ok = uploadFile(http, pc, uri, name)
                        statusBanner = if (ok) "Sent $name to ${pc.name}!" else "Failed to send $name"
                        if (ok) LiteLinkService.logEvent("Sent file: $name")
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
                    if (ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.BLUETOOTH_SCAN) != PackageManager.PERMISSION_GRANTED) {
                        needed.add(Manifest.permission.BLUETOOTH_SCAN)
                    }
                }
                if (needed.isNotEmpty()) permsLauncher.launch(needed.toTypedArray())
                DiscoveryClient.refreshBluetooth(this@MainActivity)
                DiscoveryClient.listenLoop(this@MainActivity)
            }

            LiteLinkTheme(darkTheme = darkTheme) {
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
                                        .clip(RoundedCornerShape(11.dp))
                                        .background(cs.primary),
                                    contentAlignment = Alignment.Center
                                ) {
                                    Icon(
                                        Icons.Rounded.Sync,
                                        contentDescription = null,
                                        tint = cs.onPrimary,
                                        modifier = Modifier.size(20.dp)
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
                                darkTheme = !darkTheme
                                Prefs.setDarkTheme(this@MainActivity, darkTheme)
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
                                notifGranted = LiteLinkService.hasNotificationAccess(this@MainActivity),
                                successColor = successColor,
                                successBg = successBg,
                                onGoConnect = { currentTab = AppTab.Connect },
                                onReconnect = { LiteLinkService.activeInstance?.reconnectNow() },
                                onRingPc = {
                                    LiteLinkService.activeInstance?.ringPc()
                                    statusBanner = "Ringing ${paired?.name ?: "PC"}…"
                                },
                                onPcMedia = { action ->
                                    LiteLinkService.activeInstance?.sendPcMediaCommand(action)
                                },
                                onPushClipboard = {
                                    val ok = LiteLinkService.activeInstance?.pushClipboardNow() == true
                                    statusBanner = if (ok) "Clipboard pushed to PC!" else "Copy text first (or connect to PC)"
                                },
                                onSendFile = { filePicker.launch(arrayOf("*/*")) },
                                onOpenNotifSettings = {
                                    startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
                                }
                            )

                            AppTab.Connect -> ConnectTab(
                                isScanning = isScanning,
                                scanStatus = scanStatus,
                                discovered = discovered,
                                btDevices = btDevices,
                                pendingCode = pendingCode,
                                pairMessage = pairMessage,
                                manualIp = manualIp,
                                manualPort = manualPort,
                                onManualIpChange = { manualIp = it },
                                onManualPortChange = { manualPort = it },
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
                                onPairPc = { pc ->
                                    scope.launch {
                                        requestPair(
                                            http = http,
                                            pc = pc,
                                            onCode = { code ->
                                                pendingCode = code
                                                pairMessage = "Approve this code on ${pc.name}"
                                            },
                                            onApproved = { newPaired ->
                                                Prefs.savePairedPc(this@MainActivity, newPaired)
                                                paired = newPaired
                                                pendingCode = null
                                                LiteLinkService.start(this@MainActivity)
                                                LiteLinkService.activeInstance?.reconnectNow()
                                                currentTab = AppTab.Home
                                            },
                                            onError = { msg -> statusBanner = msg }
                                        )
                                    }
                                },
                                onManualConnect = {
                                    val ip = manualIp.trim()
                                    val port = manualPort.toIntOrNull() ?: 47890
                                    if (ip.isEmpty()) {
                                        statusBanner = "Enter your PC's IP address (shown in LiteLink on Windows)."
                                    } else {
                                        scope.launch {
                                            statusBanner = "Checking $ip:$port…"
                                            val found = DiscoveryClient.probePc(ip, port)
                                            if (found == null) {
                                                statusBanner = "Could not reach $ip:$port. Check same Wi-Fi and switch PC Wi-Fi to Private."
                                            } else {
                                                statusBanner = null
                                                requestPair(
                                                    http = http,
                                                    pc = found,
                                                    onCode = { code ->
                                                        pendingCode = code
                                                        pairMessage = "Approve this code on ${found.name}"
                                                    },
                                                    onApproved = { newPaired ->
                                                        Prefs.savePairedPc(this@MainActivity, newPaired)
                                                        paired = newPaired
                                                        pendingCode = null
                                                        LiteLinkService.start(this@MainActivity)
                                                        LiteLinkService.activeInstance?.reconnectNow()
                                                        currentTab = AppTab.Home
                                                    },
                                                    onError = { msg -> statusBanner = msg }
                                                )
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
                                onGoConnect = { currentTab = AppTab.Connect },
                                onCopyClip = { text ->
                                    val cm = getSystemService(android.content.ClipboardManager::class.java)
                                    cm?.setPrimaryClip(android.content.ClipData.newPlainText("LiteLink", text))
                                    statusBanner = "Copied to clipboard!"
                                },
                                onClearClip = { LiteLinkService.clearClipboardHistory() }
                            )

                            AppTab.Settings -> SettingsTab(
                                darkTheme = darkTheme,
                                deviceName = Prefs.deviceName(this@MainActivity),
                                notifGranted = LiteLinkService.hasNotificationAccess(this@MainActivity),
                                hasPairedPc = paired != null,
                                updateState = updateState,
                                mirroredNotifs = mirroredNotifs,
                                onToggleTheme = {
                                    darkTheme = !darkTheme
                                    Prefs.setDarkTheme(this@MainActivity, darkTheme)
                                },
                                onOpenNotifSettings = {
                                    startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
                                },
                                onRequestPerms = {
                                    val req = mutableListOf<String>()
                                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) req.add(Manifest.permission.POST_NOTIFICATIONS)
                                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                                        req.add(Manifest.permission.BLUETOOTH_CONNECT)
                                        req.add(Manifest.permission.BLUETOOTH_SCAN)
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
                                    startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                                },
                                onUnpair = {
                                    Prefs.clearPairedPc(this@MainActivity)
                                    paired = null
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
            val ip = uri.getQueryParameter("ip") ?: error("QR missing PC IP")
            val port = uri.getQueryParameter("port")?.toIntOrNull() ?: 47890
            val qrToken = uri.getQueryParameter("token") ?: error("QR missing pairing token")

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

            http.newCall(req).execute().use { r ->
                val text = r.body?.string().orEmpty()
                val json = runCatching { JSONObject(text) }.getOrNull()
                if (!r.isSuccessful || json == null || !json.optBoolean("ok")) {
                    error(json?.optString("error")?.ifBlank { null } ?: "Could not pair with $ip:$port (HTTP ${r.code})")
                }
                PairedPc(
                    deviceId = json.optString("pc_device_id"),
                    name = json.optString("pc_name", "Windows PC"),
                    ip = ip,
                    port = port,
                    token = json.optString("token")
                )
            }
        }
    }

    private suspend fun requestPair(
        http: OkHttpClient,
        pc: DiscoveredPc,
        onCode: (String) -> Unit,
        onApproved: (PairedPc) -> Unit,
        onError: (String) -> Unit
    ) = withContext(Dispatchers.IO) {
        val payload = JSONObject().apply {
            put("device_id", Prefs.deviceId(this@MainActivity))
            put("device_name", Prefs.deviceName(this@MainActivity))
            put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
            put("platform", "android")
        }.toString()

        val req = Request.Builder()
            .url("http://${pc.ip}:${pc.port}/api/pair/request")
            .post(payload.toRequestBody("application/json".toMediaType()))
            .build()

        val initResp = runCatching {
            http.newCall(req).execute().use { r ->
                if (!r.isSuccessful) null else JSONObject(r.body?.string().orEmpty())
            }
        }.getOrNull() ?: return@withContext withContext(Dispatchers.Main) {
            onError("Could not reach ${pc.name} at ${pc.ip}:${pc.port}")
        }

        val reqId = initResp.optString("request_id")
        val code = initResp.optString("verification_code")
        withContext(Dispatchers.Main) { onCode(code) }

        repeat(90) {
            delay(1000)
            val pollReq = Request.Builder()
                .url("http://${pc.ip}:${pc.port}/api/pair/status/$reqId")
                .build()
            val statusJson = runCatching {
                http.newCall(pollReq).execute().use { r -> JSONObject(r.body?.string().orEmpty()) }
            }.getOrNull() ?: return@repeat

            when (statusJson.optString("status")) {
                "approved" -> {
                    val p = PairedPc(
                        deviceId = statusJson.optString("pc_device_id"),
                        name = statusJson.optString("pc_name", pc.name),
                        ip = pc.ip,
                        port = pc.port,
                        token = statusJson.optString("token")
                    )
                    withContext(Dispatchers.Main) { onApproved(p) }
                    return@withContext
                }
                "rejected" -> {
                    withContext(Dispatchers.Main) { onError("Pairing rejected on ${pc.name}") }
                    return@withContext
                }
            }
        }
    }

    private suspend fun uploadFile(http: OkHttpClient, pc: PairedPc, uri: Uri, name: String): Boolean =
        withContext(Dispatchers.IO) {
            val encoded = URLEncoder.encode(name, "UTF-8")
            val totalSize = contentResolver.openAssetFileDescriptor(uri, "r")?.use { it.length } ?: -1L
            val body = object : RequestBody() {
                override fun contentType() = "application/octet-stream".toMediaType()
                override fun contentLength() = totalSize
                override fun writeTo(sink: BufferedSink) {
                    val buf = ByteArray(64 * 1024)
                    var sent = 0L
                    var lastReport = 0L
                    LiteLinkService.setTransfer(TransferProgress(name, "Uploading", 0L, totalSize))
                    contentResolver.openInputStream(uri)?.use { input ->
                        while (true) {
                            val n = input.read(buf)
                            if (n <= 0) break
                            sink.write(buf, 0, n)
                            sent += n
                            val now = System.currentTimeMillis()
                            if (now - lastReport > 120 || (totalSize > 0 && sent >= totalSize)) {
                                LiteLinkService.setTransfer(TransferProgress(name, "Uploading", sent, totalSize))
                                lastReport = now
                            }
                        }
                    }
                }
            }
            val req = Request.Builder()
                .url("http://${pc.ip}:${pc.port}/api/upload?name=$encoded")
                .header("X-LiteLink-Token", pc.token)
                .put(body)
                .build()
            val ok = runCatching { http.newCall(req).execute().use { it.isSuccessful } }.getOrDefault(false)
            LiteLinkService.setTransfer(null)
            ok
        }

    private fun resolveFileName(uri: Uri): String? =
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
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
                    "Scan the QR code in LiteLink on Windows, or search for your PC on Wi-Fi.",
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

    // Quick Action 2x2 grid
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        ActionTile(Modifier.weight(1f), Icons.Rounded.ContentPasteGo, "Push Clipboard", "Send copied text", onPushClipboard)
        ActionTile(Modifier.weight(1f), Icons.Rounded.UploadFile, "Send File", "Stream to PC", onSendFile)
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        ActionTile(
            Modifier.weight(1f),
            Icons.Rounded.NotificationsActive,
            "Alerts Mirror",
            if (notifGranted) "Enabled" else "Tap to enable",
            onOpenNotifSettings
        )
        ActionTile(Modifier.weight(1f), Icons.Rounded.RingVolume, "Ring PC", "Find your laptop", onRingPc)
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
    isScanning: Boolean,
    scanStatus: String,
    discovered: List<DiscoveredPc>,
    btDevices: List<PairedBluetoothItem>,
    pendingCode: String?,
    pairMessage: String,
    manualIp: String,
    manualPort: String,
    onManualIpChange: (String) -> Unit,
    onManualPortChange: (String) -> Unit,
    onScanQr: () -> Unit,
    onSearchDevices: () -> Unit,
    onPairPc: (DiscoveredPc) -> Unit,
    onManualConnect: () -> Unit
) {
    val cs = MaterialTheme.colorScheme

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

    if (pendingCode != null) {
        Card(
            colors = CardDefaults.cardColors(containerColor = cs.secondaryContainer),
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(Modifier.padding(18.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Text("Confirm code on your PC", color = cs.onSecondaryContainer, fontWeight = FontWeight.SemiBold)
                Text(pendingCode, color = cs.onSecondaryContainer, fontSize = 36.sp, fontWeight = FontWeight.Bold, letterSpacing = 4.sp)
                Text(pairMessage, color = cs.onSecondaryContainer, fontSize = 12.5.sp)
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
                    Button(onClick = { onPairPc(pc) }, shape = RoundedCornerShape(10.dp)) {
                        Text("Pair")
                    }
                }
            }
        }
    }

    Text("Paired Bluetooth Devices", fontWeight = FontWeight.SemiBold, fontSize = 15.sp, color = cs.onBackground)
    if (btDevices.isEmpty()) {
        Text("Grant Bluetooth permission or pair your PC in Android Bluetooth settings.", color = cs.onSurfaceVariant, fontSize = 12.5.sp)
    } else {
        btDevices.forEach { dev ->
            Card(
                colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth()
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

    // Manual IP connect card
    Card(
        colors = CardDefaults.cardColors(containerColor = cs.surfaceContainer),
        shape = RoundedCornerShape(18.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text("Enter PC IP Manually", fontWeight = FontWeight.SemiBold, fontSize = 14.5.sp, color = cs.onSurface)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = manualIp,
                    onValueChange = onManualIpChange,
                    placeholder = { Text("192.168.31.75") },
                    singleLine = true,
                    modifier = Modifier.weight(1.7f)
                )
                OutlinedTextField(
                    value = manualPort,
                    onValueChange = onManualPortChange,
                    placeholder = { Text("47890") },
                    singleLine = true,
                    modifier = Modifier.weight(1f)
                )
            }
            Button(onClick = onManualConnect, shape = RoundedCornerShape(12.dp), modifier = Modifier.fillMaxWidth()) {
                Text("Connect")
            }
            Text(
                "Same Wi-Fi • Set PC network profile to Private in Windows Settings",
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
        if (clipboardHistory.isNotEmpty()) {
            TextButton(onClick = onClearClip) { Text("Clear") }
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
    darkTheme: Boolean,
    deviceName: String,
    notifGranted: Boolean,
    hasPairedPc: Boolean,
    updateState: AndroidUpdateState,
    mirroredNotifs: List<MirroredNotifItem>,
    onToggleTheme: () -> Unit,
    onOpenNotifSettings: () -> Unit,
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
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                Column {
                    Text("Dark Theme", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
                    Text(if (darkTheme) "Using Dark palette" else "Using Light palette", fontSize = 12.sp, color = cs.onSurfaceVariant)
                }
                Switch(checked = darkTheme, onCheckedChange = { onToggleTheme() })
            }
            HorizontalDivider(color = cs.outlineVariant)
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
                Column {
                    Text("Notification Access", fontWeight = FontWeight.SemiBold, color = cs.onSurface)
                    Text(if (notifGranted) "Mirroring active" else "Required to mirror alerts to PC", fontSize = 12.sp, color = cs.onSurfaceVariant)
                }
                FilledTonalButton(onClick = onOpenNotifSettings) {
                    Text(if (notifGranted) "Manage" else "Enable")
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
                    OutlinedButton(onClick = onCheckUpdate, shape = RoundedCornerShape(10.dp)) { Text("Retry") }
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
