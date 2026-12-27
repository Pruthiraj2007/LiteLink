package dev.litelink.android

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioManager
import android.media.RingtoneManager
import android.os.BatteryManager
import android.os.Build
import android.os.Environment
import android.os.IBinder
import android.os.VibrationEffect
import android.os.Vibrator
import android.provider.Settings
import android.view.KeyEvent
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.util.concurrent.TimeUnit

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
    private val http = OkHttpClient.Builder()
        .connectTimeout(5, TimeUnit.SECONDS)
        .pingInterval(15, TimeUnit.SECONDS)
        .build()
    private var ws: WebSocket? = null

    companion object {
        private const val CHANNEL_ID = "litelink_sync"
        private const val NOTIF_ID = 1001

        private val _connected = MutableStateFlow(false)
        val connected: StateFlow<Boolean> = _connected

        private val _lastError = MutableStateFlow<String?>(null)
        val lastError: StateFlow<String?> = _lastError

        private val _recentEvents = MutableStateFlow<List<String>>(emptyList())
        val recentEvents: StateFlow<List<String>> = _recentEvents

        private val _activeTransfer = MutableStateFlow<TransferProgress?>(null)
        val activeTransfer: StateFlow<TransferProgress?> = _activeTransfer

        private val _phoneBattery = MutableStateFlow(PhoneBatteryInfo())
        val phoneBattery: StateFlow<PhoneBatteryInfo> = _phoneBattery

        private val _pcBattery = MutableStateFlow<PcBatteryInfo?>(null)
        val pcBattery: StateFlow<PcBatteryInfo?> = _pcBattery

        private val _clipboardHistory = MutableStateFlow<List<ClipboardItem>>(emptyList())
        val clipboardHistory: StateFlow<List<ClipboardItem>> = _clipboardHistory

        private val _mirroredNotifs = MutableStateFlow<List<MirroredNotifItem>>(emptyList())
        val mirroredNotifs: StateFlow<List<MirroredNotifItem>> = _mirroredNotifs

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
        }

        @Volatile
        var activeInstance: LiteLinkService? = null

        fun start(ctx: Context) {
            runCatching {
                val intent = Intent(ctx, LiteLinkService::class.java)
                ctx.startForegroundService(intent)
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
    }

    override fun onCreate() {
        super.onCreate()
        activeInstance = this
        ensureChannel()
        startForeground(NOTIF_ID, buildStatusNotification("Ready — searching for your PC"))

        scope.launch { DiscoveryClient.broadcastLoop(applicationContext) }
        scope.launch { connectLoop() }
        scope.launch { telemetryLoop() }
    }

    override fun onDestroy() {
        activeInstance = null
        _connected.value = false
        ws?.close(1000, "Service stopped")
        scope.cancel()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    fun reconnectNow() {
        ws?.cancel()
        ws = null
        _connected.value = false
        _lastError.value = null
        scope.launch { connectOnce() }
    }

    fun sendJson(obj: JSONObject) {
        ws?.send(obj.toString())
    }

    fun ringPc() {
        sendJson(JSONObject().apply { put("type", "ring_pc") })
        logEvent("Ringing PC…")
    }

    fun sendPcMediaCommand(action: String) {
        sendJson(JSONObject().apply {
            put("type", "pc_media_command")
            put("action", action)
        })
    }

    fun pushClipboardNow(): Boolean {
        val cm = getSystemService(ClipboardManager::class.java) ?: return false
        val text = cm.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString() ?: return false
        if (text.isEmpty()) return false
        sendJson(JSONObject().apply {
            put("type", "clipboard_set")
            put("text", text)
        })
        recordClipboardItem(text, "Phone")
        logEvent("Sent clipboard (${text.take(28)}${if (text.length > 28) "…" else ""})")
        return true
    }

    private suspend fun connectLoop() {
        while (scope.isActive) {
            if (!_connected.value && ws == null) {
                connectOnce()
            }
            delay(4000)
        }
    }

    private fun connectOnce() {
        val pc = Prefs.loadPairedPc(this) ?: run {
            _connected.value = false
            return
        }
        val req = Request.Builder()
            .url("ws://${pc.ip}:${pc.port}/ws?token=${pc.token}")
            .build()
        ws = http.newWebSocket(req, object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                _connected.value = true
                _lastError.value = null
                updateStatus("Synced with ${pc.name}")
                logEvent("Connected to ${pc.name}")
                sendJson(JSONObject().apply {
                    put("type", "device_info")
                    put("name", Prefs.deviceName(this@LiteLinkService))
                    put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
                    put("platform", "android")
                })
                sendTelemetryOnce()
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                handleServerMessage(pc, text)
            }

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                _connected.value = false
                ws = null
                updateStatus("Reconnecting to ${pc.name}…")
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                _connected.value = false
                ws = null
                if (response?.code == 401) {
                    Prefs.clearPairedPc(this@LiteLinkService)
                    _lastError.value = "Pairing was revoked on PC. Please pair again."
                } else {
                    _lastError.value = "Cannot reach ${pc.ip}:${pc.port} — check same Wi-Fi & Private network"
                }
            }
        })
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
            }
            "clipboard_update" -> {
                if (msg.optString("source") != Prefs.deviceName(this)) {
                    val text = msg.optString("text")
                    val cm = getSystemService(ClipboardManager::class.java)
                    cm?.setPrimaryClip(ClipData.newPlainText("LiteLink", text))
                    recordClipboardItem(text, msg.optString("source", "PC"))
                    logEvent("Clipboard from PC: ${text.take(28)}")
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
            "dismiss_notification" -> {
                NotificationMirrorService.instance?.cancelNotification(msg.optString("id"))
            }
            "ring_phone" -> {
                logEvent("Ring triggered by PC")
                triggerRing()
            }
            "media_command" -> handleMediaCommand(msg.optString("action"))
            "request_clipboard_push" -> pushClipboardNow()
            "unpaired" -> {
                Prefs.clearPairedPc(this)
                ws?.close(1000, "Unpaired")
                ws = null
                _connected.value = false
                logEvent("Unpaired by PC")
            }
        }
    }

    private fun downloadFile(pc: PairedPc, id: String, name: String) {
        val req = Request.Builder()
            .url("http://${pc.ip}:${pc.port}/api/files/$id")
            .header("X-LiteLink-Token", pc.token)
            .build()
        runCatching {
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return
                val dir = File(
                    Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS),
                    "LiteLink"
                ).apply { mkdirs() }
                val dest = File(dir, name.replace(Regex("[\\\\/:*?\"<>|]"), "_"))
                val total = resp.body?.contentLength() ?: -1L
                var received = 0L
                val buf = ByteArray(64 * 1024)
                setTransfer(TransferProgress(name, "Downloading", 0L, total))
                resp.body?.byteStream()?.use { input ->
                    FileOutputStream(dest).use { out ->
                        var lastReport = 0L
                        while (true) {
                            val n = input.read(buf)
                            if (n <= 0) break
                            out.write(buf, 0, n)
                            received += n
                            val now = System.currentTimeMillis()
                            if (now - lastReport > 120 || (total > 0 && received >= total)) {
                                setTransfer(TransferProgress(name, "Downloading", received, total))
                                lastReport = now
                            }
                        }
                    }
                }
                setTransfer(null)
                logEvent("Saved $name to Downloads/LiteLink")
            }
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
        val uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)
        val ringtone = RingtoneManager.getRingtone(this, uri)
        ringtone?.play()
        val vib = getSystemService(Vibrator::class.java)
        vib?.vibrate(VibrationEffect.createOneShot(1500, VibrationEffect.DEFAULT_AMPLITUDE))
        scope.launch {
            delay(6000)
            ringtone?.stop()
        }
    }

    private fun handleMediaCommand(action: String) {
        val am = getSystemService(AudioManager::class.java) ?: return
        when (action) {
            "vol_up" -> am.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_RAISE, 0)
            "vol_down" -> am.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_LOWER, 0)
            "mute" -> am.adjustStreamVolume(AudioManager.STREAM_MUSIC, AudioManager.ADJUST_TOGGLE_MUTE, 0)
            "play_pause" -> dispatchMediaKey(am, KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE)
            "next" -> dispatchMediaKey(am, KeyEvent.KEYCODE_MEDIA_NEXT)
            "prev" -> dispatchMediaKey(am, KeyEvent.KEYCODE_MEDIA_PREVIOUS)
        }
    }

    private fun dispatchMediaKey(am: AudioManager, code: Int) {
        am.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, code))
        am.dispatchMediaKeyEvent(KeyEvent(KeyEvent.ACTION_UP, code))
    }

    private fun ensureChannel() {
        val nm = getSystemService(NotificationManager::class.java)
        val ch = NotificationChannel(CHANNEL_ID, "LiteLink Sync", NotificationManager.IMPORTANCE_LOW)
        nm.createNotificationChannel(ch)
    }

    private fun buildStatusNotification(text: String): Notification =
        Notification.Builder(this, CHANNEL_ID)
            .setContentTitle("LiteLink")
            .setContentText(text)
            .setSmallIcon(android.R.drawable.stat_notify_sync)
            .setOngoing(true)
            .build()

    private fun updateStatus(text: String) {
        getSystemService(NotificationManager::class.java)
            .notify(NOTIF_ID, buildStatusNotification(text))
    }
}
