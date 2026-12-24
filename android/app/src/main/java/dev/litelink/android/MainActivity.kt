package dev.litelink.android

import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONObject

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        LiteLinkService.start(this)

        setContent {
            val scope = rememberCoroutineScope()
            val discovered by DiscoveryClient.pcs.collectAsState()
            val connected by LiteLinkService.connected.collectAsState()
            var paired by remember { mutableStateOf(Prefs.loadPairedPc(this)) }
            var pendingCode by remember { mutableStateOf<String?>(null) }
            var pairMessage by remember { mutableStateOf("") }

            LaunchedEffect(Unit) { DiscoveryClient.listenLoop() }

            Surface(
                modifier = Modifier.fillMaxSize(),
                color = Color(0xFF0C1018)
            ) {
                Column(modifier = Modifier.padding(20.dp)) {
                    Text("LiteLink", color = Color(0xFFEEF2FA), fontSize = 26.sp, fontWeight = FontWeight.Bold)
                    Text(
                        if (connected) "Connected to ${paired?.name}" else "Ecosystem Companion",
                        color = if (connected) Color(0xFF2ECC71) else Color(0xFF8E9CB6),
                        fontSize = 13.sp
                    )
                    Spacer(Modifier.height(18.dp))

                    if (paired != null) {
                        Card(
                            colors = CardDefaults.cardColors(containerColor = Color(0xFF151B28)),
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Column(Modifier.padding(16.dp)) {
                                Text(paired!!.name, color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                                Text(
                                    if (connected) "Synced in background" else "Waiting for PC on Wi-Fi…",
                                    color = Color(0xFF8E9CB6),
                                    fontSize = 13.sp
                                )
                                Spacer(Modifier.height(12.dp))
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Button(onClick = { LiteLinkService.activeInstance?.pushClipboardNow() }) {
                                        Text("Push Clipboard")
                                    }
                                    OutlinedButton(onClick = {
                                        startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
                                    }) {
                                        Text("Notification Access")
                                    }
                                }
                                Spacer(Modifier.height(8.dp))
                                TextButton(onClick = {
                                    Prefs.clearPairedPc(this@MainActivity)
                                    paired = null
                                }) {
                                    Text("Unpair PC", color = Color(0xFFEF4444))
                                }
                            }
                        }
                    } else {
                        if (pendingCode != null) {
                            Card(
                                colors = CardDefaults.cardColors(containerColor = Color(0xFF1A2132)),
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Column(Modifier.padding(16.dp)) {
                                    Text("Confirm code on your PC", color = Color(0xFFF59E0B), fontWeight = FontWeight.SemiBold)
                                    Text(pendingCode!!, color = Color.White, fontSize = 32.sp, fontWeight = FontWeight.Bold)
                                    Text(pairMessage, color = Color(0xFF8E9CB6), fontSize = 12.sp)
                                }
                            }
                            Spacer(Modifier.height(12.dp))
                        }

                        Text("Nearby PCs on Wi-Fi", color = Color(0xFFEEF2FA), fontWeight = FontWeight.SemiBold)
                        Spacer(Modifier.height(8.dp))
                        if (discovered.isEmpty()) {
                            Text("Searching for LiteLink PCs…", color = Color(0xFF8E9CB6), fontSize = 13.sp)
                        } else {
                            discovered.forEach { pc ->
                                Card(
                                    colors = CardDefaults.cardColors(containerColor = Color(0xFF151B28)),
                                    shape = RoundedCornerShape(12.dp),
                                    modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp)
                                ) {
                                    Row(
                                        modifier = Modifier.padding(14.dp).fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween
                                    ) {
                                        Column {
                                            Text(pc.name, color = Color.White, fontWeight = FontWeight.SemiBold)
                                            Text("${pc.ip}:${pc.port}", color = Color(0xFF8E9CB6), fontSize = 12.sp)
                                        }
                                        Button(onClick = {
                                            scope.launch {
                                                requestPair(
                                                    pc = pc,
                                                    onCode = { code ->
                                                        pendingCode = code
                                                        pairMessage = "Click Approve on ${pc.name}"
                                                    },
                                                    onApproved = { newPaired ->
                                                        Prefs.savePairedPc(this@MainActivity, newPaired)
                                                        paired = newPaired
                                                        pendingCode = null
                                                        LiteLinkService.start(this@MainActivity)
                                                    },
                                                    onError = { msg -> pairMessage = msg }
                                                )
                                            }
                                        }) { Text("Pair") }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    private suspend fun requestPair(
        pc: DiscoveredPc,
        onCode: (String) -> Unit,
        onApproved: (PairedPc) -> Unit,
        onError: (String) -> Unit
    ) = withContext(Dispatchers.IO) {
        val http = OkHttpClient()
        val payload = JSONObject().apply {
            put("device_id", Prefs.deviceId(this@MainActivity))
            put("device_name", Prefs.deviceName(this@MainActivity))
            put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
            put("platform", "android")
        }.toString()

        val req = Request.Builder()
            .url("http://${pc.ip}:${pc.port}/api/pair/request")
            .post(payload.toRequestBody("application/json".toMediaType()))
            .build()

        val initResp = runCatching {
            http.newCall(req).execute().use { r ->
                if (!r.isSuccessful) null else JSONObject(r.body?.string().orEmpty())
            }
        }.getOrNull() ?: return@withContext onError("Could not reach ${pc.name}")

        val reqId = initResp.optString("request_id")
        val code = initResp.optString("verification_code")
        withContext(Dispatchers.Main) { onCode(code) }

        repeat(90) {
            delay(1000)
            val pollReq = Request.Builder()
                .url("http://${pc.ip}:${pc.port}/api/pair/status/$reqId")
                .build()
            val statusJson = runCatching {
                http.newCall(pollReq).execute().use { r -> JSONObject(r.body?.string().orEmpty()) }
            }.getOrNull() ?: return@repeat

            when (statusJson.optString("status")) {
                "approved" -> {
                    val token = statusJson.optString("token")
                    val p = PairedPc(
                        deviceId = statusJson.optString("pc_device_id"),
                        name = statusJson.optString("pc_name", pc.name),
                        ip = pc.ip,
                        port = pc.port,
                        token = token
                    )
                    withContext(Dispatchers.Main) { onApproved(p) }
                    return@withContext
                }
                "rejected" -> {
                    withContext(Dispatchers.Main) { onError("Rejected on PC") }
                    return@withContext
                }
            }
        }
    }
}
