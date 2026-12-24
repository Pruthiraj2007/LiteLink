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

class LiteLinkService : Service() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val http = OkHttpClient()
    private var ws: WebSocket? = null

    companion object {
        private const val CHANNEL_ID = "litelink_sync"
        private const val NOTIF_ID = 1001

        private val _connected = MutableStateFlow(false)
        val connected: StateFlow<Boolean> = _connected

        @Volatile
        var activeInstance: LiteLinkService? = null

        fun start(ctx: Context) {
            val intent = Intent(ctx, LiteLinkService::class.java)
            ctx.startForegroundService(intent)
        }
    }

    override fun onCreate() {
        super.onCreate()
        activeInstance = this
        ensureChannel()
        startForeground(NOTIF_ID, buildStatusNotification("Connecting to your PC…"))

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

    fun sendJson(obj: JSONObject) {
        ws?.send(obj.toString())
    }

    fun pushClipboardNow() {
        val cm = getSystemService(ClipboardManager::class.java) ?: return
        val text = cm.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString() ?: return
        if (text.isNotEmpty()) {
            sendJson(JSONObject().apply {
                put("type", "clipboard_set")
                put("text", text)
            })
        }
    }

    private suspend fun connectLoop() {
        while (scope.isActive) {
            val pc = Prefs.loadPairedPc(this)
            if (pc == null) {
                _connected.value = false
                delay(3000)
                continue
            }
            if (!_connected.value) {
                val req = Request.Builder()
                    .url("ws://${pc.ip}:${pc.port}/ws?token=${pc.token}")
                    .build()
                ws = http.newWebSocket(req, object : WebSocketListener() {
                    override fun onOpen(webSocket: WebSocket, response: Response) {
                        _connected.value = true
                        updateStatus("Synced with ${pc.name}")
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
                        updateStatus("Reconnecting to ${pc.name}…")
                    }

                    override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                        _connected.value = false
                        if (response?.code == 401) {
                            Prefs.clearPairedPc(this@LiteLinkService)
                        }
                    }
                })
            }
            delay(5000)
        }
    }

    private fun handleServerMessage(pc: PairedPc, raw: String) {
        val msg = runCatching { JSONObject(raw) }.getOrNull() ?: return
        when (msg.optString("type")) {
            "clipboard_update" -> {
                if (msg.optString("source") != Prefs.deviceName(this)) {
                    val text = msg.optString("text")
                    val cm = getSystemService(ClipboardManager::class.java)
                    cm?.setPrimaryClip(ClipData.newPlainText("LiteLink", text))
                }
            }
            "file_offered" -> {
                val file = msg.optJSONObject("file") ?: return
                if (file.optBoolean("auto_send", false)) {
                    scope.launch { downloadFile(pc, file.optString("id"), file.optString("name")) }
                }
            }
            "dismiss_notification" -> {
                NotificationMirrorService.instance?.cancelNotification(msg.optString("id"))
            }
            "ring_phone" -> triggerRing()
            "media_command" -> handleMediaCommand(msg.optString("action"))
            "request_clipboard_push" -> pushClipboardNow()
            "unpaired" -> {
                Prefs.clearPairedPc(this)
                ws?.close(1000, "Unpaired")
                _connected.value = false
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
                resp.body?.byteStream()?.use { input ->
                    FileOutputStream(dest).use { out -> input.copyTo(out, 64 * 1024) }
                }
            }
        }
    }

    private suspend fun telemetryLoop() {
        while (scope.isActive) {
            if (_connected.value) sendTelemetryOnce()
            delay(30_000)
        }
    }

    private fun sendTelemetryOnce() {
        val bm = registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val level = bm?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
        val scale = bm?.getIntExtra(BatteryManager.EXTRA_SCALE, 100) ?: 100
        val status = bm?.getIntExtra(BatteryManager.EXTRA_STATUS, -1) ?: -1
        val charging = status == BatteryManager.BATTERY_STATUS_CHARGING ||
            status == BatteryManager.BATTERY_STATUS_FULL
        val pct = if (level >= 0 && scale > 0) (level * 100 / scale) else null

        sendJson(JSONObject().apply {
            put("type", "telemetry")
            if (pct != null) put("battery_percent", pct)
            put("is_charging", charging)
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
