package dev.litelink.android

import android.content.Context
import android.os.Build
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress

data class DiscoveredPc(
    val deviceId: String,
    val name: String,
    val ip: String,
    val port: Int,
    val lastSeenMs: Long
)

object DiscoveryClient {
    const val DISCOVERY_PORT = 47891
    private val _pcs = MutableStateFlow<List<DiscoveredPc>>(emptyList())
    val pcs: StateFlow<List<DiscoveredPc>> = _pcs

    private val map = linkedMapOf<String, DiscoveredPc>()

    suspend fun listenLoop() = withContext(Dispatchers.IO) {
        val socket = runCatching { DatagramSocket(DISCOVERY_PORT) }.getOrNull() ?: return@withContext
        val buf = ByteArray(2048)
        try {
            while (currentCoroutineContext().isActive) {
                val packet = DatagramPacket(buf, buf.size)
                runCatching { socket.receive(packet) }.onSuccess {
                    val raw = String(packet.data, 0, packet.length, Charsets.UTF_8)
                    runCatching { JSONObject(raw) }.onSuccess { json ->
                        if (json.optString("app") == "litelink" &&
                            json.optString("platform") == "windows"
                        ) {
                            val id = json.optString("device_id")
                            val pc = DiscoveredPc(
                                deviceId = id,
                                name = json.optString("device_name", "Windows PC"),
                                ip = packet.address.hostAddress ?: return@onSuccess,
                                port = json.optInt("port", 47890),
                                lastSeenMs = System.currentTimeMillis()
                            )
                            synchronized(map) {
                                map[id] = pc
                                val now = System.currentTimeMillis()
                                map.entries.removeAll { now - it.value.lastSeenMs > 20_000 }
                                _pcs.value = map.values.toList()
                            }
                        }
                    }
                }
            }
        } finally {
            socket.close()
        }
    }

    suspend fun broadcastLoop(ctx: Context) = withContext(Dispatchers.IO) {
        val socket = runCatching { DatagramSocket().apply { broadcast = true } }.getOrNull() ?: return@withContext
        try {
            while (currentCoroutineContext().isActive) {
                val payload = JSONObject().apply {
                    put("app", "litelink")
                    put("protocol_version", 1)
                    put("device_id", Prefs.deviceId(ctx))
                    put("device_name", Prefs.deviceName(ctx))
                    put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
                    put("platform", "android")
                    put("port", 47890)
                }.toString().toByteArray(Charsets.UTF_8)

                for (addr in broadcastAddresses()) {
                    runCatching {
                        socket.send(DatagramPacket(payload, payload.size, addr, DISCOVERY_PORT))
                    }
                }
                delay(2500)
            }
        } finally {
            socket.close()
        }
    }

    private fun broadcastAddresses(): List<InetAddress> {
        val out = mutableListOf(InetAddress.getByName("255.255.255.255"))
        runCatching {
            val interfaces = java.net.NetworkInterface.getNetworkInterfaces()
            while (interfaces.hasMoreElements()) {
                val ni = interfaces.nextElement()
                if (!ni.isUp || ni.isLoopback) continue
                for (ia in ni.interfaceAddresses) {
                    ia.broadcast?.let { if (!out.contains(it)) out.add(it) }
                }
            }
        }
        return out
    }
}
