package dev.litelink.android

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.OpenableColumns
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowBack
import androidx.compose.material.icons.rounded.DarkMode
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.LightMode
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import dev.litelink.android.core.AppInfo
import dev.litelink.android.core.LiteLinkLogo
import dev.litelink.android.core.QrPairHelper
import dev.litelink.android.ui.about.AboutScreen
import dev.litelink.android.ui.connect.ConnectScreen
import dev.litelink.android.ui.files.FilesScreen
import dev.litelink.android.ui.home.HomeScreen
import dev.litelink.android.ui.onboarding.SplashScreen
import dev.litelink.android.ui.onboarding.WelcomeWizard
import dev.litelink.android.ui.settings.SettingsScreen
import kotlinx.coroutines.launch
import okhttp3.OkHttpClient
import java.util.concurrent.TimeUnit

private enum class AppTab(val label: String, val icon: ImageVector) {
    Home("Home", Icons.Rounded.Home),
    Connect("Connect", Icons.Rounded.QrCodeScanner),
    Files("Files", Icons.Rounded.FolderOpen),
    Settings("Settings", Icons.Rounded.Settings)
}

class MainActivity : ComponentActivity() {
    private val pendingNavAction = mutableStateOf<String?>(null)

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        intent.getStringExtra(LiteLinkService.EXTRA_OPEN_ACTION)?.let {
            pendingNavAction.value = it
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        installSplashScreen()
        super.onCreate(savedInstanceState)
        LiteLinkService.start(this)
        intent?.getStringExtra(LiteLinkService.EXTRA_OPEN_ACTION)?.let {
            pendingNavAction.value = it
        }

        setContent {
            var themeMode by remember { mutableStateOf(Prefs.themeMode(this)) }
            var batteryStyle by remember { mutableStateOf(Prefs.batteryStyle(this)) }
            val darkTheme = !isLightTheme(themeMode)
            var keepBg by remember { mutableStateOf(Prefs.keepRunningInBackground(this)) }
            var notifMediaControls by remember { mutableStateOf(Prefs.notifMediaControls(this)) }
            var deviceName by remember { mutableStateOf(Prefs.deviceName(this)) }
            var hasCustomName by remember { mutableStateOf(Prefs.hasCustomDeviceName(this)) }

            var showSplash by remember { mutableStateOf(true) }
            var showWelcome by remember { mutableStateOf(!Prefs.hasCompletedOnboarding(this)) }
            var showAbout by remember { mutableStateOf(false) }
            var currentTab by remember {
                mutableStateOf(if (Prefs.loadPairedPc(this) != null) AppTab.Home else AppTab.Connect)
            }

            val servicePaired by LiteLinkService.pairedPc.collectAsState()
            val servicePairedInitialized by LiteLinkService.pairedPcInitialized.collectAsState()
            var localPaired by remember { mutableStateOf(Prefs.loadPairedPc(this)) }
            val paired = if (servicePairedInitialized) servicePaired else localPaired
            LaunchedEffect(servicePairedInitialized, servicePaired) {
                if (servicePairedInitialized) localPaired = servicePaired
            }

            var manualIp by remember { mutableStateOf("") }
            var manualPort by remember { mutableStateOf("") }
            var manualIpError by remember { mutableStateOf<String?>(null) }
            var laptopPin by remember { mutableStateOf("") }
            var updateState by remember { mutableStateOf<AndroidUpdateState>(AndroidUpdateState.Idle) }

            val scope = rememberCoroutineScope()
            val snackbarHostState = remember { SnackbarHostState() }
            val showMessage: (String) -> Unit = { msg ->
                scope.launch {
                    snackbarHostState.currentSnackbarData?.dismiss()
                    snackbarHostState.showSnackbar(msg)
                }
            }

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
            val pcMedia by LiteLinkService.pcMedia.collectAsState()
            val clipboardHistory by LiteLinkService.clipboardHistory.collectAsState()
            val mirroredNotifs by LiteLinkService.mirroredNotifs.collectAsState()
            val pendingCode by LiteLinkService.pendingPairCode.collectAsState()
            val pairMessage by LiteLinkService.pairMessage.collectAsState()
            val isPairing by LiteLinkService.isPairing.collectAsState()

            var notifGranted by remember { mutableStateOf(LiteLinkService.hasNotificationAccess(this)) }
            var batteryUnrestricted by remember { mutableStateOf(isBatteryOptimizationIgnored()) }
            var missingRuntimePerms by remember { mutableStateOf(missingRuntimePermissions()) }
            val lifecycleOwner = LocalLifecycleOwner.current
            DisposableEffect(lifecycleOwner) {
                val obs = LifecycleEventObserver { _, event ->
                    if (event == Lifecycle.Event.ON_RESUME) {
                        notifGranted = LiteLinkService.hasNotificationAccess(this@MainActivity)
                        if (notifGranted) NotificationMirrorService.rebindIfNeeded(this@MainActivity)
                        batteryUnrestricted = isBatteryOptimizationIgnored()
                        missingRuntimePerms = missingRuntimePermissions()
                        localPaired = Prefs.loadPairedPc(this@MainActivity)
                        deviceName = Prefs.deviceName(this@MainActivity)
                        hasCustomName = Prefs.hasCustomDeviceName(this@MainActivity)
                    }
                }
                lifecycleOwner.lifecycle.addObserver(obs)
                onDispose { lifecycleOwner.lifecycle.removeObserver(obs) }
            }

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
                runCatching { startActivity(intent) }.onFailure { showMessage(fallbackMsg) }
            }

            val saveAndSyncDeviceName: (String) -> Unit = { rawName ->
                if (Prefs.setDeviceName(this@MainActivity, rawName)) {
                    deviceName = Prefs.deviceName(this@MainActivity)
                    hasCustomName = Prefs.hasCustomDeviceName(this@MainActivity)
                    val synced = LiteLinkService.activeInstance?.sendDeviceInfoNow() == true
                    showMessage(
                        if (synced) "Renamed to \"$deviceName\" & synced to PC"
                        else "Renamed to \"$deviceName\""
                    )
                } else {
                    showMessage("Device name cannot be blank")
                }
            }

            val resetAndSyncDeviceName: () -> Unit = {
                Prefs.resetDeviceName(this@MainActivity)
                deviceName = Prefs.deviceName(this@MainActivity)
                hasCustomName = Prefs.hasCustomDeviceName(this@MainActivity)
                val synced = LiteLinkService.activeInstance?.sendDeviceInfoNow() == true
                showMessage(
                    if (synced) "Reset name to $deviceName & synced to PC"
                    else "Reset name to $deviceName"
                )
            }

            val handleQrPairing: (String) -> Unit = { raw ->
                scope.launch {
                    showMessage("Connecting via QR code…")
                    QrPairHelper.pairFromQrUri(this@MainActivity, http, raw)
                        .onSuccess { newPc ->
                            Prefs.savePairedPc(this@MainActivity, newPc)
                            localPaired = newPc
                            LiteLinkService.start(this@MainActivity)
                            LiteLinkService.notifyPairedPcUpdated(newPc)
                            currentTab = AppTab.Home
                            showMessage("Connected to ${newPc.name}!")
                        }
                        .onFailure { err ->
                            showMessage(err.message ?: "Invalid LiteLink QR code")
                        }
                }
            }

            val permsLauncher = rememberLauncherForActivityResult(
                ActivityResultContracts.RequestMultiplePermissions()
            ) {
                missingRuntimePerms = missingRuntimePermissions()
                DiscoveryClient.refreshBluetooth(this)
            }

            val qrLauncher = rememberLauncherForActivityResult(ScanContract()) { result ->
                val raw = result.contents ?: return@rememberLauncherForActivityResult
                handleQrPairing(raw)
            }

            val cameraLauncher = rememberLauncherForActivityResult(
                ActivityResultContracts.RequestPermission()
            ) { granted ->
                missingRuntimePerms = missingRuntimePermissions()
                if (granted) {
                    launchQrScanner(qrLauncher, showMessage)
                } else {
                    showMessage("Camera permission is required to scan the PC QR code.")
                }
            }

            val filePicker = rememberLauncherForActivityResult(
                ActivityResultContracts.OpenDocument()
            ) { uri ->
                val pc = paired
                if (uri != null && pc != null) {
                    scope.launch {
                        val name = resolveFileName(uri) ?: "file"
                        showMessage("Sending $name…")
                        val res = LiteLinkService.uploadFileToPc(this@MainActivity, pc, uri, name)
                        val errMsg = res.exceptionOrNull()?.message.orEmpty()
                        when {
                            res.isSuccess -> showMessage("Sent $name to ${pc.name}!")
                            errMsg.contains("cancelled", ignoreCase = true) ||
                                errMsg.contains("canceled", ignoreCase = true) -> Unit
                            else -> showMessage("Failed to send $name")
                        }
                    }
                }
            }

            val openNotifSettings: () -> Unit = {
                safeStartActivity(
                    Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS),
                    "Could not open Notification Access settings"
                )
            }

            val requestBatteryOpt: () -> Unit = {
                val intent = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS).apply {
                    data = Uri.parse("package:$packageName")
                }
                runCatching { startActivity(intent) }.onFailure {
                    safeStartActivity(
                        Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS),
                        "Open Battery settings manually and set LiteLink to Unrestricted"
                    )
                }
            }

            LaunchedEffect(pendingNavAction.value, showSplash, showWelcome) {
                val action = pendingNavAction.value ?: return@LaunchedEffect
                if (showSplash || showWelcome) return@LaunchedEffect
                pendingNavAction.value = null
                showAbout = false
                when (action) {
                    LiteLinkService.OPEN_HOME -> currentTab = AppTab.Home
                    LiteLinkService.OPEN_CONNECT -> currentTab = AppTab.Connect
                    LiteLinkService.OPEN_FILES -> currentTab = AppTab.Files
                    LiteLinkService.OPEN_SEND_FILE -> {
                        if (paired != null) {
                            currentTab = AppTab.Files
                            filePicker.launch(arrayOf("*/*"))
                        } else {
                            currentTab = AppTab.Connect
                            showMessage("Pair a PC first to send files")
                        }
                    }
                }
            }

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
                if (Build.VERSION.SDK_INT <= Build.VERSION_CODES.P) {
                    if (ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED) {
                        needed.add(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                    }
                }
                if (needed.isNotEmpty()) permsLauncher.launch(needed.toTypedArray())
                DiscoveryClient.refreshBluetooth(this@MainActivity)
            }

            LiteLinkTheme(themeId = themeMode) {
                if (showSplash) {
                    SplashScreen(onFinished = { showSplash = false })
                    return@LiteLinkTheme
                }

                if (showWelcome) {
                    WelcomeWizard(
                        themeMode = themeMode,
                        deviceName = deviceName,
                        notifGranted = notifGranted,
                        batteryUnrestricted = batteryUnrestricted,
                        onSelectTheme = { next ->
                            themeMode = next
                            Prefs.setThemeMode(this@MainActivity, next)
                        },
                        onSaveDeviceName = saveAndSyncDeviceName,
                        onOpenNotifSettings = openNotifSettings,
                        onRequestBatteryOptimization = requestBatteryOpt,
                        onFinishToHome = {
                            Prefs.setOnboardingCompleted(this@MainActivity, true)
                            showWelcome = false
                            currentTab = AppTab.Home
                        },
                        onFinishToConnect = {
                            Prefs.setOnboardingCompleted(this@MainActivity, true)
                            showWelcome = false
                            currentTab = AppTab.Connect
                        }
                    )
                    return@LiteLinkTheme
                }

                val cs = MaterialTheme.colorScheme
                val successColor = if (darkTheme) LiteLinkColors.SuccessDark else LiteLinkColors.SuccessLight
                val successBg = if (darkTheme) LiteLinkColors.SuccessContainerDark else LiteLinkColors.SuccessContainerLight
                val successOnBg = if (darkTheme) LiteLinkColors.OnSuccessContainerDark else LiteLinkColors.OnSuccessContainerLight

                BackHandler(enabled = showAbout) {
                    showAbout = false
                }

                Scaffold(
                    containerColor = cs.background,
                    snackbarHost = { SnackbarHost(snackbarHostState) },
                    topBar = {
                        if (showAbout) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .statusBarsPadding()
                                    .padding(horizontal = 8.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                IconButton(onClick = { showAbout = false }) {
                                    Icon(
                                        Icons.Rounded.ArrowBack,
                                        contentDescription = "Back",
                                        tint = cs.onBackground
                                    )
                                }
                                Spacer(Modifier.width(4.dp))
                                Text(
                                    "About LiteLink",
                                    fontSize = 19.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = cs.onBackground
                                )
                            }
                        } else {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .statusBarsPadding()
                                    .padding(horizontal = 16.dp, vertical = 14.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    modifier = Modifier.weight(1f)
                                ) {
                                    LiteLinkLogo(size = 38.dp, cornerRadius = 11.dp)
                                    Spacer(Modifier.width(10.dp))
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            AppInfo.APP_NAME,
                                            color = cs.onBackground,
                                            fontSize = 21.sp,
                                            fontWeight = FontWeight.Bold,
                                            lineHeight = 23.sp,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                        Text(
                                            if (connected) "Synced live" else AppInfo.TAGLINE,
                                            color = if (connected) successColor else cs.onSurfaceVariant,
                                            fontSize = 11.5.sp,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                    }
                                }
                                Spacer(Modifier.width(8.dp))
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(40.dp)
                                            .clip(CircleShape)
                                            .background(cs.surfaceContainer)
                                            .border(1.dp, cs.outlineVariant, CircleShape)
                                            .clickable {
                                                val next = if (darkTheme) "light" else "dark"
                                                themeMode = next
                                                Prefs.setThemeMode(this@MainActivity, next)
                                            },
                                        contentAlignment = Alignment.Center
                                    ) {
                                        Icon(
                                            if (darkTheme) Icons.Rounded.LightMode else Icons.Rounded.DarkMode,
                                            contentDescription = if (darkTheme) "Switch to Daylight" else "Switch to Midnight",
                                            tint = cs.secondary,
                                            modifier = Modifier.size(19.dp)
                                        )
                                    }
                                    Box(
                                        modifier = Modifier
                                            .size(40.dp)
                                            .clip(CircleShape)
                                            .background(cs.surfaceContainer)
                                            .border(1.dp, cs.outlineVariant, CircleShape)
                                            .clickable {
                                                LiteLinkService.start(this@MainActivity)
                                                NotificationMirrorService.rebindIfNeeded(this@MainActivity)
                                                LiteLinkService.activeInstance?.checkConnectionNow()
                                                scope.launch {
                                                    DiscoveryClient.activeSubnetScan(
                                                        this@MainActivity,
                                                        validPortOrDefault(manualPort, AppInfo.DEFAULT_PORT)
                                                    )
                                                }
                                                showMessage(if (connected) "Connection verified — online" else "Refreshing connection…")
                                            },
                                        contentAlignment = Alignment.Center
                                    ) {
                                        Icon(
                                            Icons.Rounded.Refresh,
                                            contentDescription = "Refresh",
                                            tint = cs.onSurface,
                                            modifier = Modifier.size(19.dp)
                                        )
                                    }
                                    Box(
                                        modifier = Modifier
                                            .size(40.dp)
                                            .clip(CircleShape)
                                            .background(cs.surfaceContainer)
                                            .border(1.dp, cs.outlineVariant, CircleShape)
                                            .clickable { showAbout = true },
                                        contentAlignment = Alignment.Center
                                    ) {
                                        Icon(
                                            Icons.Rounded.Info,
                                            contentDescription = "About LiteLink",
                                            tint = cs.onSurface,
                                            modifier = Modifier.size(19.dp)
                                        )
                                    }
                                }
                            }
                        }
                    },
                    bottomBar = {
                        if (!showAbout) {
                            Surface(
                                color = if (darkTheme) cs.surfaceContainerLow else cs.surfaceContainerLowest,
                                tonalElevation = 0.dp
                            ) {
                                Column {
                                    HorizontalDivider(thickness = 1.dp, color = cs.outlineVariant)
                                    NavigationBar(
                                        containerColor = if (darkTheme) cs.surfaceContainerLow else cs.surfaceContainerLowest,
                                        tonalElevation = 0.dp
                                    ) {
                                        AppTab.entries.forEach { tab ->
                                            NavigationBarItem(
                                                selected = currentTab == tab,
                                                onClick = { currentTab = tab },
                                                colors = NavigationBarItemDefaults.colors(
                                                    selectedIconColor = cs.onPrimaryContainer,
                                                    selectedTextColor = cs.primary,
                                                    indicatorColor = cs.primaryContainer,
                                                    unselectedIconColor = cs.onSurfaceVariant,
                                                    unselectedTextColor = cs.onSurfaceVariant
                                                ),
                                                icon = { Icon(tab.icon, contentDescription = tab.label) },
                                                label = { Text(tab.label, fontSize = 11.5.sp, fontWeight = FontWeight.Medium) }
                                            )
                                        }
                                    }
                                }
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
                        if (showAbout) {
                            AboutScreen(
                                showHeader = false,
                                onBack = { showAbout = false },
                                onOpenUrl = { url ->
                                    safeStartActivity(
                                        Intent(Intent.ACTION_VIEW, Uri.parse(url)),
                                        "No browser app found to open link"
                                    )
                                },
                                onReplayWelcome = {
                                    showAbout = false
                                    showWelcome = true
                                }
                            )
                        } else {
                            when (currentTab) {
                                AppTab.Home -> HomeScreen(
                                    paired = paired,
                                    connected = connected,
                                    lastError = lastError,
                                    recentEvents = recentEvents,
                                    activeTransfer = activeTransfer,
                                    phoneBattery = phoneBattery,
                                    pcBattery = pcBattery,
                                    batteryStyle = batteryStyle,
                                    pcMedia = pcMedia,
                                    latestClipboard = clipboardHistory.firstOrNull(),
                                    mirroredNotifs = mirroredNotifs,
                                    notifGranted = notifGranted,
                                    successColor = successColor,
                                    successBg = successBg,
                                    successOnBg = successOnBg,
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
                                            DiscoveryClient.activeSubnetScan(
                                                this@MainActivity,
                                                validPortOrDefault(manualPort, AppInfo.DEFAULT_PORT)
                                            )
                                        }
                                        showMessage(if (connected) "Connection verified — online" else "Refreshing connection…")
                                    },
                                    onRingPc = {
                                        LiteLinkService.activeInstance?.ringPc()
                                        showMessage("Ringing ${paired?.name ?: "PC"}…")
                                    },
                                    onPcMedia = { action ->
                                        LiteLinkService.activeInstance?.sendPcMediaCommand(action)
                                    },
                                    onPushClipboard = {
                                        LiteLinkService.start(this@MainActivity)
                                        val ok = LiteLinkService.activeInstance?.pushClipboardNow(auto = false) == true
                                        showMessage(if (ok) "Clipboard sent to PC!" else "Copy text first (or connect to PC)")
                                    },
                                    onSendFile = { filePicker.launch(arrayOf("*/*")) },
                                    onCancelTransfer = {
                                        val ok = LiteLinkService.activeInstance?.cancelActiveTransfer(notifyPeer = true) == true
                                        if (!ok) LiteLinkService.cancelTransferStatic()
                                        showMessage("File transfer cancelled")
                                    },
                                    onOpenNotifSettings = openNotifSettings
                                )

                                AppTab.Connect -> ConnectScreen(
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
                                    manualIpError = manualIpError,
                                    laptopPin = laptopPin,
                                    successColor = successOnBg,
                                    successBg = successBg,
                                    onManualIpChange = {
                                        manualIp = it
                                        manualIpError = null
                                    },
                                    onManualPortChange = {
                                        manualPort = it
                                        manualIpError = null
                                    },
                                    onLaptopPinChange = { laptopPin = it },
                                    onPairWithPin = { targetIp, targetPort ->
                                        val candidateIp = targetIp.trim()
                                            .ifBlank { manualIp.trim() }
                                            .ifBlank { discovered.firstOrNull()?.ip.orEmpty() }
                                        val parsed = parseManualEndpoint(
                                            rawHostInput = candidateIp,
                                            rawPortInput = manualPort,
                                            fallbackPort = targetPort
                                        )
                                        parsed.onFailure { err ->
                                            val msg = err.message ?: "Invalid PC IP address or port."
                                            manualIpError = msg
                                            showMessage(msg)
                                        }.onSuccess { (ip, port) ->
                                            manualIpError = null
                                            if (candidateIp.contains(':')) {
                                                manualIp = ip
                                                manualPort = port.toString()
                                            }
                                            LiteLinkService.start(this@MainActivity)
                                            val svc = LiteLinkService.activeInstance
                                            if (svc == null) {
                                                showMessage("Starting sync service — try again in a moment.")
                                            } else {
                                                svc.pairWithPin(
                                                    ip = ip,
                                                    port = port,
                                                    pin = laptopPin,
                                                    onApproved = { newPaired ->
                                                        laptopPin = ""
                                                        localPaired = newPaired
                                                        currentTab = AppTab.Home
                                                        showMessage("Connected to ${newPaired.name}!")
                                                    },
                                                    onError = showMessage
                                                )
                                            }
                                        }
                                    },
                                    onScanQr = {
                                        if (ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
                                            launchQrScanner(qrLauncher, showMessage)
                                        } else {
                                            cameraLauncher.launch(Manifest.permission.CAMERA)
                                        }
                                    },
                                    onPasteQrLink = handleQrPairing,
                                    onSearchDevices = {
                                        scope.launch {
                                            DiscoveryClient.activeSubnetScan(
                                                this@MainActivity,
                                                validPortOrDefault(
                                                    manualPort,
                                                    discovered.firstOrNull()?.port ?: AppInfo.DEFAULT_PORT
                                                )
                                            )
                                        }
                                    },
                                    onCancelPair = { LiteLinkService.activeInstance?.cancelPairing() },
                                    onPairPc = { pc ->
                                        LiteLinkService.start(this@MainActivity)
                                        val svc = LiteLinkService.activeInstance
                                        if (svc == null) {
                                            showMessage("Starting sync service — tap Pair again in a moment.")
                                        } else {
                                            svc.startPairing(
                                                pc = pc,
                                                onApproved = { newPaired ->
                                                    localPaired = newPaired
                                                    currentTab = AppTab.Home
                                                    showMessage("Connected to ${newPaired.displayName}!")
                                                },
                                                onError = showMessage
                                            )
                                        }
                                    },
                                    onRenamePairedPc = { newName ->
                                        val updated = Prefs.setPairedPcCustomName(this@MainActivity, newName)
                                        if (updated != null) {
                                            localPaired = updated
                                            LiteLinkService.notifyPairedPcUpdated(updated)
                                            showMessage(
                                                if (!updated.customName.isNullOrBlank()) "Renamed PC to \"${updated.displayName}\""
                                                else "Reset PC name to \"${updated.displayName}\""
                                            )
                                        }
                                    },
                                    onBluetoothDeviceTap = { dev ->
                                        showMessage("${dev.name} is paired via Bluetooth. LiteLink syncs over Wi-Fi.")
                                    },
                                    onManualConnect = {
                                        val rawIp = manualIp.trim()
                                        val parsed = parseManualEndpoint(
                                            rawHostInput = rawIp,
                                            rawPortInput = manualPort,
                                            fallbackPort = discovered.firstOrNull()?.port ?: AppInfo.DEFAULT_PORT
                                        )
                                        parsed.onFailure { err ->
                                            val msg = err.message ?: "Enter your PC's IP address (shown in LiteLink on your PC)."
                                            manualIpError = msg
                                            showMessage(msg)
                                        }.onSuccess { (ip, port) ->
                                            manualIpError = null
                                            if (rawIp.contains(':')) {
                                                manualIp = ip
                                                manualPort = port.toString()
                                            }
                                            if (!isPairing) {
                                                scope.launch {
                                                    showMessage("Checking $ip:$port…")
                                                    val found = DiscoveryClient.probePc(ip, port)
                                                    if (found == null) {
                                                        showMessage("Could not reach $ip:$port. Check Wi-Fi and allow port $port in firewall.")
                                                    } else {
                                                        LiteLinkService.start(this@MainActivity)
                                                        val svc = LiteLinkService.activeInstance
                                                        if (svc == null) {
                                                            showMessage("Starting sync service — tap Connect again in a moment.")
                                                        } else {
                                                            svc.startPairing(
                                                                pc = found,
                                                                onApproved = { newPaired ->
                                                                    localPaired = newPaired
                                                                    currentTab = AppTab.Home
                                                                    showMessage("Connected to ${newPaired.name}!")
                                                                },
                                                                onError = showMessage
                                                            )
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                )

                                AppTab.Files -> FilesScreen(
                                    paired = paired,
                                    activeTransfer = activeTransfer,
                                    clipboardHistory = clipboardHistory,
                                    onPickFile = { filePicker.launch(arrayOf("*/*")) },
                                    onPushClipboard = {
                                        LiteLinkService.start(this@MainActivity)
                                        val ok = LiteLinkService.activeInstance?.pushClipboardNow(auto = false) == true
                                        showMessage(if (ok) "Clipboard sent to PC!" else "Copy text first (or connect to PC)")
                                    },
                                    onGoConnect = { currentTab = AppTab.Connect },
                                    onCopyClip = { text ->
                                        val cm = getSystemService(ClipboardManager::class.java)
                                        cm?.setPrimaryClip(ClipData.newPlainText("LiteLink", text))
                                        showMessage("Copied to clipboard!")
                                    },
                                    onClearClip = { LiteLinkService.clearClipboardHistory() },
                                    onCancelTransfer = {
                                        val ok = LiteLinkService.activeInstance?.cancelActiveTransfer(notifyPeer = true) == true
                                        if (!ok) LiteLinkService.cancelTransferStatic()
                                        showMessage("File transfer cancelled")
                                    }
                                )

                                AppTab.Settings -> SettingsScreen(
                                    themeMode = themeMode,
                                    batteryStyle = batteryStyle,
                                    keepBg = keepBg,
                                    deviceName = deviceName,
                                    hasCustomName = hasCustomName,
                                    notifGranted = notifGranted,
                                    notifMediaControls = notifMediaControls,
                                    batteryUnrestricted = batteryUnrestricted,
                                    hasPairedPc = paired != null,
                                    pairedPcName = paired?.displayName,
                                    runtimePermsGranted = missingRuntimePerms.isEmpty(),
                                    missingPermsSummary = if (missingRuntimePerms.isEmpty()) {
                                        null
                                    } else {
                                        "Missing: ${missingRuntimePerms.joinToString(", ") { it.second }}"
                                    },
                                    successColor = successColor,
                                    updateState = updateState,
                                    mirroredNotifs = mirroredNotifs,
                                    onSelectTheme = { next ->
                                        themeMode = next
                                        Prefs.setThemeMode(this@MainActivity, next)
                                    },
                                    onSelectBatteryStyle = { next ->
                                        batteryStyle = next
                                        Prefs.setBatteryStyle(this@MainActivity, next)
                                        LiteLinkService.activeInstance?.refreshNotifications()
                                    },
                                    onToggleNotifMediaControls = { enabled ->
                                        notifMediaControls = enabled
                                        Prefs.setNotifMediaControls(this@MainActivity, enabled)
                                        LiteLinkService.activeInstance?.refreshNotifications()
                                    },
                                    onToggleKeepBg = { enabled ->
                                        keepBg = enabled
                                        Prefs.setKeepRunningInBackground(this@MainActivity, enabled)
                                        showMessage(
                                            if (enabled) "LiteLink will stay running in the background"
                                            else "LiteLink will stop when closed"
                                        )
                                    },
                                    onSaveDeviceName = saveAndSyncDeviceName,
                                    onResetDeviceName = resetAndSyncDeviceName,
                                    onSendTestNotif = {
                                        LiteLinkService.start(this@MainActivity)
                                        val sent = LiteLinkService.activeInstance?.sendTestNotificationToPc() == true
                                        showMessage(
                                            if (sent) "Test notification sent to PC!"
                                            else "Connect to your PC first to test mirroring."
                                        )
                                    },
                                    onOpenNotifSettings = openNotifSettings,
                                    onOpenAppDetails = {
                                        val intent = Intent(
                                            Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                                            Uri.parse("package:$packageName")
                                        )
                                        safeStartActivity(intent, "Could not open App Info settings")
                                    },
                                    onRequestBatteryOptimization = requestBatteryOpt,
                                    onRequestPerms = {
                                        val req = missingRuntimePermissions().map { it.first }
                                        if (req.isNotEmpty()) {
                                            permsLauncher.launch(req.toTypedArray())
                                        } else {
                                            missingRuntimePerms = emptyList()
                                            showMessage("All runtime permissions are already granted.")
                                        }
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
                                    onCopyText = { text, label ->
                                        val cm = getSystemService(ClipboardManager::class.java)
                                        cm?.setPrimaryClip(ClipData.newPlainText(label, text))
                                        showMessage("Copied $label to clipboard!")
                                    },
                                    onUnpair = {
                                        Prefs.clearPairedPc(this@MainActivity)
                                        LiteLinkService.activeInstance?.disconnect()
                                        LiteLinkService.notifyPairedPcUpdated(null)
                                        localPaired = null
                                        currentTab = AppTab.Connect
                                        showMessage("Unpaired from PC")
                                    }
                                )
                            }
                        }
                        Spacer(Modifier.height(12.dp))
                    }
                }
            }
        }
    }

    private fun launchQrScanner(
        launcher: ActivityResultLauncher<ScanOptions>,
        onError: (String) -> Unit
    ) {
        val opts = ScanOptions().apply {
            setPrompt("Scan the QR code shown in LiteLink on your PC")
            setBeepEnabled(false)
            setOrientationLocked(true)
            setDesiredBarcodeFormats(ScanOptions.QR_CODE)
        }
        runCatching { launcher.launch(opts) }.onFailure { err ->
            onError("Could not launch QR scanner: ${err.message ?: "use Paste QR Link instead"}")
        }
    }

    private fun isBatteryOptimizationIgnored(): Boolean {
        val pm = getSystemService(PowerManager::class.java) ?: return false
        return pm.isIgnoringBatteryOptimizations(packageName)
    }

    private fun missingRuntimePermissions(): List<Pair<String, String>> {
        val missing = mutableListOf<Pair<String, String>>()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            missing.add(Manifest.permission.POST_NOTIFICATIONS to "Notifications")
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.BLUETOOTH_CONNECT) != PackageManager.PERMISSION_GRANTED
        ) {
            missing.add(Manifest.permission.BLUETOOTH_CONNECT to "Bluetooth")
        }
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            missing.add(Manifest.permission.CAMERA to "Camera")
        }
        if (Build.VERSION.SDK_INT <= Build.VERSION_CODES.P &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED
        ) {
            missing.add(Manifest.permission.WRITE_EXTERNAL_STORAGE to "Storage")
        }
        return missing
    }

    private fun resolveFileName(uri: Uri): String? = runCatching {
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
    }.getOrNull()
}

private val ipv4CandidateRegex = Regex("""^\d+(?:\.\d+)*$""")
private val hostLabelRegex = Regex("""^[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?$""")

private fun validPortOrDefault(rawPort: String, fallback: Int): Int {
    val parsed = rawPort.trim().toIntOrNull()
    return if (parsed != null && parsed in 1..65535) parsed else fallback
}

private fun parseManualEndpoint(
    rawHostInput: String,
    rawPortInput: String,
    fallbackPort: Int = AppInfo.DEFAULT_PORT
): Result<Pair<String, Int>> {
    val trimmed = rawHostInput.trim()
    if (trimmed.isEmpty()) {
        return Result.failure(IllegalArgumentException("Enter your PC's IP address (e.g. 192.168.1.10)."))
    }
    if (trimmed.contains("://") || trimmed.contains('/') || trimmed.contains('?') ||
        trimmed.contains('#') || trimmed.any { it.isWhitespace() }
    ) {
        return Result.failure(IllegalArgumentException("Enter only an IP or hostname (optionally with :port)."))
    }

    val hostPart: String
    val embeddedPort: String?
    if (trimmed.startsWith("[")) {
        val closeIdx = trimmed.indexOf(']')
        if (closeIdx <= 1) {
            return Result.failure(IllegalArgumentException("Invalid IPv6 address format."))
        }
        hostPart = trimmed.substring(1, closeIdx)
        val rest = trimmed.substring(closeIdx + 1)
        embeddedPort = when {
            rest.isEmpty() -> null
            rest.startsWith(":") && rest.length > 1 -> rest.substring(1)
            else -> return Result.failure(IllegalArgumentException("Invalid port format after IPv6 address."))
        }
    } else {
        val colonCount = trimmed.count { it == ':' }
        when (colonCount) {
            0 -> {
                hostPart = trimmed
                embeddedPort = null
            }
            1 -> {
                val idx = trimmed.indexOf(':')
                hostPart = trimmed.substring(0, idx)
                val ep = trimmed.substring(idx + 1)
                if (ep.isEmpty()) {
                    return Result.failure(IllegalArgumentException("Port after ':' cannot be empty (use 1–65535)."))
                }
                embeddedPort = ep
            }
            else -> {
                return Result.failure(IllegalArgumentException("Invalid address or port format. Use host or host:port (port 1–65535)."))
            }
        }
    }

    if (hostPart.isEmpty()) {
        return Result.failure(IllegalArgumentException("Enter a valid IP address or hostname."))
    }

    val isBracketedIpv6 = trimmed.startsWith("[")
    if (isBracketedIpv6) {
        if (!hostPart.contains(':') || hostPart.any {
                !it.isDigit() && it !in 'a'..'f' && it !in 'A'..'F' && it != ':' && it != '.'
            }
        ) {
            return Result.failure(IllegalArgumentException("Invalid IPv6 address."))
        }
    } else if (ipv4CandidateRegex.matches(hostPart)) {
        val octets = hostPart.split('.')
        if (octets.size != 4 || octets.any { o ->
                val v = o.toIntOrNull()
                v == null || v !in 0..255
            }
        ) {
            return Result.failure(IllegalArgumentException("Invalid IPv4 address \"$hostPart\" (expected 4 numbers 0–255)."))
        }
    } else {
        if (hostPart.length > 253) {
            return Result.failure(IllegalArgumentException("Hostname is too long."))
        }
        val labels = hostPart.split('.')
        if (labels.any { it.isEmpty() || it.length > 63 || !hostLabelRegex.matches(it) }) {
            return Result.failure(IllegalArgumentException("Invalid hostname \"$hostPart\"."))
        }
    }

    val portStr = embeddedPort ?: rawPortInput.trim()
    val port = if (portStr.isEmpty()) {
        fallbackPort.takeIf { it in 1..65535 } ?: AppInfo.DEFAULT_PORT
    } else {
        if (!portStr.all { it.isDigit() }) {
            return Result.failure(IllegalArgumentException("Invalid port \"$portStr\" (must be a number from 1 to 65535)."))
        }
        val parsed = portStr.toIntOrNull()
        if (parsed == null || parsed !in 1..65535) {
            return Result.failure(IllegalArgumentException("Port must be between 1 and 65535."))
        }
        parsed
    }

    val finalHost = if (isBracketedIpv6) "[$hostPart]" else hostPart
    return Result.success(finalHost to port)
}
