package dev.litelink.android

import android.app.Activity
import android.content.ClipboardManager
import android.os.Bundle
import android.widget.Toast
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Tiny translucent activity invoked from the Notification Center "Push Clip" button
 * and the Quick Settings tile. Android 10+ only allows reading the system clipboard
 * when an app briefly holds window focus, so this captures focus once, enforces the
 * 512 KB cap, sends via the active service (or HTTP fallback on cold start), reports
 * the real outcome, and exits immediately.
 */
class NotificationActionActivity : Activity() {
    private val handled = AtomicBoolean(false)
    private val actionScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (intent?.action != LiteLinkService.ACTION_PUSH_CLIPBOARD) {
            finish()
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus || !handled.compareAndSet(false, true)) return

        val paired = Prefs.loadPairedPc(this)
        if (paired == null) {
            Toast.makeText(this, "Pair a PC in LiteLink first", Toast.LENGTH_SHORT).show()
            finish()
            return
        }

        // Read clipboard immediately while this activity holds window focus.
        val cm = getSystemService(ClipboardManager::class.java)
        val text = runCatching {
            cm?.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString()
        }.getOrNull()
        if (text.isNullOrEmpty()) {
            Toast.makeText(this, "Copy text first, then tap Push Clip", Toast.LENGTH_SHORT).show()
            finish()
            return
        }
        val byteLen = text.toByteArray(Charsets.UTF_8).size
        if (byteLen > LiteLinkService.MAX_CLIPBOARD_BYTES) {
            Toast.makeText(this, "Clipboard text is too large (max 512 KB)", Toast.LENGTH_SHORT).show()
            finish()
            return
        }

        val appCtx = applicationContext
        LiteLinkService.start(appCtx)

        actionScope.launch {
            // Give a cold-started LiteLinkService up to 1.5s to bind and connect.
            var svc = LiteLinkService.activeInstance
            if (svc == null) {
                repeat(15) {
                    delay(100)
                    svc = LiteLinkService.activeInstance
                    if (svc != null) return@repeat
                }
            }

            val currentSvc = svc
            val result = if (currentSvc != null && LiteLinkService.connected.value) {
                currentSvc.pushClipboardTextResult(text, auto = false)
            } else {
                LiteLinkService.uploadTextToPc(paired, text)
            }

            val msg = result.fold(
                onSuccess = { "Clipboard sent to ${paired.displayName}" },
                onFailure = { err ->
                    val detail = err.message?.trim()?.take(80).orEmpty()
                    if (detail.isNotBlank()) "Clipboard not sent: $detail"
                    else "Could not reach ${paired.displayName}"
                }
            )
            withContext(Dispatchers.Main) {
                Toast.makeText(appCtx, msg, Toast.LENGTH_SHORT).show()
                if (!isFinishing && !isDestroyed) {
                    finish()
                }
            }
        }
    }
}
