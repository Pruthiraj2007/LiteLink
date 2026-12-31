package dev.litelink.android

import android.annotation.SuppressLint
import android.bluetooth.BluetoothClass
import android.bluetooth.BluetoothManager
import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.os.Build
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

data class DiscoveredPc(
    val deviceId: String,
    val name: String,
    val ip: String,
    val port: Int,
    val source: String, // "wifi" | "scan"
    val lastSeenMs: Long
)

data class PairedBluetoothItem(
    val name: String,
    val address: String,
    val isComputer: Boolean
)

object DiscoveryClient {
    const val DISCOVERY_PORT = 47891
    const val DEFAULT_SERVER_PORT = 47890

    private val _pcs = MutableStateFlow<List<DiscoveredPc>>(emptyList())
    val pcs: StateFlow<List<DiscoveredPc>> = _pcs

    private val _btDevices = MutableStateFlow<List<PairedBluetoothItem>>(emptyList())
    val btDevices: StateFlow<List<PairedBluetoothItem>> = _btDevices

    private val _isScanning = MutableStateFlow(false)
    val isScanning: StateFlow<Boolean> = _isScanning

    private val _scanStatus = MutableStateFlow("Tap Search Devices or Scan PC QR Code")
    val scanStatus: StateFlow<String> = _scanStatus

    private val map = linkedMapOf<String, DiscoveredPc>()
    private val isListening = AtomicBoolean(false)

    private val probeClient = OkHttpClient.Builder()
        .connectTimeout(400, TimeUnit.MILLISECONDS)
        .readTimeout(600, TimeUnit.MILLISECONDS)
        .build()

    /**
     * Listens for UDP beacons from desktop PCs (Windows, Linux, macOS).
     * Acquires a WifiManager.MulticastLock so Android/vivo Wi-Fi chips do NOT drop broadcast packets.
     */
    suspend fun listenLoop(ctx: Context) = withContext(Dispatchers.IO) {
        if (!isListening.compareAndSet(false, true)) return@withContext
        val wifi = ctx.applicationContext.getSystemService(WifiManager::class.java)
        val lock = runCatching {
            wifi?.createMulticastLock("litelink_discovery")?.apply {
                setReferenceCounted(false)
                acquire()
            }
        }.getOrNull()

        try {
            while (currentCoroutineContext().isActive) {
                var socket: DatagramSocket? = null
                try {
                    socket = DatagramSocket(null).apply {
                        reuseAddress = true
                        soTimeout = 4000
                        bind(InetSocketAddress(DISCOVERY_PORT))
                    }
                    val buf = ByteArray(2048)
                    while (currentCoroutineContext().isActive) {
                        val packet = DatagramPacket(buf, buf.size)
                        runCatching { socket.receive(packet) }.onSuccess {
                            val raw = String(packet.data, 0, packet.length, Charsets.UTF_8)
                            val json = runCatching { JSONObject(raw) }.getOrNull() ?: return@onSuccess
                            val platform = json.optString("platform").lowercase()
                            if (json.optString("app") == "litelink" &&
                                platform != "android" && platform != "ios"
                            ) {
                                val ip = packet.address.hostAddress ?: return@onSuccess
                                val pcName = json.optString("device_name")
                                    .takeIf { it.isNotBlank() && it != "null" }
                                    ?: "LiteLink PC"
                                upsertPc(
                                    ctx,
                                    DiscoveredPc(
                                        deviceId = json.optString("device_id")
                                            .takeIf { it.isNotBlank() && it != "null" }
                                            ?: ip,
                                        name = pcName,
                                        ip = ip,
                                        port = json.optInt("port", DEFAULT_SERVER_PORT),
                                        source = "wifi",
                                        lastSeenMs = System.currentTimeMillis()
                                    )
                                )
                            }
                        }
                        pruneStale()
                    }
                } catch (_: Throwable) {
                    delay(2000)
                } finally {
                    socket?.close()
                }
            }
        } finally {
            isListening.set(false)
            runCatching { if (lock?.isHeld == true) lock.release() }
        }
    }

    /**
     * Broadcasts this phone's presence on both 255.255.255.255 and every subnet broadcast address.
     */
    suspend fun broadcastLoop(ctx: Context) = withContext(Dispatchers.IO) {
        val socket = runCatching { DatagramSocket().apply { broadcast = true } }.getOrNull()
            ?: return@withContext
        try {
            while (currentCoroutineContext().isActive) {
                val payload = JSONObject().apply {
                    put("app", "litelink")
                    put("protocol_version", 1)
                    put("device_id", Prefs.deviceId(ctx))
                    put("device_name", Prefs.deviceName(ctx))
                    put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
                    put("platform", "android")
                    put("port", DEFAULT_SERVER_PORT)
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

    /**
     * Active HTTP subnet scan — finds LiteLink PCs even when routers drop UDP broadcasts
     * or AP multicast is blocked!
     */
    suspend fun activeSubnetScan(ctx: Context, port: Int = DEFAULT_SERVER_PORT) = withContext(Dispatchers.IO) {
        if (_isScanning.value) return@withContext
        _isScanning.value = true
        refreshBluetooth(ctx)

        val localIp = localIpv4Address(ctx)
        if (localIp == null) {
            _scanStatus.value = "Not connected to Wi-Fi. Connect to the same Wi-Fi as your PC."
            _isScanning.value = false
            return@withContext
        }

        val prefix = localIp.substringBeforeLast('.')
        _scanStatus.value = "Scanning $prefix.1–254 on Wi-Fi…"

        var found = 0
        try {
            val hosts = (1..254).map { "$prefix.$it" }.filter { it != localIp }
            hosts.chunked(32).forEach { batch ->
                val results = coroutineScope {
                    batch.map { ip ->
                        async { probePc(ip, port) }
                    }.awaitAll()
                }
                for (pc in results) {
                    if (pc != null) {
                        upsertPc(ctx, pc)
                        found++
                    }
                }
            }
            _scanStatus.value = if (found > 0) {
                "Found $found PC(s) on Wi-Fi! Tap Pair to connect."
            } else {
                "No PC answered on $prefix.x:$port. Try Scan PC QR Code, or set PC Wi-Fi to Private."
            }
        } catch (e: Throwable) {
            _scanStatus.value = "Scan error: ${e.message ?: "unknown"}"
        } finally {
            _isScanning.value = false
        }
    }

    /** Direct check for a manually entered IP & port (used by manual connect). */
    suspend fun probePc(ip: String, port: Int): DiscoveredPc? = withContext(Dispatchers.IO) {
        val cleanIp = ip.trim()
        if (cleanIp.isEmpty()) return@withContext null
        val req = Request.Builder()
            .url("http://$cleanIp:$port/api/info")
            .get()
            .build()
        runCatching {
            probeClient.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return@use null
                val body = resp.body?.string().orEmpty()
                val json = JSONObject(body)
                val svc = json.optString("service").lowercase()
                if (svc != "litelink") return@use null
                val pcName = json.optString("device_name")
                    .takeIf { it.isNotBlank() && it != "null" }
                    ?: "LiteLink PC"
                DiscoveredPc(
                    deviceId = json.optString("device_id")
                        .takeIf { it.isNotBlank() && it != "null" }
                        ?: cleanIp,
                    name = pcName,
                    ip = cleanIp,
                    port = json.optInt("port", port),
                    source = "scan",
                    lastSeenMs = System.currentTimeMillis()
                )
            }
        }.getOrNull()
    }

    /** Reads paired Bluetooth devices (shows your PC if paired via Bluetooth). */
    @SuppressLint("MissingPermission")
    fun refreshBluetooth(ctx: Context) {
        val list = runCatching {
            val bm = ctx.getSystemService(BluetoothManager::class.java) ?: return@runCatching emptyList()
            val adapter = bm.adapter ?: return@runCatching emptyList()
            adapter.bondedDevices.orEmpty().map { dev ->
                val major = dev.bluetoothClass?.majorDeviceClass ?: 0
                PairedBluetoothItem(
                    name = dev.name ?: dev.address,
                    address = dev.address,
                    isComputer = major == BluetoothClass.Device.Major.COMPUTER
                )
            }.sortedWith(
                compareByDescending<PairedBluetoothItem> { it.isComputer }
                    .thenBy { it.name.lowercase() }
            )
        }.getOrDefault(emptyList())
        _btDevices.value = list
    }

    private fun upsertPc(ctx: Context, pc: DiscoveredPc) {
        synchronized(map) {
            map[pc.deviceId] = pc
            _pcs.value = map.values.toList()
        }
        // Automatically update saved paired PC IP/port on DHCP change matching deviceId
        val saved = Prefs.loadPairedPc(ctx)
        if (saved != null &&
            saved.deviceId.isNotBlank() &&
            saved.deviceId == pc.deviceId &&
            (saved.ip != pc.ip || saved.port != pc.port)
        ) {
            val updated = saved.copy(
                ip = pc.ip,
                port = pc.port,
                name = pc.name.ifBlank { saved.name },
                customName = saved.customName
            )
            Prefs.savePairedPc(ctx, updated)
            LiteLinkService.logEvent("PC IP updated to ${pc.ip}:${pc.port}")
            LiteLinkService.notifyPairedPcUpdated(updated)
        }
    }

    private fun pruneStale() {
        synchronized(map) {
            val now = System.currentTimeMillis()
            val changed = map.entries.removeAll { it.value.source == "wifi" && now - it.value.lastSeenMs > 25_000 }
            if (changed) _pcs.value = map.values.toList()
        }
    }

    private fun localIpv4Address(ctx: Context): String? = runCatching {
        val cm = ctx.applicationContext.getSystemService(ConnectivityManager::class.java)
        if (cm != null) {
            val wifiNetwork = cm.allNetworks.firstOrNull { net ->
                val caps = cm.getNetworkCapabilities(net) ?: return@firstOrNull false
                caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)
            }
            val wifiIp = wifiNetwork?.let { net ->
                cm.getLinkProperties(net)?.linkAddresses
                    ?.mapNotNull { it.address as? Inet4Address }
                    ?.firstOrNull { !it.isLoopbackAddress }
                    ?.hostAddress
            }
            if (!wifiIp.isNullOrBlank()) return@runCatching wifiIp
        }
        val interfaces = NetworkInterface.getNetworkInterfaces()
        while (interfaces.hasMoreElements()) {
            val ni = interfaces.nextElement()
            if (!ni.isUp || ni.isLoopback) continue
            for (addr in ni.inetAddresses) {
                if (addr is Inet4Address && !addr.isLoopbackAddress) {
                    return@runCatching addr.hostAddress
                }
            }
        }
        null
    }.getOrNull()

    private fun broadcastAddresses(): List<InetAddress> {
        val out = mutableListOf(InetAddress.getByName("255.255.255.255"))
        runCatching {
            val interfaces = NetworkInterface.getNetworkInterfaces()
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
