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
            val body = object : RequestBody() {
                override fun contentType() = "application/octet-stream".toMediaType()
                override fun writeTo(sink: BufferedSink) {
                    contentResolver.openInputStream(uri)?.source()?.use { sink.writeAll(it) }
                }
            }
            val req = Request.Builder()
                .url("http://${pc.ip}:${pc.port}/api/upload?name=$encoded")
                .header("X-LiteLink-Token", pc.token)
                .put(body)
                .build()
            runCatching { client.newCall(req).execute().close() }
        }
        finish()
    }

    private fun resolveName(uri: Uri): String? =
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) c.getString(0) else null
        }
}
