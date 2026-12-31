package dev.litelink.android

import android.app.ForegroundServiceStartNotAllowedException
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import android.media.AudioManager
import android.media.RingtoneManager
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.BatteryManager
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.provider.MediaStore
import android.provider.Settings
import android.view.KeyEvent
import androidx.core.app.ServiceCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.BufferedSink
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.net.URLEncoder
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

data class TransferProgress(
    val fileName: String,
    val direction: String, // "Uploading" | "Downloading"
    val transferredBytes: Long,
    val totalBytes: Long
) {
    val percent: Float
        get() = if (totalBytes > 0) (transferredBytes.toFloat() / totalBytes.toFloat()).coerceIn(0f, 1f) else 0f
}

data class PhoneBatteryInfo(
    val percent: Int = -1,
    val isCharging: Boolean = false,
    val chargingSpeed: String = "none", // "fast" | "normal" | "none"
    val watts: Float? = null,
    val pluggedType: String = "",
    val tempC: Float? = null
)

data class PcBatteryInfo(
    val percent: Int? = null,
    val isCharging: Boolean = false,
    val onAcPower: Boolean = true
)

data class PcMediaInfo(
    val title: String = "",
    val artist: String = "",
    val app: String = "",
    val playing: Boolean = false
)

data class ClipboardItem(
    val text: String,
    val source: String,
    val timestampMs: Long = System.currentTimeMillis()
)

data class MirroredNotifItem(
    val id: String,
    val app: String,
    val title: String,
    val body: String,
    val timestampMs: Long = System.currentTimeMillis()
)

class LiteLinkService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val mainHandler = Handler(Looper.getMainLooper())
    private val http = OkHttpClient.Builder()
        .connectTimeout(5, TimeUnit.SECONDS)
        .readTimeout(15, TimeUnit.SECONDS)
        .pingInterval(15, TimeUnit.SECONDS)
        .build()
    private val wsRef = AtomicReference<WebSocket?>(null)
    private var wifiLock: WifiManager.WifiLock? = null
    private var pairingJob: Job? = null

    @Volatile
    private var reconnectDelayMs = 2000L

    @Volatile
    private var lastSyncedClipboard: String? = null

    @Volatile
    private var savedMusicVolume: Int = -1

    @Volatile
    private var lastStatusText: String = "Ready — searching for your PC"

    @Volatile
    private var lastTransferNotifMs: Long = 0L

    companion object {
        private const val CHANNEL_ID = "litelink_sync"
        private const val MEDIA_CHANNEL_ID = "litelink_pc_media"
        private const val GROUP_KEY = "litelink_control_hub"
        private const val NOTIF_ID = 1001
        private const val MEDIA_NOTIF_ID = 1002

        const val ACTION_PUSH_CLIPBOARD = "dev.litelink.android.action.PUSH_CLIPBOARD"
        const val ACTION_RING_PC = "dev.litelink.android.action.RING_PC"
        const val ACTION_RECONNECT = "dev.litelink.android.action.RECONNECT"
        const val ACTION_REFRESH = "dev.litelink.android.action.REFRESH"
        const val ACTION_MEDIA_PREV = "dev.litelink.android.action.MEDIA_PREV"
        const val ACTION_MEDIA_PLAY_PAUSE = "dev.litelink.android.action.MEDIA_PLAY_PAUSE"
        const val ACTION_MEDIA_NEXT = "dev.litelink.android.action.MEDIA_NEXT"
        const val ACTION_CANCEL_TRANSFER = "dev.litelink.android.action.CANCEL_TRANSFER"

        const val EXTRA_OPEN_ACTION = "litelink_open_action"
        const val OPEN_HOME = "home"
        const val OPEN_CONNECT = "connect"
        const val OPEN_FILES = "files"
        const val OPEN_SEND_FILE = "send_file"

        /** Shared client for large file uploads/downloads with longer timeouts. */
        val uploadHttp: OkHttpClient = OkHttpClient.Builder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(60, TimeUnit.SECONDS)
            .writeTimeout(120, TimeUnit.SECONDS)
            .callTimeout(0, TimeUnit.SECONDS)
            .build()

        private val _connected = MutableStateFlow(false)
        val connected: StateFlow<Boolean> = _connected

        private val _pairedPc = MutableStateFlow<PairedPc?>(null)
        val pairedPc: StateFlow<PairedPc?> = _pairedPc

        private val _pairedPcInitialized = MutableStateFlow(false)
        val pairedPcInitialized: StateFlow<Boolean> = _pairedPcInitialized

        private val _lastError = MutableStateFlow<String?>(null)
        val lastError: StateFlow<String?> = _lastError

        private val _recentEvents = MutableStateFlow<List<String>>(emptyList())
        val recentEvents: StateFlow<List<String>> = _recentEvents

        private val activeHttpCall = AtomicReference<okhttp3.Call?>(null)
        private val transferCancelled = AtomicBoolean(false)

        fun cancelTransferStatic() {
            transferCancelled.set(true)
            activeHttpCall.getAndSet(null)?.cancel()
            setTransfer(null)
        }

        private val _activeTransfer = MutableStateFlow<TransferProgress?>(null)
        val activeTransfer: StateFlow<TransferProgress?> = _activeTransfer

        private val _phoneBattery = MutableStateFlow(PhoneBatteryInfo())
        val phoneBattery: StateFlow<PhoneBatteryInfo> = _phoneBattery

        private val _pcBattery = MutableStateFlow<PcBatteryInfo?>(null)
        val pcBattery: StateFlow<PcBatteryInfo?> = _pcBattery

        private val _pcMedia = MutableStateFlow(PcMediaInfo())
        val pcMedia: StateFlow<PcMediaInfo> = _pcMedia

        private val _clipboardHistory = MutableStateFlow<List<ClipboardItem>>(emptyList())
        val clipboardHistory: StateFlow<List<ClipboardItem>> = _clipboardHistory

        private val _mirroredNotifs = MutableStateFlow<List<MirroredNotifItem>>(emptyList())
        val mirroredNotifs: StateFlow<List<MirroredNotifItem>> = _mirroredNotifs

        // Pairing state moved into service so it survives recomposition / rotation
        private val _pendingPairCode = MutableStateFlow<String?>(null)
        val pendingPairCode: StateFlow<String?> = _pendingPairCode

        private val _pairMessage = MutableStateFlow("")
        val pairMessage: StateFlow<String> = _pairMessage

        private val _isPairing = MutableStateFlow(false)
        val isPairing: StateFlow<Boolean> = _isPairing

        fun recordClipboardItem(text: String, source: String) {
            if (text.isBlank()) return
            val existing = _clipboardHistory.value.filterNot { it.text == text }
            _clipboardHistory.value = (listOf(ClipboardItem(text, source)) + existing).take(25)
        }

        fun recordNotifItem(item: MirroredNotifItem) {
            val existing = _mirroredNotifs.value.filterNot { it.id == item.id }
            _mirroredNotifs.value = (listOf(item) + existing).take(25)
        }

        fun clearClipboardHistory() {
            _clipboardHistory.value = emptyList()
        }

        fun setTransfer(progress: TransferProgress?) {
            _activeTransfer.value = progress
            activeInstance?.onTransferUpdated(progress)
        }

        fun notifyPairedPcUpdated(pc: PairedPc?) {
            val prev = _pairedPc.value
            _pairedPc.value = pc
            _pairedPcInitialized.value = true
            if (pc != null) {
                val connectionChanged = prev == null || prev.ip != pc.ip || prev.port != pc.port || prev.token != pc.token
                if (connectionChanged) {
                    activeInstance?.reconnectNow()
                } else {
                    activeInstance?.refreshNotifications()
                }
            } else {
                _connected.value = false
                _pcBattery.value = null
                _pcMedia.value = PcMediaInfo()
                activeInstance?.refreshNotifications()
            }
        }

        @Volatile
        var activeInstance: LiteLinkService? = null

        fun start(ctx: Context) {
            runCatching {
                val intent = Intent(ctx, LiteLinkService::class.java)
                ctx.startForegroundService(intent)
            }.onFailure { err ->
                logEvent("Background sync start deferred: ${err.javaClass.simpleName}")
            }
        }

        fun hasNotificationAccess(ctx: Context): Boolean {
            val enabled = Settings.Secure.getString(ctx.contentResolver, "enabled_notification_listeners")
                ?: return false
            return enabled.contains(ctx.packageName)
        }

        fun logEvent(msg: String) {
            val next = (listOf(msg) + _recentEvents.value).take(12)
            _recentEvents.value = next
        }

        /** Shared streaming RequestBody used by both MainActivity and ShareReceiverActivity. */
        fun streamingFileBody(
            ctx: Context,
            uri: Uri,
            fileName: String
        ): RequestBody {
            val totalSize = runCatching {
                ctx.contentResolver.openAssetFileDescriptor(uri, "r")?.use { it.length }
            }.getOrNull()?.takeIf { it >= 0L } ?: -1L

            return object : RequestBody() {
                override fun contentType() = "application/octet-stream".toMediaType()
                override fun contentLength() = totalSize
                override fun writeTo(sink: BufferedSink) {
                    val buf = ByteArray(64 * 1024)
                    var sent = 0L
                    var lastReport = 0L
                    setTransfer(TransferProgress(fileName, "Uploading", 0L, totalSize))
                    ctx.contentResolver.openInputStream(uri)?.use { input ->
                        while (true) {
                            if (transferCancelled.get()) {
                                throw java.io.IOException("Transfer cancelled")
                            }
                            val n = input.read(buf)
                            if (n <= 0) break
                            sink.write(buf, 0, n)
                            sent += n
                            val now = System.currentTimeMillis()
                            if (now - lastReport > 120 || (totalSize > 0 && sent >= totalSize)) {
                                setTransfer(TransferProgress(fileName, "Uploading", sent, totalSize))
                                lastReport = now
                            }
                        }
                    } ?: throw IllegalStateException("Cannot open input stream for $fileName")
                }
            }
        }

        /** Uploads a file URI to the paired PC using the shared long-timeout client. */
        suspend fun uploadFileToPc(
            ctx: Context,
            pc: PairedPc,
            uri: Uri,
            fileName: String
        ): Result<Unit> = withContext(Dispatchers.IO) {
            transferCancelled.set(false)
            try {
                val encoded = URLEncoder.encode(fileName, "UTF-8")
                val body = streamingFileBody(ctx, uri, fileName)
                val req = Request.Builder()
                    .url("http://${pc.ip}:${pc.port}/api/upload?name=$encoded")
                    .header("X-LiteLink-Token", pc.token)
                    .put(body)
                    .build()
                val call = uploadHttp.newCall(req)
                activeHttpCall.set(call)
                call.execute().use { resp ->
                    if (transferCancelled.get() || resp.code == 409) {
                        logEvent("Upload cancelled: $fileName")
                        Result.failure(IllegalStateException("Transfer cancelled"))
                    } else if (!resp.isSuccessful) {
                        val err = "Upload failed (HTTP ${resp.code}): $fileName"
                        logEvent(err)
                        Result.failure(IllegalStateException(err))
                    } else {
                        logEvent("Sent file: $fileName")
                        Result.success(Unit)
                    }
                }
            } catch (t: Throwable) {
                if (transferCancelled.get()) {
                    logEvent("Upload cancelled: $fileName")
                    Result.failure(IllegalStateException("Transfer cancelled"))
                } else {
                    val err = "Upload failed: ${t.message ?: fileName}"
                    logEvent(err)
                    Result.failure(t)
                }
            } finally {
                activeHttpCall.set(null)
                setTransfer(null)
            }
        }

        /** Sends plain text to the PC clipboard endpoint (used by ShareReceiverActivity for EXTRA_TEXT). */
        suspend fun uploadTextToPc(pc: PairedPc, text: String): Result<Unit> = withContext(Dispatchers.IO) {
            runCatching {
                val payload = JSONObject().apply { put("text", text) }.toString()
                val req = Request.Builder()
                    .url("http://${pc.ip}:${pc.port}/api/clipboard")
                    .header("X-LiteLink-Token", pc.token)
                    .post(payload.toRequestBody("application/json".toMediaType()))
                    .build()
                uploadHttp.newCall(req).execute().use { resp ->
                    if (!resp.isSuccessful) {
                        error("HTTP ${resp.code}")
                    }
                }
                recordClipboardItem(text, "Phone")
                logEvent("Shared text (${text.take(28)}${if (text.length > 28) "…" else ""})")
            }.onFailure { err ->
                logEvent("Failed to share text: ${err.message ?: "unknown"}")
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        activeInstance = this
        _pairedPc.value = Prefs.loadPairedPc(this)
        _pairedPcInitialized.value = true
        ensureChannel()
        if (!startForegroundWithType("Ready — searching for your PC")) {
            stopSelf()
            return
        }
        acquireWifiLock()

        scope.launch { DiscoveryClient.listenLoop(applicationContext) }
        scope.launch { DiscoveryClient.broadcastLoop(applicationContext) }
        scope.launch { connectLoop() }
        scope.launch { telemetryLoop() }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        _pairedPc.value = Prefs.loadPairedPc(this)
        _pairedPcInitialized.value = true
        when (intent?.action) {
            ACTION_RING_PC -> {
                ringPc()
                refreshNotifications()
            }
            ACTION_RECONNECT -> {
                reconnectNow()
                refreshNotifications()
            }
            ACTION_REFRESH -> {
                checkConnectionNow()
                refreshNotifications()
            }
            ACTION_MEDIA_PREV -> sendPcMediaCommand("prev")
            ACTION_MEDIA_PLAY_PAUSE -> sendPcMediaCommand("play_pause")
            ACTION_MEDIA_NEXT -> sendPcMediaCommand("next")
            ACTION_CANCEL_TRANSFER -> cancelActiveTransfer(notifyPeer = true)
        }
        return if (Prefs.keepRunningInBackground(this)) START_STICKY else START_NOT_STICKY
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        if (!Prefs.keepRunningInBackground(this)) {
            closeWebSocket("App closed")
            releaseWifiLock()
            cancelMediaNotification()
            ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
        super.onTaskRemoved(rootIntent)
    }

    /** Android 15 (API 35) dataSync foreground service timeout handler. */
    override fun onTimeout(startId: Int, fgsType: Int) {
        logEvent("Background sync paused by Android 15 timeout")
        closeWebSocket("FGS timeout")
        runCatching { ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE) }
        stopSelf()
    }

    override fun onDestroy() {
        activeInstance = null
        pairingJob?.cancel()
        _connected.value = false
        closeWebSocket("Service stopped")
        releaseWifiLock()
        cancelMediaNotification()
        scope.cancel()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    private fun startForegroundWithType(text: String): Boolean {
        val notif = buildStatusNotification(text)
        val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
        } else {
            0
        }
        return try {
            ServiceCompat.startForeground(this, NOTIF_ID, notif, type)
            true
        } catch (e: SecurityException) {
            logEvent("Foreground service blocked by system policy")
            false
        } catch (e: IllegalStateException) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
                e is ForegroundServiceStartNotAllowedException
            ) {
                logEvent("Foreground service not allowed in background")
            } else {
                logEvent("Foreground service start deferred: ${e.javaClass.simpleName}")
            }
            false
        } catch (e: Exception) {
            logEvent("Foreground service error: ${e.javaClass.simpleName}")
            false
        }
    }

    private fun acquireWifiLock() {
        runCatching {
            if (wifiLock?.isHeld == true) return
            val wm = applicationContext.getSystemService(WifiManager::class.java) ?: return
            val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                WifiManager.WIFI_MODE_FULL_LOW_LATENCY
            } else {
                @Suppress("DEPRECATION")
                WifiManager.WIFI_MODE_FULL_HIGH_PERF
            }
            wifiLock = wm.createWifiLock(mode, "litelink:ws_keepalive").apply {
                setReferenceCounted(false)
                acquire()
            }
        }
    }

    private fun releaseWifiLock() {
        runCatching {
            if (wifiLock?.isHeld == true) wifiLock?.release()
        }
        wifiLock = null
    }

    private fun closeWebSocket(reason: String) {
        wsRef.getAndSet(null)?.close(1000, reason)
    }

    fun disconnect() {
        closeWebSocket("Unpaired")
        _connected.value = false
        _pcBattery.value = null
        _pcMedia.value = PcMediaInfo()
        _pairedPc.value = null
        _pairedPcInitialized.value = true
        _lastError.value = null
        cancelPairing()
        updateStatus("Unpaired — ready to connect")
        logEvent("Disconnected from PC")
    }

    fun reconnectNow() {
        wsRef.getAndSet(null)?.cancel()
        _connected.value = false
        _lastError.value = null
        reconnectDelayMs = 2000L
        _pairedPc.value = Prefs.loadPairedPc(this)
        scope.launch { connectOnce() }
    }

    fun sendJson(obj: JSONObject): Boolean {
        return wsRef.get()?.send(obj.toString()) == true
    }

    /** Sends updated phone identity live over the active WebSocket without re-pairing. */
    fun sendDeviceInfoNow(): Boolean {
        return sendJson(JSONObject().apply {
            put("type", "device_info")
            put("name", Prefs.deviceName(this@LiteLinkService))
            put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
            put("platform", "android")
        })
    }

    fun ringPc() {
        sendJson(JSONObject().apply { put("type", "ring_pc") })
        logEvent("Ringing PC…")
    }

    fun cancelActiveTransfer(notifyPeer: Boolean = true): Boolean {
        val current = _activeTransfer.value
        val wasRunning = current != null || activeHttpCall.get() != null
        transferCancelled.set(true)
        activeHttpCall.getAndSet(null)?.cancel()
        setTransfer(null)
        if (notifyPeer && current != null) {
            sendJson(JSONObject().apply {
                put("type", "cancel_transfer")
                put("file_name", current.fileName)
            })
        }
        if (current != null) {
            logEvent(if (notifyPeer) "Cancelled transfer: ${current.fileName}" else "Transfer cancelled by PC: ${current.fileName}")
        }
        refreshNotifications()
        return wasRunning
    }

    fun sendPcMediaCommand(action: String) {
        sendJson(JSONObject().apply {
            put("type", "pc_media_command")
            put("action", action)
        })
    }

    fun checkConnectionNow() {
        val pc = Prefs.loadPairedPc(this) ?: run {
            _connected.value = false
            return
        }
        _pairedPc.value = pc
        val sent = sendJson(JSONObject().apply {
            put("type", "ping")
            put("timestamp_unix", System.currentTimeMillis() / 1000L)
        })
        if (sent) {
            sendTelemetryOnce()
            logEvent("Connection refreshed — online with ${pc.displayName}")
        } else {
            reconnectNow()
            logEvent("Reconnecting to ${pc.displayName}…")
        }
    }

    fun sendTestNotificationToPc(): Boolean {
        val item = MirroredNotifItem(
            id = "test-${System.currentTimeMillis()}",
            app = "LiteLink",
            title = "Test Notification",
            body = "Notification mirroring from ${Prefs.deviceName(this)} is working!"
        )
        recordNotifItem(item)
        return sendJson(JSONObject().apply {
            put("type", "notification")
            put("id", item.id)
            put("app", item.app)
            put("package_name", packageName)
            put("title", item.title)
            put("body", item.body)
        })
    }

    /** Pair using the 6-digit PIN displayed on the laptop/desktop app (POST /api/pair/pin). */
    fun pairWithPin(
        ip: String,
        port: Int,
        pin: String,
        onApproved: (PairedPc) -> Unit = {},
        onError: (String) -> Unit = {}
    ) {
        val cleanIp = ip.trim()
        val cleanPin = pin.filter { it.isDigit() }
        if (cleanIp.isBlank()) {
            onError("Enter your PC's IP address (or tap a PC in Nearby list first).")
            return
        }
        if (cleanPin.length != 6) {
            onError("Enter the 6-digit PIN shown on your PC.")
            return
        }
        if (_isPairing.value) return
        _isPairing.value = true
        _pairMessage.value = "Verifying PIN with $cleanIp:$port…"

        pairingJob?.cancel()
        pairingJob = scope.launch {
            try {
                val payload = JSONObject().apply {
                    put("qr_token", cleanPin)
                    put("device_id", Prefs.deviceId(this@LiteLinkService))
                    put("device_name", Prefs.deviceName(this@LiteLinkService))
                    put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
                    put("platform", "android")
                }.toString()

                val req = Request.Builder()
                    .url("http://$cleanIp:$port/api/pair/pin")
                    .post(payload.toRequestBody("application/json".toMediaType()))
                    .build()

                http.newCall(req).execute().use { r ->
                    val text = r.body?.string().orEmpty()
                    val json = runCatching { JSONObject(text) }.getOrNull()
                    if (!r.isSuccessful || json == null || !json.optBoolean("ok")) {
                        val errMsg = json?.optString("error")?.takeIf { it.isNotBlank() }
                            ?: "PIN pairing failed (HTTP ${r.code})"
                        withContext(Dispatchers.Main) { onError(errMsg) }
                        return@launch
                    }
                    val token = json.optString("token")
                    if (token.isBlank()) {
                        withContext(Dispatchers.Main) { onError("PC returned empty token. Try again.") }
                        return@launch
                    }
                    val newPaired = PairedPc(
                        deviceId = json.optString("pc_device_id"),
                        name = json.optString("pc_name", "LiteLink PC"),
                        ip = cleanIp,
                        port = port,
                        token = token
                    )
                    Prefs.savePairedPc(this@LiteLinkService, newPaired)
                    _pairedPc.value = newPaired
                    reconnectNow()
                    withContext(Dispatchers.Main) { onApproved(newPaired) }
                }
            } catch (t: Throwable) {
                val msg = "Could not reach $cleanIp:$port (${t.javaClass.simpleName}: ${t.message ?: "check Wi-Fi & Firewall"})"
                withContext(Dispatchers.Main) { onError(msg) }
            } finally {
                _pairMessage.value = ""
                _isPairing.value = false
            }
        }
    }

    fun pushClipboardNow(auto: Boolean = false): Boolean {
        val cm = getSystemService(ClipboardManager::class.java) ?: return false
        val text = runCatching {
            cm.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString()
        }.getOrNull() ?: return false
        if (text.isEmpty()) return false
        if (auto && text == lastSyncedClipboard) return false

        val pc = Prefs.loadPairedPc(this) ?: return false
        lastSyncedClipboard = text

        val sentWs = sendJson(JSONObject().apply {
            put("type", "clipboard_set")
            put("text", text)
        })
        if (!sentWs) {
            scope.launch { uploadTextToPc(pc, text) }
        } else {
            recordClipboardItem(text, "Phone")
            logEvent("Sent clipboard (${text.take(28)}${if (text.length > 28) "…" else ""})")
        }
        refreshNotifications()
        return true
    }

    /** Initiates 6-digit PIN pairing with 90s timeout, immediate 4xx handling, and double-tap guard. */
    fun startPairing(
        pc: DiscoveredPc,
        onApproved: (PairedPc) -> Unit = {},
        onError: (String) -> Unit = {}
    ) {
        if (_isPairing.value) return
        _isPairing.value = true
        _pendingPairCode.value = null
        _pairMessage.value = "Requesting pairing with ${pc.name}…"

        pairingJob?.cancel()
        pairingJob = scope.launch {
            try {
                val payload = JSONObject().apply {
                    put("device_id", Prefs.deviceId(this@LiteLinkService))
                    put("device_name", Prefs.deviceName(this@LiteLinkService))
                    put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
                    put("platform", "android")
                }.toString()

                val req = Request.Builder()
                    .url("http://${pc.ip}:${pc.port}/api/pair/request")
                    .post(payload.toRequestBody("application/json".toMediaType()))
                    .build()

                val initResp = runCatching {
                    http.newCall(req).execute().use { r ->
                        val body = r.body?.string().orEmpty()
                        if (!r.isSuccessful) {
                            val errMsg = runCatching { JSONObject(body).optString("error") }.getOrNull()
                                ?.takeIf { it.isNotBlank() }
                                ?: "Pairing rejected (HTTP ${r.code})"
                            if (r.code in 400..499) {
                                withContext(Dispatchers.Main) { onError(errMsg) }
                                return@launch
                            }
                            null
                        } else {
                            JSONObject(body)
                        }
                    }
                }.getOrNull()

                if (initResp == null) {
                    val msg = "Could not reach ${pc.name} at ${pc.ip}:${pc.port}"
                    withContext(Dispatchers.Main) { onError(msg) }
                    return@launch
                }

                val reqId = initResp.optString("request_id")
                val code = initResp.optString("verification_code")
                if (reqId.isBlank() || code.isBlank()) {
                    withContext(Dispatchers.Main) { onError("Invalid pairing response from ${pc.name}") }
                    return@launch
                }

                _pendingPairCode.value = code
                _pairMessage.value = "Approve this code on ${pc.name} (expires in 90s)"

                repeat(90) {
                    delay(1000)
                    val pollReq = Request.Builder()
                        .url("http://${pc.ip}:${pc.port}/api/pair/status/$reqId")
                        .build()
                    val statusResult = runCatching {
                        http.newCall(pollReq).execute().use { r ->
                            if (r.code in 400..499) {
                                return@use Pair(r.code, r.body?.string().orEmpty())
                            }
                            if (!r.isSuccessful) return@use null
                            Pair(r.code, r.body?.string().orEmpty())
                        }
                    }.getOrNull() ?: return@repeat

                    if (statusResult.first in 400..499) {
                        val msg = "Pairing session expired or rejected (HTTP ${statusResult.first})"
                        withContext(Dispatchers.Main) { onError(msg) }
                        return@launch
                    }

                    val statusJson = runCatching { JSONObject(statusResult.second) }.getOrNull() ?: return@repeat
                    when (statusJson.optString("status")) {
                        "approved" -> {
                            val token = statusJson.optString("token")
                            if (token.isBlank()) {
                                withContext(Dispatchers.Main) { onError("PC approved without token. Try again.") }
                                return@launch
                            }
                            val newPaired = PairedPc(
                                deviceId = statusJson.optString("pc_device_id").ifBlank { pc.deviceId },
                                name = statusJson.optString("pc_name", pc.name),
                                ip = pc.ip,
                                port = pc.port,
                                token = token
                            )
                            Prefs.savePairedPc(this@LiteLinkService, newPaired)
                            _pairedPc.value = newPaired
                            reconnectNow()
                            withContext(Dispatchers.Main) { onApproved(newPaired) }
                            return@launch
                        }
                        "rejected", "expired" -> {
                            withContext(Dispatchers.Main) { onError("Pairing ${statusJson.optString("status")} on ${pc.name}") }
                            return@launch
                        }
                        "not_found" -> {
                            withContext(Dispatchers.Main) { onError("Pairing session expired on ${pc.name}. Please try again.") }
                            return@launch
                        }
                    }
                }
                withContext(Dispatchers.Main) { onError("Pairing timed out after 90 seconds.") }
            } finally {
                _pendingPairCode.value = null
                _pairMessage.value = ""
                _isPairing.value = false
            }
        }
    }

    fun cancelPairing() {
        pairingJob?.cancel()
        pairingJob = null
        _pendingPairCode.value = null
        _pairMessage.value = ""
        _isPairing.value = false
    }

    /** Enqueues a file upload through the service scope (used by ShareReceiverActivity). */
    fun enqueueUpload(uri: Uri, fileName: String) {
        val pc = Prefs.loadPairedPc(this) ?: return
        scope.launch {
            uploadFileToPc(applicationContext, pc, uri, fileName)
        }
    }

    /** Enqueues plain-text sharing through the service scope (used by ShareReceiverActivity). */
    fun enqueueShareText(text: String) {
        val pc = Prefs.loadPairedPc(this) ?: return
        scope.launch {
            val sentWs = sendJson(JSONObject().apply {
                put("type", "clipboard_set")
                put("text", text)
            })
            if (sentWs) {
                recordClipboardItem(text, "Phone")
                logEvent("Shared text (${text.take(28)}${if (text.length > 28) "…" else ""})")
            } else {
                uploadTextToPc(pc, text)
            }
        }
    }

    private suspend fun connectLoop() {
        while (scope.isActive) {
            val pc = Prefs.loadPairedPc(this)
            if (pc != null && !_connected.value && wsRef.get() == null) {
                connectOnce()
                val wait = reconnectDelayMs
                reconnectDelayMs = (reconnectDelayMs * 2).coerceAtMost(30_000L)
                delay(wait)
            } else {
                delay(4000)
            }
        }
    }

    private fun connectOnce() {
        val pc = Prefs.loadPairedPc(this) ?: run {
            _connected.value = false
            _pairedPc.value = null
            return
        }
        if (pc.token.isBlank()) {
            _connected.value = false
            _lastError.value = "Invalid pairing token. Please pair again."
            return
        }
        _pairedPc.value = pc

        val encodedToken = URLEncoder.encode(pc.token, "UTF-8")
        val req = Request.Builder()
            .url("ws://${pc.ip}:${pc.port}/ws?token=$encodedToken")
            .build()

        var createdWs: WebSocket? = null
        val listener = object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                if (wsRef.get() !== webSocket) return
                reconnectDelayMs = 2000L
                _connected.value = true
                _lastError.value = null
                updateStatus("Synced with ${pc.displayName}")
                logEvent("Connected to ${pc.displayName}")
                sendDeviceInfoNow()
                sendTelemetryOnce()
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                if (wsRef.get() !== webSocket) return
                handleServerMessage(pc, text)
            }

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                if (!wsRef.compareAndSet(webSocket, null)) return
                _connected.value = false
                updateStatus("Reconnecting to ${pc.displayName}…")
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                if (!wsRef.compareAndSet(webSocket, null)) return
                _connected.value = false
                if (response?.code == 401) {
                    Prefs.clearPairedPc(this@LiteLinkService)
                    _pairedPc.value = null
                    _pairedPcInitialized.value = true
                    _pcBattery.value = null
                    _pcMedia.value = PcMediaInfo()
                    _lastError.value = "Pairing was revoked on PC. Please pair again."
                    updateStatus("Unpaired — please pair again")
                    logEvent("Pairing was revoked on PC")
                } else {
                    _lastError.value = "Cannot reach ${pc.ip}:${pc.port} — check same Wi-Fi & Private network"
                    updateStatus("Reconnecting to ${pc.displayName}…")
                }
            }
        }
        createdWs = http.newWebSocket(req, listener)
        val prev = wsRef.getAndSet(createdWs)
        prev?.cancel()
    }

    private fun handleServerMessage(pc: PairedPc, raw: String) {
        val msg = runCatching { JSONObject(raw) }.getOrNull() ?: return
        when (msg.optString("type")) {
            "pc_telemetry" -> {
                val pct = if (msg.isNull("battery_percent")) null else msg.optInt("battery_percent")
                _pcBattery.value = PcBatteryInfo(
                    percent = pct,
                    isCharging = msg.optBoolean("is_charging", false),
                    onAcPower = msg.optBoolean("on_ac_power", true)
                )
                refreshNotifications()
            }
            "pc_media_update" -> {
                _pcMedia.value = PcMediaInfo(
                    title = msg.optString("title", ""),
                    artist = msg.optString("artist", ""),
                    app = msg.optString("app", ""),
                    playing = msg.optBoolean("playing", false)
                )
                refreshNotifications()
            }
            "clipboard_update" -> {
                if (msg.optString("source") != Prefs.deviceName(this)) {
                    val text = msg.optString("text")
                    if (text.isEmpty() || text == lastSyncedClipboard) {
                        return
                    }
                    lastSyncedClipboard = text
                    mainHandler.post {
                        runCatching {
                            val cm = getSystemService(ClipboardManager::class.java) ?: return@runCatching
                            val current = cm.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString()
                            if (current != text) {
                                cm.setPrimaryClip(ClipData.newPlainText("LiteLink", text))
                            }
                        }
                    }
                    recordClipboardItem(text, msg.optString("source", "PC"))
                    logEvent("Clipboard from PC: ${text.take(28)}")
                    refreshNotifications()
                }
            }
            "file_offered" -> {
                val file = msg.optJSONObject("file") ?: return
                if (file.optBoolean("auto_send", false)) {
                    val name = file.optString("name")
                    logEvent("Receiving $name…")
                    scope.launch { downloadFile(pc, file.optString("id"), name) }
                }
            }
            "cancel_transfer" -> {
                cancelActiveTransfer(notifyPeer = false)
            }
            "dismiss_notification" -> {
                runCatching {
                    NotificationMirrorService.instance?.cancelNotification(msg.optString("id"))
                }
            }
            "ring_phone" -> {
                logEvent("Ring triggered by PC")
                triggerRing()
            }
            "media_command" -> handleMediaCommand(msg.optString("action"))
            "request_clipboard_push" -> pushClipboardNow()
            "unpaired" -> {
                Prefs.clearPairedPc(this)
                disconnect()
                logEvent("Unpaired by PC")
            }
        }
    }

    private fun downloadFile(pc: PairedPc, id: String, name: String) {
        transferCancelled.set(false)
        val safeName = name.replace(Regex("[\\\\/:*?\"<>|]"), "_").ifBlank { "download" }
        val req = Request.Builder()
            .url("http://${pc.ip}:${pc.port}/api/files/$id")
            .header("X-LiteLink-Token", pc.token)
            .build()

        var mediaUri: Uri? = null
        try {
            val call = uploadHttp.newCall(req)
            activeHttpCall.set(call)
            call.execute().use { resp ->
                if (!resp.isSuccessful) {
                    logEvent("Download failed (HTTP ${resp.code}): $safeName")
                    return
                }
                val total = resp.body?.contentLength() ?: -1L
                val bodyStream = resp.body?.byteStream() ?: run {
                    logEvent("Download empty: $safeName")
                    return
                }

                setTransfer(TransferProgress(safeName, "Downloading", 0L, total))

                val outStream = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    val values = ContentValues().apply {
                        put(MediaStore.Downloads.DISPLAY_NAME, safeName)
                        put(MediaStore.Downloads.MIME_TYPE, resp.header("Content-Type") ?: "application/octet-stream")
                        put(MediaStore.Downloads.RELATIVE_PATH, "Download/LiteLink")
                        put(MediaStore.Downloads.IS_PENDING, 1)
                    }
                    val uri = contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                        ?: throw IllegalStateException("MediaStore insert failed for $safeName")
                    mediaUri = uri
                    contentResolver.openOutputStream(uri)
                        ?: throw IllegalStateException("Cannot open MediaStore stream for $safeName")
                } else {
                    @Suppress("DEPRECATION")
                    val dir = File(
                        Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS),
                        "LiteLink"
                    ).apply { mkdirs() }
                    FileOutputStream(File(dir, safeName))
                }

                var received = 0L
                val buf = ByteArray(64 * 1024)
                bodyStream.use { input ->
                    outStream.use { out ->
                        var lastReport = 0L
                        while (true) {
                            if (transferCancelled.get()) {
                                throw java.io.IOException("Transfer cancelled")
                            }
                            val n = input.read(buf)
                            if (n <= 0) break
                            out.write(buf, 0, n)
                            received += n
                            val now = System.currentTimeMillis()
                            if (now - lastReport > 120 || (total > 0 && received >= total)) {
                                setTransfer(TransferProgress(safeName, "Downloading", received, total))
                                lastReport = now
                            }
                        }
                    }
                }

                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && mediaUri != null) {
                    val doneValues = ContentValues().apply {
                        put(MediaStore.Downloads.IS_PENDING, 0)
                    }
                    contentResolver.update(mediaUri!!, doneValues, null, null)
                    mediaUri = null // committed successfully
                }
                logEvent("Saved $safeName to Downloads/LiteLink")
            }
        } catch (t: Throwable) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && mediaUri != null) {
                runCatching { contentResolver.delete(mediaUri!!, null, null) }
            }
            if (transferCancelled.get()) {
                logEvent("Download cancelled: $safeName")
            } else {
                logEvent("Download error: ${t.message ?: safeName}")
            }
        } finally {
            activeHttpCall.set(null)
            setTransfer(null)
        }
    }

    private suspend fun telemetryLoop() {
        while (scope.isActive) {
            sendTelemetryOnce()
            delay(15_000)
        }
    }

    private fun sendTelemetryOnce() {
        val intent = registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val level = intent?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
        val scale = intent?.getIntExtra(BatteryManager.EXTRA_SCALE, 100) ?: 100
        val status = intent?.getIntExtra(BatteryManager.EXTRA_STATUS, -1) ?: -1
        val plugged = intent?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0
        val voltageMv = intent?.getIntExtra(BatteryManager.EXTRA_VOLTAGE, 0) ?: 0
        val tempTenths = intent?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0
        val maxCurrUa = intent?.getIntExtra("max_charging_current", 0) ?: 0
        val maxVoltUv = intent?.getIntExtra("max_charging_voltage", 0) ?: 0

        val isCharging = status == BatteryManager.BATTERY_STATUS_CHARGING ||
            status == BatteryManager.BATTERY_STATUS_FULL
        val pct = if (level >= 0 && scale > 0) (level * 100 / scale) else -1
        val tempC = if (tempTenths > 0) tempTenths / 10f else null

        val pluggedType = when (plugged) {
            BatteryManager.BATTERY_PLUGGED_AC -> "ac"
            BatteryManager.BATTERY_PLUGGED_USB -> "usb"
            BatteryManager.BATTERY_PLUGGED_WIRELESS -> "wireless"
            else -> ""
        }

        // Compute live charging wattage cleanly across OEM sign conventions.
        val bm = getSystemService(BatteryManager::class.java)
        val rawCurr = kotlin.math.abs(bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW) ?: 0)
        val amps = when {
            rawCurr > 20_000 -> rawCurr / 1_000_000f // reported in microamps
            rawCurr > 0 -> rawCurr / 1_000f          // reported in milliamps
            else -> 0f
        }
        val volts = if (voltageMv > 0) voltageMv / 1000f else 0f
        val liveWatts = if (amps > 0f && volts > 0f) amps * volts else 0f
        val maxWatts = if (maxCurrUa > 0 && maxVoltUv > 0) {
            (maxCurrUa / 1_000_000f) * (maxVoltUv / 1_000_000f)
        } else 0f
        val bestWatts = when {
            !isCharging -> null
            liveWatts >= 1.0f -> liveWatts
            maxWatts >= 1.0f -> maxWatts
            else -> null
        }

        val speed = when {
            !isCharging -> "none"
            (bestWatts != null && bestWatts >= 14.0f) -> "fast"
            (plugged == BatteryManager.BATTERY_PLUGGED_AC && maxWatts >= 14.0f) -> "fast"
            else -> "normal"
        }

        _phoneBattery.value = PhoneBatteryInfo(
            percent = pct,
            isCharging = isCharging,
            chargingSpeed = speed,
            watts = bestWatts,
            pluggedType = pluggedType,
            tempC = tempC
        )

        sendJson(JSONObject().apply {
            put("type", "telemetry")
            if (pct >= 0) put("battery_percent", pct)
            put("is_charging", isCharging)
            put("charging_speed", speed)
            if (bestWatts != null) put("charging_watts", bestWatts.toDouble())
            if (pluggedType.isNotEmpty()) put("plugged_type", pluggedType)
            if (tempC != null) put("temp_c", tempC.toDouble())
        })
    }

    private fun triggerRing() {
        runCatching {
            val uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)
            val ringtone = RingtoneManager.getRingtone(this, uri)
            ringtone?.play()
            scope.launch {
                delay(6000)
                runCatching { ringtone?.stop() }
            }
        }
        runCatching {
            val vib = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                getSystemService(VibratorManager::class.java)?.defaultVibrator
            } else {
                @Suppress("DEPRECATION")
                getSystemService(Vibrator::class.java)
            }
            vib?.vibrate(VibrationEffect.createOneShot(1500, VibrationEffect.DEFAULT_AMPLITUDE))
        }
    }

    private fun handleMediaCommand(action: String) {
        val normalized = action.trim().lowercase()
        mainHandler.post {
            val am = getSystemService(AudioManager::class.java) ?: return@post
            val maxVol = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
            val before = am.getStreamVolume(AudioManager.STREAM_MUSIC)
            val step = (maxVol / 15).coerceAtLeast(1)
            val flags = AudioManager.FLAG_SHOW_UI

            fun tryAdjust(dir: Int): Pair<Int, Throwable?> {
                val err = runCatching {
                    am.adjustStreamVolume(AudioManager.STREAM_MUSIC, dir, flags)
                }.exceptionOrNull()
                return Pair(am.getStreamVolume(AudioManager.STREAM_MUSIC), err)
            }

            fun trySet(target: Int): Pair<Int, Throwable?> {
                val clamped = target.coerceIn(0, maxVol)
                val err = runCatching {
                    am.setStreamVolume(AudioManager.STREAM_MUSIC, clamped, flags)
                }.exceptionOrNull()
                return Pair(am.getStreamVolume(AudioManager.STREAM_MUSIC), err)
            }

            fun sendAudioFeedback(ok: Boolean, msg: String) {
                logEvent(msg)
                sendJson(JSONObject().apply {
                    put("type", "audio_feedback")
                    put("ok", ok)
                    put("message", msg)
                })
            }

            fun applyVolumeChange(target: Int, adjustDir: Int, label: String) {
                if (am.isVolumeFixed) {
                    sendAudioFeedback(false, "Phone output volume is fixed")
                    return
                }
                val (firstAfter, firstErr) = if (maxVol > 30) {
                    trySet(target)
                } else {
                    tryAdjust(adjustDir)
                }
                val expectedBoundary = (adjustDir == AudioManager.ADJUST_RAISE && before >= maxVol) ||
                    (adjustDir == AudioManager.ADJUST_LOWER && before <= 0)
                val secondPair = if (firstAfter != before || expectedBoundary) {
                    Pair(firstAfter, firstErr)
                } else {
                    // OEM fallback: swap between adjustStreamVolume and setStreamVolume.
                    val (altAfter, altErr) = if (maxVol > 30) {
                        tryAdjust(adjustDir)
                    } else {
                        trySet(target)
                    }
                    Pair(altAfter, altErr ?: firstErr)
                }
                var after = secondPair.first
                var err = secondPair.second
                if (after == before && !expectedBoundary) {
                    // Third fallback: route through active MediaSession controller if granted Notification Access.
                    if (NotificationMirrorService.tryControlActiveMedia(this@LiteLinkService, normalized)) {
                        after = am.getStreamVolume(AudioManager.STREAM_MUSIC)
                    }
                }
                if (after == before && !expectedBoundary) {
                    val reason = err?.javaClass?.simpleName
                        ?: "Android 16 background audio limit (CONTROL_AUDIO: foreground)"
                    sendAudioFeedback(false, "Volume blocked: $reason")
                } else {
                    sendAudioFeedback(true, "Phone volume $label: $after/$maxVol")
                }
            }

            when (normalized) {
                "vol_up", "volume_up" -> {
                    applyVolumeChange(before + step, AudioManager.ADJUST_RAISE, "up")
                }
                "vol_down", "volume_down" -> {
                    applyVolumeChange(before - step, AudioManager.ADJUST_LOWER, "down")
                }
                "mute" -> {
                    val isMuted = runCatching { am.isStreamMute(AudioManager.STREAM_MUSIC) }
                        .getOrDefault(false) || before == 0
                    if (!isMuted) {
                        savedMusicVolume = before
                        val (after, err) = trySet(0).let { res ->
                            if (res.first == 0) res else tryAdjust(AudioManager.ADJUST_MUTE)
                        }
                        if (after > 0) {
                            val reason = err?.javaClass?.simpleName ?: "Android 16 background audio limit"
                            sendAudioFeedback(false, "Mute blocked: $reason")
                        } else {
                            sendAudioFeedback(true, "Phone audio muted")
                        }
                    } else {
                        val restore = if (savedMusicVolume > 0) {
                            savedMusicVolume
                        } else {
                            (maxVol / 3).coerceAtLeast(1)
                        }
                        savedMusicVolume = -1
                        val (after, err) = tryAdjust(AudioManager.ADJUST_UNMUTE).let { res ->
                            if (res.first > 0) res else trySet(restore)
                        }
                        if (after == 0) {
                            val reason = err?.javaClass?.simpleName ?: "Android 16 background audio limit"
                            sendAudioFeedback(false, "Unmute blocked: $reason")
                        } else {
                            sendAudioFeedback(true, "Phone audio unmuted ($after/$maxVol)")
                        }
                    }
                }
                "play_pause" -> {
                    if (!NotificationMirrorService.tryControlActiveMedia(this@LiteLinkService, "play_pause")) {
                        dispatchMediaKey(am, KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE)
                    }
                }
                "next" -> {
                    if (!NotificationMirrorService.tryControlActiveMedia(this@LiteLinkService, "next")) {
                        dispatchMediaKey(am, KeyEvent.KEYCODE_MEDIA_NEXT)
                    }
                }
                "prev" -> {
                    if (!NotificationMirrorService.tryControlActiveMedia(this@LiteLinkService, "prev")) {
                        dispatchMediaKey(am, KeyEvent.KEYCODE_MEDIA_PREVIOUS)
                    }
                }
            }
        }
    }

    private fun dispatchMediaKey(am: AudioManager, code: Int) {
        runCatching {
            am.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
            am.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
        }
    }

    private fun ensureChannel() {
        val nm = getSystemService(NotificationManager::class.java)
        val syncCh = NotificationChannel(CHANNEL_ID, "LiteLink Sync & Quick Hub", NotificationManager.IMPORTANCE_LOW).apply {
            description = "Persistent connection status, transfer progress, and quick controls"
            setShowBadge(false)
        }
        val mediaCh = NotificationChannel(MEDIA_CHANNEL_ID, "PC Media Remote", NotificationManager.IMPORTANCE_LOW).apply {
            description = "Playback controls shown automatically when your PC plays media"
            setShowBadge(false)
        }
        nm.createNotificationChannel(syncCh)
        nm.createNotificationChannel(mediaCh)
    }

    private fun appLabel(): String = runCatching {
        applicationInfo.loadLabel(packageManager).toString()
    }.getOrDefault("LiteLink")

    private fun openAppIntent(openAction: String, requestCode: Int): PendingIntent {
        val intent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra(EXTRA_OPEN_ACTION, openAction)
        }
        return PendingIntent.getActivity(
            this,
            requestCode,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
    }

    private fun serviceActionIntent(action: String, requestCode: Int): PendingIntent {
        val intent = Intent(this, LiteLinkService::class.java).apply {
            this.action = action
        }
        return PendingIntent.getService(
            this,
            requestCode,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
    }

    private fun pushClipActionIntent(requestCode: Int): PendingIntent {
        val intent = Intent(this, NotificationActionActivity::class.java).apply {
            action = ACTION_PUSH_CLIPBOARD
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK
        }
        return PendingIntent.getActivity(
            this,
            requestCode,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
    }

    private fun makeAction(iconRes: Int, label: String, pi: PendingIntent): Notification.Action =
        Notification.Action.Builder(Icon.createWithResource(this, iconRes), label, pi).build()

    private fun onTransferUpdated(progress: TransferProgress?) {
        val now = System.currentTimeMillis()
        if (progress != null && progress.totalBytes > 0 && progress.transferredBytes < progress.totalBytes) {
            if (now - lastTransferNotifMs < 400L) return
        }
        lastTransferNotifMs = now
        refreshNotifications()
    }

    fun refreshNotifications() {
        runCatching {
            val nm = getSystemService(NotificationManager::class.java)
            nm.notify(NOTIF_ID, buildStatusNotification(lastStatusText))
            updateMediaNotification(nm)
        }
    }

    private fun cancelMediaNotification() {
        runCatching {
            getSystemService(NotificationManager::class.java).cancel(MEDIA_NOTIF_ID)
        }
    }

    private fun updateMediaNotification(nm: NotificationManager) {
        val media = _pcMedia.value
        val paired = _pairedPc.value
        val isConnected = _connected.value
        if (!Prefs.notifMediaControls(this) || paired == null || !isConnected || media.title.isBlank()) {
            nm.cancel(MEDIA_NOTIF_ID)
            return
        }

        val subtitle = listOf(media.artist, media.app)
            .filter { it.isNotBlank() }
            .joinToString(" • ")
            .ifBlank { paired.displayName }

        val playPauseIcon = if (media.playing) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play
        val playPauseLabel = if (media.playing) "Pause" else "Play"

        val notif = Notification.Builder(this, MEDIA_CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(media.title)
            .setContentText(subtitle)
            .setSubText("PC Media • ${paired.displayName}")
            .setGroup(GROUP_KEY)
            .setOnlyAlertOnce(true)
            .setContentIntent(openAppIntent(OPEN_HOME, 200))
            .addAction(makeAction(android.R.drawable.ic_media_previous, "Prev", serviceActionIntent(ACTION_MEDIA_PREV, 201)))
            .addAction(makeAction(playPauseIcon, playPauseLabel, serviceActionIntent(ACTION_MEDIA_PLAY_PAUSE, 202)))
            .addAction(makeAction(android.R.drawable.ic_media_next, "Next", serviceActionIntent(ACTION_MEDIA_NEXT, 203)))
            .setStyle(Notification.BigTextStyle().bigText("$subtitle\nTap Prev / $playPauseLabel / Next to control ${paired.displayName}"))
            .build()

        nm.notify(MEDIA_NOTIF_ID, notif)
    }

    private fun buildStatusNotification(text: String): Notification {
        lastStatusText = text
        val paired = _pairedPc.value
        val isConnected = _connected.value
        val transfer = _activeTransfer.value
        val pcBat = _pcBattery.value
        val phoneBat = _phoneBattery.value
        val media = _pcMedia.value
        val lastClip = _clipboardHistory.value.firstOrNull()
        val label = appLabel()

        val title = when {
            transfer != null -> "${transfer.direction} ${transfer.fileName}"
            paired == null -> "$label • Not paired"
            isConnected -> {
                val batSuffix = pcBat?.percent?.let { " • PC $it%" }.orEmpty()
                "$label • ${paired.displayName}$batSuffix"
            }
            else -> "$label • Offline"
        }

        val compactText = when {
            transfer != null && transfer.totalBytes > 0 -> {
                val pct = (transfer.percent * 100f).toInt().coerceIn(0, 100)
                "$pct% complete"
            }
            transfer != null -> "Transferring…"
            paired == null -> "Tap Pair PC to connect over Wi-Fi"
            isConnected && media.title.isNotBlank() -> {
                val appPart = if (media.app.isNotBlank()) " • ${media.app}" else ""
                "♪ ${media.title}$appPart"
            }
            isConnected -> {
                val pcState = when {
                    pcBat?.isCharging == true -> "PC Charging"
                    pcBat?.onAcPower == true -> "PC on AC"
                    else -> "Ready"
                }
                "Connected • $pcState"
            }
            else -> text
        }

        val openTarget = if (paired == null) OPEN_CONNECT else OPEN_HOME
        val builder = Notification.Builder(this, CHANNEL_ID)
            .setContentTitle(title)
            .setContentText(compactText)
            .setSmallIcon(android.R.drawable.stat_notify_sync)
            .setGroup(GROUP_KEY)
            .setOnlyAlertOnce(true)
            .setOngoing(true)
            .setContentIntent(openAppIntent(openTarget, 100))

        if (transfer != null) {
            if (transfer.totalBytes > 0) {
                val pct = (transfer.percent * 100f).toInt().coerceIn(0, 100)
                builder.setProgress(100, pct, false)
            } else {
                builder.setProgress(100, 0, true)
            }
        }

        val details = buildList {
            if (paired != null) {
                val pcState = if (isConnected) "Online (${paired.ip}:${paired.port})" else "Offline — $text"
                add("PC: ${paired.displayName} — $pcState")
            }
            if (isConnected && pcBat?.percent != null) {
                val charge = if (pcBat.isCharging) "Charging" else if (pcBat.onAcPower) "AC" else "Battery"
                add("PC Battery: ${pcBat.percent}% ($charge)")
            }
            if (phoneBat.percent >= 0) {
                val speed = when {
                    !phoneBat.isCharging -> "On Battery"
                    phoneBat.chargingSpeed == "fast" -> "Fast Charging"
                    else -> "Charging"
                }
                val watt = phoneBat.watts?.takeIf { it >= 1f }?.let { " • ${it.toInt()}W" }.orEmpty()
                add("Phone Battery: ${phoneBat.percent}% ($speed$watt)")
            }
            if (isConnected && media.title.isNotBlank()) {
                val artistPart = if (media.artist.isNotBlank()) " — ${media.artist}" else ""
                add("Now Playing: ${media.title}$artistPart")
            }
            if (lastClip != null) {
                val preview = lastClip.text.replace(Regex("\\s+"), " ").take(56)
                add("Clipboard (${lastClip.source}): $preview")
            }
        }
        if (details.isNotEmpty()) {
            builder.setStyle(Notification.BigTextStyle().bigText(details.joinToString("\n")))
        }

        if (transfer != null) {
            builder.addAction(
                makeAction(android.R.drawable.ic_menu_close_clear_cancel, "Cancel", serviceActionIntent(ACTION_CANCEL_TRANSFER, 108))
            )
        } else if (Prefs.notifQuickActions(this)) {
            when {
                paired == null -> {
                    builder.addAction(
                        makeAction(android.R.drawable.ic_menu_add, "Pair PC", openAppIntent(OPEN_CONNECT, 104))
                    )
                }
                isConnected -> {
                    builder.addAction(
                        makeAction(android.R.drawable.ic_menu_edit, "Push Clip", pushClipActionIntent(101))
                    )
                    builder.addAction(
                        makeAction(android.R.drawable.ic_menu_upload, "Send File", openAppIntent(OPEN_SEND_FILE, 102))
                    )
                    builder.addAction(
                        makeAction(android.R.drawable.ic_lock_idle_alarm, "Ring PC", serviceActionIntent(ACTION_RING_PC, 103))
                    )
                }
                else -> {
                    builder.addAction(
                        makeAction(android.R.drawable.stat_notify_sync, "Reconnect", serviceActionIntent(ACTION_RECONNECT, 105))
                    )
                    builder.addAction(
                        makeAction(android.R.drawable.ic_menu_add, "Connect", openAppIntent(OPEN_CONNECT, 106))
                    )
                    builder.addAction(
                        makeAction(android.R.drawable.ic_popup_sync, "Refresh", serviceActionIntent(ACTION_REFRESH, 107))
                    )
                }
            }
        }

        return builder.build()
    }

    private fun updateStatus(text: String) {
        lastStatusText = text
        refreshNotifications()
    }
}
