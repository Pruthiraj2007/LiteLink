package dev.litelink.android

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.widget.Toast
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okio.BufferedSink
import okio.source
import java.net.URLEncoder

class ShareReceiverActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val uri = intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
        val pc = Prefs.loadPairedPc(this)
        if (uri == null || pc == null) {
            Toast.makeText(this, "Pair a PC in LiteLink first", Toast.LENGTH_SHORT).show()
            finish()
            return
        }

        val fileName = resolveName(uri) ?: "shared_file"
        val encoded = URLEncoder.encode(fileName, "UTF-8")
        Toast.makeText(this, "Sending $fileName to ${pc.name}…", Toast.LENGTH_SHORT).show()

        CoroutineScope(Dispatchers.IO).launch {
            val client = OkHttpClient()
            val totalSize = contentResolver.openAssetFileDescriptor(uri, "r")?.use { it.length } ?: -1L
            val body = object : RequestBody() {
                override fun contentType() = "application/octet-stream".toMediaType()
                override fun contentLength() = totalSize
                override fun writeTo(sink: BufferedSink) {
                    val buf = ByteArray(64 * 1024)
                    var sent = 0L
                    var lastReport = 0L
                    LiteLinkService.setTransfer(TransferProgress(fileName, "Uploading", 0L, totalSize))
                    contentResolver.openInputStream(uri)?.use { input ->
                        while (true) {
                            val n = input.read(buf)
                            if (n <= 0) break
                            sink.write(buf, 0, n)
                            sent += n
                            val now = System.currentTimeMillis()
                            if (now - lastReport > 120 || (totalSize > 0 && sent >= totalSize)) {
                                LiteLinkService.setTransfer(TransferProgress(fileName, "Uploading", sent, totalSize))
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
            runCatching { client.newCall(req).execute().close() }
            LiteLinkService.setTransfer(null)
            LiteLinkService.logEvent("Sent file: $fileName")
        }
        finish()
    }

    private fun resolveName(uri: Uri): String? =
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
}
