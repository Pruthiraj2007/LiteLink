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
import android.content.res.Configuration
import android.graphics.drawable.Icon
import dev.litelink.android.core.BatteryStyle
import dev.litelink.android.core.PcBatteryRenderer
import android.media.AudioManager
import android.media.RingtoneManager
import android.net.ConnectivityManager
import android.net.Network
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
import android.view.KeyEvent
import androidx.core.app.NotificationManagerCompat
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
import java.security.MessageDigest
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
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

data class TransferHandle(
    val transferId: String,
    val originalName: String,
    @Volatile var savedName: String? = null,
    @Volatile var remoteFileId: String? = null,
    val direction: String, // "Uploading" | "Downloading"
    val cancelled: AtomicBoolean = AtomicBoolean(false),
    val callRef: AtomicReference<okhttp3.Call?> = AtomicReference(null),
    @Volatile var progress: TransferProgress,
    val startedAtNanos: Long = System.nanoTime()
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
    private var networkCallback: ConnectivityManager.NetworkCallback? = null
    private var discoveryListenJob: Job? = null
    private var discoveryBroadcastJob: Job? = null
    private var pairingJob: Job? = null

    @Volatile
    private var lastNetworkHandle: Long = -1L

    @Volatile
    private var isShuttingDown: Boolean = false

    @Volatile
    private var reconnectDelayMs = 2000L

    @Volatile
    private var savedMusicVolume: Int = -1

    @Volatile
    private var lastStatusText: String = "Ready — searching for your PC"

    @Volatile
    private var lastTransferNotifMs: Long = 0L

    companion object {
        private const val CHANNEL_ID = "litelink_sync"
        private const val MEDIA_CHANNEL_ID = "litelink_pc_media"
        private const val NOTIF_ID = 1001
        const val MEDIA_NOTIF_ID = 1002
        const val MAX_CLIPBOARD_BYTES = 512 * 1024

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

        private val activeTransfers = ConcurrentHashMap<String, TransferHandle>()

        @Volatile
        private var lastSyncedClipboard: String? = null

        @Volatile
        private var lastSyncedClipboardHash: String? = null

        private fun newTransferId(): String = "tx-" + UUID.randomUUID().toString()

        private fun urlHost(host: String): String = if (host.contains(':')) "[$host]" else host

        private fun sha256Hex(text: String): String {
            val digest = MessageDigest.getInstance("SHA-256").digest(text.toByteArray(Charsets.UTF_8))
            return digest.joinToString("") { "%02x".format(it) }
        }

        private fun rememberSyncedClipboard(text: String) {
            lastSyncedClipboard = text
            lastSyncedClipboardHash = runCatching { sha256Hex(text) }.getOrNull()
        }

        private fun isSameAsLastSyncedClipboard(text: String): Boolean {
            if (text == lastSyncedClipboard) return true
            val prevHash = lastSyncedClipboardHash ?: return false
            return runCatching { sha256Hex(text) == prevHash }.getOrDefault(false)
        }

        internal fun sanitizeFileName(raw: String): String {
            val stripped = raw
                .replace(Regex("[\\u0000-\\u001F\\u007F]"), "")
                .replace(Regex("[\\\\/:*?\"<>|]"), "_")
                .replace("..", "_")
                .trim { it <= ' ' || it == '.' }
            if (stripped.isBlank()) return "download"
            if (stripped.length <= 180) return stripped
            val dot = stripped.lastIndexOf('.')
            if (dot > 0 && stripped.length - dot <= 16) {
                val ext = stripped.substring(dot)
                val stem = stripped.substring(0, 180 - ext.length).trimEnd { it <= ' ' || it == '.' }
                return if (stem.isNotBlank()) stem + ext else stripped.take(180)
            }
            return stripped.take(180).trimEnd { it <= ' ' || it == '.' }.ifBlank { "download" }
        }

        private fun refreshActiveTransferFlow() {
            val primary = activeTransfers.values.maxByOrNull { it.startedAtNanos }?.progress
            _activeTransfer.value = primary
            activeInstance?.onTransferUpdated(primary)
        }

        private fun registerTransfer(handle: TransferHandle) {
            activeTransfers[handle.transferId] = handle
            refreshActiveTransferFlow()
        }

        private fun updateTransferProgress(transferId: String, progress: TransferProgress) {
            activeTransfers[transferId]?.let { handle ->
                handle.progress = progress
                refreshActiveTransferFlow()
            }
        }

        private fun unregisterTransfer(transferId: String) {
            activeTransfers.remove(transferId)
            refreshActiveTransferFlow()
        }

        private fun cancelHandle(handle: TransferHandle, notifyPeer: Boolean, reason: String) {
            val firstCancel = handle.cancelled.compareAndSet(false, true)
            handle.callRef.getAndSet(null)?.cancel()
            activeTransfers.remove(handle.transferId, handle)
            if (firstCancel && notifyPeer) {
                val nameForPeer = handle.savedName?.takeIf { it.isNotBlank() } ?: handle.originalName
                activeInstance?.sendJson(JSONObject().apply {
                    put("type", "cancel_transfer")
                    put("transfer_id", handle.transferId)
                    put("file_name", nameForPeer)
                })
            }
            if (firstCancel) {
                logEvent("$reason: ${handle.savedName ?: handle.originalName}")
            }
        }

        fun cancelTransferStatic() {
            val snapshot = activeTransfers.values.toList()
            for (handle in snapshot) {
                cancelHandle(handle, notifyPeer = false, reason = "Cancelled transfer")
            }
            refreshActiveTransferFlow()
        }

        fun cancelStaleMediaNotification(ctx: Context) {
            runCatching {
                ctx.getSystemService(NotificationManager::class.java)?.cancel(MEDIA_NOTIF_ID)
            }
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

        fun removeNotifItem(id: String) {
            if (id.isBlank()) return
            val next = _mirroredNotifs.value.filterNot { it.id == id }
            if (next.size != _mirroredNotifs.value.size) {
                _mirroredNotifs.value = next
            }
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

        fun start(ctx: Context): Boolean {
            return try {
                val intent = Intent(ctx, LiteLinkService::class.java)
                ctx.startForegroundService(intent)
                true
            } catch (e: IllegalStateException) {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
                    e is ForegroundServiceStartNotAllowedException
                ) {
                    logEvent("Background sync paused — open LiteLink to reconnect")
                } else {
                    logEvent("Background sync start deferred: ${e.javaClass.simpleName}")
                }
                false
            } catch (e: SecurityException) {
                logEvent("Background sync blocked by system policy")
                false
            } catch (e: Throwable) {
                logEvent("Background sync start error: ${e.javaClass.simpleName}")
                false
            }
        }

        fun hasNotificationAccess(ctx: Context): Boolean {
            return runCatching {
                NotificationManagerCompat.getEnabledListenerPackages(ctx).contains(ctx.packageName)
            }.getOrDefault(false)
        }

        fun logEvent(msg: String) {
            val next = (listOf(msg) + _recentEvents.value).take(12)
            _recentEvents.value = next
        }

        /** Shared streaming RequestBody used by both MainActivity and ShareReceiverActivity. */
        fun streamingFileBody(
            ctx: Context,
            uri: Uri,
            fileName: String,
            transferId: String? = null
        ): RequestBody {
            val totalSize = runCatching {
                ctx.contentResolver.openAssetFileDescriptor(uri, "r")?.use { it.length }
            }.getOrNull()?.takeIf { it >= 0L } ?: -1L
            val handle = transferId?.let { activeTransfers[it] }

            return object : RequestBody() {
                override fun contentType() = "application/octet-stream".toMediaType()
                override fun contentLength() = totalSize
                override fun isOneShot(): Boolean = true
                override fun writeTo(sink: BufferedSink) {
                    val buf = ByteArray(64 * 1024)
                    var sent = 0L
                    var lastReport = 0L
                    val initial = TransferProgress(fileName, "Uploading", 0L, totalSize)
                    if (transferId != null) updateTransferProgress(transferId, initial) else setTransfer(initial)
                    ctx.contentResolver.openInputStream(uri)?.use { input ->
                        while (true) {
                            if (handle?.cancelled?.get() == true) {
                                throw java.io.IOException("Transfer cancelled")
                            }
                            val n = input.read(buf)
                            if (n <= 0) break
                            sink.write(buf, 0, n)
                            sent += n
                            val now = System.currentTimeMillis()
                            if (now - lastReport > 120 || (totalSize > 0 && sent >= totalSize)) {
                                val next = TransferProgress(fileName, "Uploading", sent, totalSize)
                                if (transferId != null) updateTransferProgress(transferId, next) else setTransfer(next)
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
            val transferId = newTransferId()
            val handle = TransferHandle(
                transferId = transferId,
                originalName = fileName,
                direction = "Uploading",
                progress = TransferProgress(fileName, "Uploading", 0L, -1L)
            )
            registerTransfer(handle)
            try {
                val encoded = URLEncoder.encode(fileName, "UTF-8")
                val body = streamingFileBody(ctx, uri, fileName, transferId)
                val req = Request.Builder()
                    .url("http://${urlHost(pc.ip)}:${pc.port}/api/upload?name=$encoded")
                    .header("X-LiteLink-Token", pc.token)
                    .header("X-Transfer-Id", transferId)
                    .put(body)
                    .build()
                val call = uploadHttp.newCall(req)
                handle.callRef.set(call)
                if (handle.cancelled.get()) {
                    call.cancel()
                    return@withContext Result.failure(IllegalStateException("Transfer cancelled"))
                }
                call.execute().use { resp ->
                    val respText = resp.body?.string().orEmpty()
                    val respJson = runCatching { JSONObject(respText) }.getOrNull()
                    respJson?.optString("saved_name")?.trim()?.ifBlank { null }?.let {
                        handle.savedName = it
                    }
                    respJson?.optString("transfer_id")?.trim()?.ifBlank { null }?.let { serverTid ->
                        if (serverTid != handle.transferId) {
                            handle.remoteFileId = serverTid
                        }
                    }
                    if (handle.cancelled.get() || resp.code == 409) {
                        logEvent("Upload cancelled: ${handle.savedName ?: fileName}")
                        Result.failure(IllegalStateException("Transfer cancelled"))
                    } else if (!resp.isSuccessful) {
                        val err = "Upload failed (HTTP ${resp.code}): $fileName"
                        logEvent(err)
                        Result.failure(IllegalStateException(err))
                    } else {
                        logEvent("Sent file: ${handle.savedName ?: fileName}")
                        Result.success(Unit)
                    }
                }
            } catch (t: Throwable) {
                if (handle.cancelled.get()) {
                    logEvent("Upload cancelled: ${handle.savedName ?: fileName}")
                    Result.failure(IllegalStateException("Transfer cancelled"))
                } else {
                    val err = "Upload failed: ${t.message ?: fileName}"
                    logEvent(err)
                    Result.failure(t)
                }
            } finally {
                handle.callRef.set(null)
                unregisterTransfer(transferId)
            }
        }

        /** Sends plain text to the PC clipboard endpoint (used by ShareReceiverActivity and NotificationActionActivity). */
        suspend fun uploadTextToPc(pc: PairedPc, text: String): Result<Unit> = withContext(Dispatchers.IO) {
            if (text.isEmpty()) {
                return@withContext Result.failure(IllegalArgumentException("Clipboard is empty"))
            }
            if (text.toByteArray(Charsets.UTF_8).size > MAX_CLIPBOARD_BYTES) {
                logEvent("Clipboard text too large (max 512 KB)")
                return@withContext Result.failure(IllegalArgumentException("Clipboard exceeds 512 KB limit"))
            }
            val prevText = lastSyncedClipboard
            val prevHash = lastSyncedClipboardHash
            rememberSyncedClipboard(text)
            runCatching {
                val payload = JSONObject().apply { put("text", text) }.toString()
                val req = Request.Builder()
                    .url("http://${urlHost(pc.ip)}:${pc.port}/api/clipboard")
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
                lastSyncedClipboard = prevText
                lastSyncedClipboardHash = prevHash
                logEvent("Failed to share text: ${err.message ?: "unknown"}")
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        isShuttingDown = false
        activeInstance = this
        _pairedPc.value = Prefs.loadPairedPc(this)
        _pairedPcInitialized.value = true
        ensureChannel()
        if (!startForegroundWithType("Ready — searching for your PC")) {
            stopSelf()
            return
        }
        registerNetworkCallback()
        ensureDiscoveryLoops()
        scope.launch { connectLoop() }
        scope.launch { telemetryLoop() }
    }

    private fun ensureDiscoveryLoops() {
        if (isShuttingDown) return
        if (discoveryListenJob?.isActive != true) {
            discoveryListenJob = scope.launch { DiscoveryClient.listenLoop(applicationContext) }
        }
        if (discoveryBroadcastJob?.isActive != true) {
            discoveryBroadcastJob = scope.launch { DiscoveryClient.broadcastLoop(applicationContext) }
        }
    }

    private fun registerNetworkCallback() {
        val cm = applicationContext.getSystemService(ConnectivityManager::class.java) ?: return
        val cb = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                val changed = lastNetworkHandle != -1L && lastNetworkHandle != network.networkHandle
                lastNetworkHandle = network.networkHandle
                if (isShuttingDown) return
                val pc = Prefs.loadPairedPc(this@LiteLinkService) ?: return
                if (changed || !_connected.value) {
                    reconnectDelayMs = 2000L
                    _pairedPc.value = pc
                    reconnectNow()
                }
            }

            override fun onLost(network: Network) {
                if (network.networkHandle == lastNetworkHandle) {
                    lastNetworkHandle = -1L
                    if (!_connected.value) {
                        updateWifiLock()
                    }
                }
            }
        }
        runCatching {
            cm.registerDefaultNetworkCallback(cb)
            networkCallback = cb
        }
    }

    private fun unregisterNetworkCallback() {
        val cb = networkCallback ?: return
        networkCallback = null
        val cm = applicationContext.getSystemService(ConnectivityManager::class.java) ?: return
        runCatching { cm.unregisterNetworkCallback(cb) }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        isShuttingDown = false
        _pairedPc.value = Prefs.loadPairedPc(this)
        _pairedPcInitialized.value = true
        ensureDiscoveryLoops()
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
            isShuttingDown = true
            cancelAllActiveTransfers(notifyPeer = false)
            closeWebSocket("App closed")
            releaseWifiLock()
            cancelMediaNotification()
            ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
        super.onTaskRemoved(rootIntent)
    }

    /** Android 15/16 (API 35+) dataSync foreground service timeout handler. */
    override fun onTimeout(startId: Int, fgsType: Int) {
        isShuttingDown = true
        logEvent("Background sync paused (Android limit)")
        cancelAllActiveTransfers(notifyPeer = false)
        closeWebSocket("FGS timeout")
        releaseWifiLock()
        cancelMediaNotification()
        runCatching { ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE) }
        runCatching {
            getSystemService(NotificationManager::class.java)?.notify(NOTIF_ID, buildPausedNotification())
        }
        stopSelf(startId)
    }

    override fun onDestroy() {
        isShuttingDown = true
        activeInstance = null
        pairingJob?.cancel()
        unregisterNetworkCallback()
        _connected.value = false
        cancelAllActiveTransfers(notifyPeer = false)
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

    private fun updateWifiLock() {
        if (isShuttingDown) {
            releaseWifiLock()
            return
        }
        if (_connected.value || activeTransfers.isNotEmpty()) {
            acquireWifiLock()
        } else {
            releaseWifiLock()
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
        cancelAllActiveTransfers(notifyPeer = false)
        closeWebSocket("Unpaired")
        _connected.value = false
        _pcBattery.value = null
        _pcMedia.value = PcMediaInfo()
        _pairedPc.value = null
        _pairedPcInitialized.value = true
        _lastError.value = null
        cancelPairing()
        releaseWifiLock()
        cancelMediaNotification()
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

    private fun cancelAllActiveTransfers(notifyPeer: Boolean): Boolean {
        val snapshot = activeTransfers.values.toList()
        if (snapshot.isEmpty()) return false
        val reason = if (notifyPeer) "Cancelled transfer" else "Transfer cancelled"
        for (handle in snapshot) {
            cancelHandle(handle, notifyPeer = notifyPeer, reason = reason)
        }
        refreshActiveTransferFlow()
        return true
    }

    fun cancelTransferById(transferId: String, notifyPeer: Boolean = true): Boolean {
        val handle = activeTransfers[transferId] ?: return false
        val reason = if (notifyPeer) "Cancelled transfer" else "Transfer cancelled by PC"
        cancelHandle(handle, notifyPeer = notifyPeer, reason = reason)
        refreshActiveTransferFlow()
        if (!isShuttingDown) refreshNotifications()
        return true
    }

    fun cancelTransferFromPeer(transferId: String?, fileName: String?): Boolean {
        val tid = transferId?.trim().orEmpty()
        val fname = fileName?.trim().orEmpty()
        // Never treat missing/empty transfer_id and file_name as wildcard cancel.
        if (tid.isEmpty() && fname.isEmpty()) {
            logEvent("Ignored empty cancel_transfer message")
            return false
        }
        val matches = if (tid.isNotEmpty()) {
            activeTransfers.values.filter {
                it.transferId == tid || (it.remoteFileId != null && it.remoteFileId == tid)
            }
        } else {
            activeTransfers.values.filter {
                it.originalName == fname || (it.savedName != null && it.savedName == fname)
            }
        }
        if (matches.isEmpty()) return false
        for (handle in matches) {
            cancelHandle(handle, notifyPeer = false, reason = "Transfer cancelled by PC")
        }
        refreshActiveTransferFlow()
        if (!isShuttingDown) refreshNotifications()
        return true
    }

    fun cancelActiveTransfer(notifyPeer: Boolean = true): Boolean {
        val cancelledAny = cancelAllActiveTransfers(notifyPeer = notifyPeer)
        if (!isShuttingDown) refreshNotifications()
        return cancelledAny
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
        val parsed = DiscoveryClient.parseHostAndPort(ip, port)
        if (parsed == null) {
            onError("Enter a valid PC IP address and port (1–65535).")
            return
        }
        val (cleanIp, targetPort) = parsed
        val cleanPin = pin.filter { it.isDigit() }
        if (cleanPin.length != 6) {
            onError("Enter the 6-digit PIN shown on your PC.")
            return
        }
        if (_isPairing.value) return
        _isPairing.value = true
        _pairMessage.value = "Verifying PIN with $cleanIp:$targetPort…"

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
                    .url("http://${urlHost(cleanIp)}:$targetPort/api/pair/pin")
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
                        port = targetPort,
                        token = token
                    )
                    Prefs.savePairedPc(this@LiteLinkService, newPaired)
                    _pairedPc.value = newPaired
                    reconnectNow()
                    withContext(Dispatchers.Main) { onApproved(newPaired) }
                }
            } catch (t: Throwable) {
                val msg = "Could not reach $cleanIp:$targetPort (${t.javaClass.simpleName}: ${t.message ?: "check Wi-Fi & Firewall"})"
                withContext(Dispatchers.Main) { onError(msg) }
            } finally {
                _pairMessage.value = ""
                _isPairing.value = false
            }
        }
    }

    suspend fun pushClipboardTextResult(text: String, auto: Boolean = false): Result<Unit> {
        if (text.isEmpty()) {
            return Result.failure(IllegalArgumentException("Clipboard is empty"))
        }
        if (text.toByteArray(Charsets.UTF_8).size > MAX_CLIPBOARD_BYTES) {
            logEvent("Clipboard text too large (max 512 KB)")
            return Result.failure(IllegalArgumentException("Clipboard exceeds 512 KB limit"))
        }
        if (auto && isSameAsLastSyncedClipboard(text)) {
            return Result.success(Unit)
        }
        val pc = Prefs.loadPairedPc(this)
            ?: return Result.failure(IllegalStateException("Pair a PC first"))
        val prevText = lastSyncedClipboard
        val prevHash = lastSyncedClipboardHash
        rememberSyncedClipboard(text)
        val sentWs = if (_connected.value) {
            sendJson(JSONObject().apply {
                put("type", "clipboard_set")
                put("text", text)
            })
        } else {
            false
        }
        if (sentWs) {
            recordClipboardItem(text, "Phone")
            logEvent("Sent clipboard (${text.take(28)}${if (text.length > 28) "…" else ""})")
            refreshNotifications()
            return Result.success(Unit)
        }
        lastSyncedClipboard = prevText
        lastSyncedClipboardHash = prevHash
        val res = uploadTextToPc(pc, text)
        refreshNotifications()
        return res
    }

    fun pushClipboardNow(auto: Boolean = false): Boolean {
        val cm = getSystemService(ClipboardManager::class.java) ?: return false
        val text = runCatching {
            cm.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString()
        }.getOrNull() ?: return false
        if (text.isEmpty()) return false
        if (text.toByteArray(Charsets.UTF_8).size > MAX_CLIPBOARD_BYTES) {
            logEvent("Clipboard text too large (max 512 KB)")
            return false
        }
        if (auto && isSameAsLastSyncedClipboard(text)) return false

        val pc = Prefs.loadPairedPc(this) ?: return false
        val prevText = lastSyncedClipboard
        val prevHash = lastSyncedClipboardHash
        rememberSyncedClipboard(text)

        val sentWs = if (_connected.value) {
            sendJson(JSONObject().apply {
                put("type", "clipboard_set")
                put("text", text)
            })
        } else {
            false
        }
        if (!sentWs) {
            lastSyncedClipboard = prevText
            lastSyncedClipboardHash = prevHash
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

                val req = runCatching {
                    Request.Builder()
                        .url("http://${urlHost(pc.ip)}:${pc.port}/api/pair/request")
                        .post(payload.toRequestBody("application/json".toMediaType()))
                        .build()
                }.getOrElse {
                    withContext(Dispatchers.Main) { onError("Invalid address: ${pc.ip}:${pc.port}") }
                    return@launch
                }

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
                        .url("http://${urlHost(pc.ip)}:${pc.port}/api/pair/status/${Uri.encode(reqId)}")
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
            if (text.toByteArray(Charsets.UTF_8).size > MAX_CLIPBOARD_BYTES) {
                logEvent("Shared text too large (max 512 KB)")
                return@launch
            }
            rememberSyncedClipboard(text)
            val sentWs = if (_connected.value) {
                sendJson(JSONObject().apply {
                    put("type", "clipboard_set")
                    put("text", text)
                })
            } else {
                false
            }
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
        val req = runCatching {
            Request.Builder()
                .url("ws://${urlHost(pc.ip)}:${pc.port}/ws?token=$encodedToken")
                .build()
        }.getOrElse {
            _connected.value = false
            _lastError.value = "Invalid saved PC address (${pc.ip}:${pc.port}). Please pair again."
            return
        }

        var createdWs: WebSocket? = null
        val listener = object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                if (wsRef.get() !== webSocket) return
                reconnectDelayMs = 2000L
                _connected.value = true
                _lastError.value = null
                updateWifiLock()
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
                updateWifiLock()
                updateStatus("Reconnecting to ${pc.displayName}…")
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                if (!wsRef.compareAndSet(webSocket, null)) return
                _connected.value = false
                updateWifiLock()
                if (response?.code == 401) {
                    verifyUnauthorizedAndMaybeClear(pc)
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

    /** Probes /api/info before wiping pairing on HTTP 401 (protects against DHCP IP swap). */
    private fun verifyUnauthorizedAndMaybeClear(pc: PairedPc) {
        scope.launch {
            val probeDeviceId = runCatching {
                val req = Request.Builder()
                    .url("http://${urlHost(pc.ip)}:${pc.port}/api/info")
                    .get()
                    .build()
                http.newCall(req).execute().use { resp ->
                    if (!resp.isSuccessful) return@use null
                    val json = JSONObject(resp.body?.string().orEmpty())
                    if (json.optString("service").lowercase() != "litelink") return@use null
                    json.optString("device_id").trim()
                }
            }.getOrNull()

            val latest = Prefs.loadPairedPc(this@LiteLinkService)
            if (latest == null || latest.token != pc.token) return@launch

            when {
                probeDeviceId == null -> {
                    _lastError.value = "Could not verify pairing with ${pc.displayName} — retrying"
                    updateStatus("Reconnecting to ${pc.displayName}…")
                    logEvent("HTTP 401 at ${pc.ip}:${pc.port} — /api/info unreachable; keeping pairing")
                }
                pc.deviceId.isNotBlank() && probeDeviceId != pc.deviceId -> {
                    _lastError.value = "Different PC answered at ${pc.ip}:${pc.port}. Waiting for ${pc.displayName}…"
                    updateStatus("Searching for ${pc.displayName}…")
                    logEvent("HTTP 401 from different PC ID at ${pc.ip}:${pc.port} — keeping pairing")
                }
                else -> {
                    Prefs.clearPairedPc(this@LiteLinkService)
                    cancelAllActiveTransfers(notifyPeer = false)
                    _pairedPc.value = null
                    _pairedPcInitialized.value = true
                    _pcBattery.value = null
                    _pcMedia.value = PcMediaInfo()
                    _lastError.value = "Pairing was revoked on PC. Please pair again."
                    updateWifiLock()
                    updateStatus("Unpaired — please pair again")
                    logEvent("Pairing was revoked on PC")
                }
            }
        }
    }

    private fun handleServerMessage(pc: PairedPc, raw: String) {
        val msg = runCatching { JSONObject(raw) }.getOrNull() ?: return
        when (msg.optString("type")) {
            "hello" -> {
                val serverDeviceId = msg.optString("device_id").trim()
                val serverDeviceName = msg.optString("device_name").trim()
                val current = Prefs.loadPairedPc(this)
                if (current != null &&
                    ((current.deviceId.isBlank() && serverDeviceId.isNotBlank()) ||
                        (serverDeviceName.isNotBlank() && current.name != serverDeviceName))
                ) {
                    val updated = current.copy(
                        deviceId = current.deviceId.ifBlank { serverDeviceId },
                        name = serverDeviceName.ifBlank { current.name }
                    )
                    Prefs.savePairedPc(this, updated)
                    _pairedPc.value = updated
                    refreshNotifications()
                }
            }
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
                    if (text.isEmpty() || isSameAsLastSyncedClipboard(text)) {
                        return
                    }
                    rememberSyncedClipboard(text)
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
            "shared_files_snapshot" -> {
                val count = msg.optJSONArray("files")?.length() ?: 0
                if (count > 0) {
                    logEvent("$count shared file(s) available on PC")
                }
            }
            "file_offered" -> {
                val file = msg.optJSONObject("file") ?: return
                if (file.optBoolean("auto_send", false)) {
                    val id = file.optString("id").trim()
                    val name = file.optString("name").ifBlank { "download" }
                    if (id.isNotBlank()) {
                        logEvent("Receiving $name…")
                        scope.launch { downloadFile(pc, id, name) }
                    }
                }
            }
            "file_removed" -> {
                msg.optString("id").trim()
            }
            "file_received" -> {
                val receivedName = msg.optJSONObject("file")?.optString("name")?.trim().orEmpty()
                if (receivedName.isNotBlank()) {
                    logEvent("PC received: $receivedName")
                }
            }
            "cancel_transfer" -> {
                val tid = if (msg.isNull("transfer_id")) null else msg.optString("transfer_id")
                val fname = if (msg.isNull("file_name")) null else msg.optString("file_name")
                cancelTransferFromPeer(tid, fname)
            }
            "dismiss_notification" -> {
                val notifId = msg.optString("id")
                if (notifId.isNotBlank()) {
                    removeNotifItem(notifId)
                    runCatching {
                        NotificationMirrorService.instance?.cancelNotification(notifId)
                    }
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
        val safeName = sanitizeFileName(name)
        val transferId = newTransferId()
        val handle = TransferHandle(
            transferId = transferId,
            originalName = name,
            savedName = safeName,
            remoteFileId = id,
            direction = "Downloading",
            progress = TransferProgress(safeName, "Downloading", 0L, -1L)
        )
        registerTransfer(handle)

        val encodedId = Uri.encode(id)
        val req = runCatching {
            Request.Builder()
                .url("http://${urlHost(pc.ip)}:${pc.port}/api/files/$encodedId")
                .header("X-LiteLink-Token", pc.token)
                .header("X-Transfer-Id", transferId)
                .build()
        }.getOrElse {
            unregisterTransfer(transferId)
            logEvent("Download failed (invalid URL): $safeName")
            return
        }

        var mediaUri: Uri? = null
        var legacyFile: File? = null
        try {
            val call = uploadHttp.newCall(req)
            handle.callRef.set(call)
            if (handle.cancelled.get()) {
                call.cancel()
                logEvent("Download cancelled: $safeName")
                return
            }
            call.execute().use { resp ->
                if (handle.cancelled.get() || resp.code == 409) {
                    logEvent("Download cancelled: $safeName")
                    return
                }
                if (!resp.isSuccessful) {
                    logEvent("Download failed (HTTP ${resp.code}): $safeName")
                    return
                }
                val total = resp.body?.contentLength() ?: -1L
                val bodyStream = resp.body?.byteStream() ?: run {
                    logEvent("Download empty: $safeName")
                    return
                }

                updateTransferProgress(transferId, TransferProgress(safeName, "Downloading", 0L, total))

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
                    val target = File(dir, safeName)
                    val fos = FileOutputStream(target)
                    legacyFile = target
                    fos
                }

                var received = 0L
                val buf = ByteArray(64 * 1024)
                bodyStream.use { input ->
                    outStream.use { out ->
                        var lastReport = 0L
                        while (true) {
                            if (handle.cancelled.get()) {
                                throw java.io.IOException("Transfer cancelled")
                            }
                            val n = input.read(buf)
                            if (n <= 0) break
                            out.write(buf, 0, n)
                            received += n
                            val now = System.currentTimeMillis()
                            if (now - lastReport > 120 || (total > 0 && received >= total)) {
                                updateTransferProgress(transferId, TransferProgress(safeName, "Downloading", received, total))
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
                } else {
                    legacyFile = null // committed successfully
                }
                logEvent("Saved $safeName to Downloads/LiteLink")
            }
        } catch (t: Throwable) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && mediaUri != null) {
                runCatching { contentResolver.delete(mediaUri!!, null, null) }
            }
            if (legacyFile != null) {
                runCatching { legacyFile?.delete() }
            }
            if (handle.cancelled.get()) {
                logEvent("Download cancelled: $safeName")
            } else {
                logEvent("Download error: ${t.message ?: safeName}")
            }
        } finally {
            handle.callRef.set(null)
            unregisterTransfer(transferId)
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
                        var (after, err) = trySet(0).let { res ->
                            if (res.first == 0) res else tryAdjust(AudioManager.ADJUST_MUTE)
                        }
                        var nowMuted = runCatching { am.isStreamMute(AudioManager.STREAM_MUSIC) }
                            .getOrDefault(false)
                        if (after > 0 && !nowMuted) {
                            // Fallback: route through active MediaSession controller if granted Notification Access.
                            if (NotificationMirrorService.tryControlActiveMedia(this@LiteLinkService, "mute")) {
                                after = am.getStreamVolume(AudioManager.STREAM_MUSIC)
                                nowMuted = runCatching { am.isStreamMute(AudioManager.STREAM_MUSIC) }
                                    .getOrDefault(false)
                            }
                        }
                        if (after > 0 && !nowMuted) {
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
                        var (after, err) = tryAdjust(AudioManager.ADJUST_UNMUTE).let { res ->
                            if (res.first > 0) res else trySet(restore)
                        }
                        if (after == 0) {
                            if (NotificationMirrorService.tryControlActiveMedia(this@LiteLinkService, "mute")) {
                                after = am.getStreamVolume(AudioManager.STREAM_MUSIC)
                            }
                        }
                        if (after == 0) {
                            val reason = err?.javaClass?.simpleName ?: "Android 16 background audio limit"
                            sendAudioFeedback(false, "Unmute blocked: $reason")
                        } else {
                            savedMusicVolume = -1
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
        if (isShuttingDown) return
        updateWifiLock()
        val now = System.currentTimeMillis()
        if (progress != null && progress.transferredBytes > 0L &&
            progress.totalBytes > 0 && progress.transferredBytes < progress.totalBytes
        ) {
            if (now - lastTransferNotifMs < 400L) return
        }
        lastTransferNotifMs = now
        refreshNotifications()
    }

    fun refreshNotifications() {
        if (isShuttingDown) return
        runCatching {
            val nm = getSystemService(NotificationManager::class.java)
            nm.notify(NOTIF_ID, buildStatusNotification(lastStatusText))
            updateMediaNotification(nm)
        }
    }

    private fun cancelMediaNotification() {
        cancelStaleMediaNotification(this)
    }

    private fun buildPausedNotification(): Notification {
        return Notification.Builder(this, CHANNEL_ID)
            .setContentTitle("Sync paused (Android limit)")
            .setContentText("Tap to reconnect")
            .setSmallIcon(android.R.drawable.stat_notify_sync)
            .setOnlyAlertOnce(true)
            .setOngoing(false)
            .setAutoCancel(true)
            .setContentIntent(openAppIntent(OPEN_HOME, 100))
            .addAction(
                makeAction(
                    android.R.drawable.stat_notify_sync,
                    "Reconnect",
                    openAppIntent(OPEN_HOME, 109)
                )
            )
            .build()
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
            .setOnlyAlertOnce(true)
            .setContentIntent(openAppIntent(OPEN_HOME, 200))
            .addAction(makeAction(android.R.drawable.ic_media_previous, "Prev", serviceActionIntent(ACTION_MEDIA_PREV, 201)))
            .addAction(makeAction(playPauseIcon, playPauseLabel, serviceActionIntent(ACTION_MEDIA_PLAY_PAUSE, 202)))
            .addAction(makeAction(android.R.drawable.ic_media_next, "Next", serviceActionIntent(ACTION_MEDIA_NEXT, 203)))
            .build()

        nm.notify(MEDIA_NOTIF_ID, notif)
    }

    private fun buildStatusNotification(text: String): Notification {
        lastStatusText = text
        val paired = _pairedPc.value
        val isConnected = _connected.value
        val transfer = _activeTransfer.value
        val pcBat = _pcBattery.value

        val title = when {
            transfer != null -> "${transfer.direction} ${transfer.fileName}"
            paired == null -> "Not paired"
            else -> paired.displayName
        }

        val compactText = when {
            transfer != null && transfer.totalBytes > 0 -> {
                val pct = (transfer.percent * 100f).toInt().coerceIn(0, 100)
                "$pct%"
            }
            transfer != null -> "Transferring…"
            paired == null -> "Tap Pair PC to connect"
            isConnected -> {
                val pct = pcBat?.percent
                when {
                    pct != null && pcBat.isCharging -> "$pct% ⚡"
                    pct != null -> "$pct%"
                    pcBat?.onAcPower == true -> "AC"
                    else -> "Online"
                }
            }
            else -> "Offline"
        }

        val openTarget = if (paired == null) OPEN_CONNECT else OPEN_HOME
        val builder = Notification.Builder(this, CHANNEL_ID)
            .setContentTitle(title)
            .setContentText(compactText)
            .setSmallIcon(android.R.drawable.stat_notify_sync)
            .setOnlyAlertOnce(true)
            .setOngoing(true)
            .setContentIntent(openAppIntent(openTarget, 100))

        when {
            transfer != null && transfer.totalBytes > 0 -> {
                val pct = (transfer.percent * 100f).toInt().coerceIn(0, 100)
                builder.setProgress(100, pct, false)
            }
            transfer != null -> {
                builder.setProgress(100, 0, true)
            }
            paired != null && isConnected && pcBat?.percent != null -> {
                val batStyle = BatteryStyle.fromId(Prefs.batteryStyle(this))
                if (batStyle == BatteryStyle.Bar) {
                    builder.setProgress(100, pcBat.percent.coerceIn(0, 100), false)
                } else {
                    val isDark = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
                        Configuration.UI_MODE_NIGHT_YES
                    PcBatteryRenderer.renderNotificationBitmap(
                        style = batStyle,
                        percent = pcBat.percent,
                        isCharging = pcBat.isCharging,
                        isDark = isDark,
                        sizePx = PcBatteryRenderer.resolveNotificationIconSize(this)
                    )?.let { bmp -> builder.setLargeIcon(bmp) }
                }
            }
        }

        if (transfer != null) {
            builder.addAction(
                makeAction(android.R.drawable.ic_menu_close_clear_cancel, "Cancel", serviceActionIntent(ACTION_CANCEL_TRANSFER, 108))
            )
        } else {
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
