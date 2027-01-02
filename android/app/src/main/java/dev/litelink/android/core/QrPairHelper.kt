package dev.litelink.android.core

import android.content.Context
import android.net.Uri
import android.os.Build
import dev.litelink.android.PairedPc
import dev.litelink.android.Prefs
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONObject
import java.net.ConnectException
import java.net.SocketTimeoutException
import java.net.UnknownHostException

data class QrPairParams(
    val ip: String,
    val port: Int,
    val token: String,
    val scheme: String = "http"
)

object QrPairHelper {

    /**
     * Parses both supported LiteLink QR formats:
     * - litelink://pair?ip=<ip>&port=<port>&token=<token>
     * - http://<ip>:<port>/?token=<token> (also handles missing trailing slash)
     */
    fun parseQrUri(raw: String): Result<QrPairParams> = runCatching {
        val cleaned = raw.trim().replace(Regex("[\\r\\n\\t]+"), "")
        if (cleaned.isBlank()) {
            error("QR code is empty. Scan the code shown in LiteLink on your PC.")
        }

        val uri = runCatching { Uri.parse(cleaned) }.getOrNull()
            ?: error("Could not read QR link format. Expected litelink://pair?… or http://<ip>:<port>/?token=…")

        val scheme = uri.scheme?.lowercase().orEmpty()
        when (scheme) {
            "litelink" -> {
                if (!uri.host.equals("pair", ignoreCase = true)) {
                    error("Not a LiteLink pairing QR code. Open Connect on your PC.")
                }
                val ip = uri.getQueryParameter("ip")?.trim().orEmpty()
                if (ip.isBlank()) error("QR code is missing your PC's IP address.")
                if (ip.any { it <= ' ' || it == '/' || it == '\\' || it == '?' || it == '#' || it == '@' }) {
                    error("QR code contains an invalid PC address.")
                }
                val rawPort = uri.getQueryParameter("port")?.trim()
                val port = parseValidPort(rawPort)
                val token = uri.getQueryParameter("token")?.trim()?.ifBlank { null }
                    ?: uri.getQueryParameter("qr_token")?.trim()?.ifBlank { null }
                    .orEmpty()
                if (token.isBlank()) error("QR code is missing its pairing token.")
                QrPairParams(ip = ip, port = port, token = token, scheme = "http")
            }

            "http", "https" -> {
                val host = uri.host?.trim().orEmpty()
                if (host.isBlank()) error("HTTP QR link is missing your PC's IP address.")
                val port = if (uri.port > 0) {
                    uri.port
                } else if (scheme == "https") {
                    443
                } else {
                    AppInfo.DEFAULT_PORT
                }
                if (port !in 1..65535) error("Invalid port number ($port) in QR link.")
                val token = uri.getQueryParameter("token")?.trim()?.ifBlank { null }
                    ?: uri.getQueryParameter("qr_token")?.trim()?.ifBlank { null }
                    .orEmpty()
                if (token.isBlank()) error("HTTP QR link is missing its pairing token.")
                QrPairParams(ip = host, port = port, token = token, scheme = scheme)
            }

            else -> {
                val label = if (scheme.isBlank()) "unknown" else scheme
                error(
                    "Unsupported QR scheme \"$label\". Scan the LiteLink QR code or paste a litelink://pair?…, http://…/?token=…, or https://…/?token=… link."
                )
            }
        }
    }

    private fun parseValidPort(rawPort: String?): Int {
        if (rawPort.isNullOrBlank()) return AppInfo.DEFAULT_PORT
        val parsed = rawPort.toIntOrNull()
            ?: error("Invalid port \"$rawPort\" in QR code.")
        if (parsed !in 1..65535) {
            error("Port $parsed is out of range (1–65535).")
        }
        return parsed
    }

    suspend fun pairFromQrUri(
        context: Context,
        http: OkHttpClient,
        raw: String
    ): Result<PairedPc> = withContext(Dispatchers.IO) {
        val params = parseQrUri(raw).getOrElse { return@withContext Result.failure(it) }

        if (params.ip == "127.0.0.1" || params.ip == "::1" || params.ip.equals("localhost", ignoreCase = true)) {
            return@withContext Result.failure(
                IllegalStateException(
                    "QR contains loopback address (${params.ip}). Connect your PC to Wi-Fi and refresh the QR code."
                )
            )
        }

        val targetScheme = when (params.scheme.lowercase()) {
            "http", "https" -> params.scheme.lowercase()
            else -> return@withContext Result.failure(
                IllegalArgumentException("Unsupported QR scheme: ${params.scheme}")
            )
        }
        val urlHost = if (params.ip.contains(':')) "[${params.ip}]" else params.ip

        runCatching {
            val body = JSONObject().apply {
                put("qr_token", params.token)
                put("device_id", Prefs.deviceId(context))
                put("device_name", Prefs.deviceName(context))
                put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
                put("platform", "android")
            }.toString()

            val req = Request.Builder()
                .url("$targetScheme://$urlHost:${params.port}/api/pair/qr")
                .post(body.toRequestBody("application/json".toMediaType()))
                .build()

            try {
                http.newCall(req).execute().use { resp ->
                    val text = resp.body?.string().orEmpty()
                    val json = runCatching { JSONObject(text) }.getOrNull()
                    if (!resp.isSuccessful || json == null || !json.optBoolean("ok")) {
                        val serverErr = json?.optString("error")?.trim()?.ifBlank { null }
                        val message = when {
                            serverErr != null -> serverErr
                            resp.code == 401 || resp.code == 403 ->
                                "Invalid or expired QR token. Refresh the QR code on your PC and try again."
                            else ->
                                "Pairing rejected by ${params.ip}:${params.port} (HTTP ${resp.code})."
                        }
                        error(message)
                    }
                    val token = json.optString("token").trim()
                    if (token.isBlank()) {
                        error("PC approved QR without returning a pairing token. Please try again.")
                    }
                    PairedPc(
                        deviceId = json.optString("pc_device_id"),
                        name = json.optString("pc_name", "LiteLink PC").ifBlank { "LiteLink PC" },
                        ip = params.ip,
                        port = params.port,
                        token = token
                    )
                }
            } catch (t: SocketTimeoutException) {
                error(
                    "Timed out reaching ${params.ip}:${params.port}. Check both devices are on the same Wi-Fi and allow port ${params.port} in your PC firewall."
                )
            } catch (t: ConnectException) {
                error(
                    "Connection refused at ${params.ip}:${params.port}. Make sure LiteLink is running on your PC and firewall allows port ${params.port}."
                )
            } catch (t: UnknownHostException) {
                error("Could not resolve host \"${params.ip}\". Double-check the QR link.")
            }
        }
    }
}
