package dev.litelink.android

import android.app.Activity
import android.os.Bundle
import android.widget.Toast
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Tiny translucent activity invoked from the Notification Center "Push Clip" button.
 * Android 10+ only allows reading the system clipboard when an app briefly holds window
 * focus, so this captures focus once, pushes the clipboard to the PC, and exits immediately.
 */
class NotificationActionActivity : Activity() {
    private val handled = AtomicBoolean(false)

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

        LiteLinkService.start(this)
        val svc = LiteLinkService.activeInstance
        if (svc == null) {
            Toast.makeText(this, "Starting LiteLink sync…", Toast.LENGTH_SHORT).show()
            finish()
            return
        }

        val pushed = svc.pushClipboardNow(auto = false)
        val msg = if (pushed) {
            "Clipboard sent to ${paired.displayName}"
        } else {
            "Copy text first, then tap Push Clip"
        }
        Toast.makeText(this, msg, Toast.LENGTH_SHORT).show()
        finish()
    }
}
