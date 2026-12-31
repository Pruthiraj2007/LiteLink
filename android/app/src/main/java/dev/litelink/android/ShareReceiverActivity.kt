package dev.litelink.android

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.widget.Toast
import androidx.core.content.IntentCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

class ShareReceiverActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val pc = Prefs.loadPairedPc(this)
        if (pc == null) {
            Toast.makeText(this, "Pair a PC in LiteLink first", Toast.LENGTH_SHORT).show()
            finish()
            return
        }

        val uri = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java)
        val sharedText = intent.getStringExtra(Intent.EXTRA_TEXT)

        when {
            uri != null -> {
                val fileName = resolveName(uri) ?: "shared_file"
                Toast.makeText(this, "Sending $fileName to ${pc.displayName}…", Toast.LENGTH_SHORT).show()
                val svc = LiteLinkService.activeInstance
                if (svc != null) {
                    svc.enqueueUpload(uri, fileName)
                } else {
                    LiteLinkService.start(applicationContext)
                    val appCtx = applicationContext
                    CoroutineScope(Dispatchers.IO).launch {
                        LiteLinkService.uploadFileToPc(appCtx, pc, uri, fileName)
                    }
                }
            }
            !sharedText.isNullOrBlank() -> {
                Toast.makeText(this, "Sending text to ${pc.displayName}…", Toast.LENGTH_SHORT).show()
                val svc = LiteLinkService.activeInstance
                if (svc != null) {
                    svc.enqueueShareText(sharedText)
                } else {
                    LiteLinkService.start(applicationContext)
                    CoroutineScope(Dispatchers.IO).launch {
                        LiteLinkService.uploadTextToPc(pc, sharedText)
                    }
                }
            }
            else -> {
                Toast.makeText(this, "Nothing supported to share", Toast.LENGTH_SHORT).show()
            }
        }
        finish()
    }

    private fun resolveName(uri: Uri): String? = runCatching {
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
    }.getOrNull()
}
