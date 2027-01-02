package dev.litelink.android

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject
import java.util.concurrent.TimeUnit

sealed class AndroidUpdateState {
    data object Idle : AndroidUpdateState()
    data object Checking : AndroidUpdateState()
    data class UpToDate(val version: String) : AndroidUpdateState()
    data class Available(
        val version: String,
        val title: String,
        val notes: String,
        val pageUrl: String
    ) : AndroidUpdateState()
    data class Error(val message: String) : AndroidUpdateState()
}

object GitHubUpdater {
    const val RELEASES_URL = "https://github.com/Pruthiraj2007/LiteLink/releases/latest"
    private const val LATEST_API = "https://api.github.com/repos/Pruthiraj2007/LiteLink/releases/latest"

    private val client = OkHttpClient.Builder()
        .connectTimeout(6, TimeUnit.SECONDS)
        .readTimeout(10, TimeUnit.SECONDS)
        .build()

    suspend fun checkLatest(currentVersion: String = BuildConfig.VERSION_NAME): AndroidUpdateState =
        withContext(Dispatchers.IO) {
            if (BuildConfig.BUILD_TYPE == "beta") {
                return@withContext AndroidUpdateState.Error(
                    "In-app updates are disabled on Beta builds (stable Release APKs use a different package ID and cannot upgrade Beta in place)."
                )
            }
            runCatching {
                val req = Request.Builder()
                    .url(LATEST_API)
                    .header("User-Agent", "LiteLink-Android/$currentVersion")
                    .header("Accept", "application/vnd.github+json")
                    .header("X-GitHub-Api-Version", "2022-11-28")
                    .build()
                client.newCall(req).execute().use { resp ->
                    if (!resp.isSuccessful) {
                        val hint = if (resp.code == 403 || resp.code == 429) {
                            "GitHub API rate limit reached (HTTP ${resp.code}). Try again later or open Releases."
                        } else {
                            "Could not reach GitHub Releases (HTTP ${resp.code})."
                        }
                        return@withContext AndroidUpdateState.Error(hint)
                    }
                    val json = JSONObject(resp.body?.string().orEmpty())
                    val tag = json.optString("tag_name").trim().removePrefix("v").removePrefix("V")
                    val title = json.optString("name", "LiteLink v$tag")
                    val body = json.optString("body").take(500)
                    val htmlUrl = json.optString("html_url", RELEASES_URL)

                    val directApkUrl = pickBestApkUrl(json.optJSONArray("assets"))
                    if (isNewer(tag, currentVersion)) {
                        AndroidUpdateState.Available(tag, title, body, directApkUrl ?: htmlUrl)
                    } else {
                        AndroidUpdateState.UpToDate(currentVersion)
                    }
                }
            }.getOrElse { err ->
                val detail = err.localizedMessage?.take(120) ?: err.javaClass.simpleName
                AndroidUpdateState.Error("Update check failed: $detail")
            }
        }

    private fun pickBestApkUrl(assets: org.json.JSONArray?): String? {
        if (assets == null) return null
        val abis = android.os.Build.SUPPORTED_ABIS.map { it.lowercase() }
        val isArm64 = abis.any { it.contains("arm64") }
        val isArmV7 = abis.any { it.contains("armeabi-v7a") }
        var arm64: String? = null
        var armV7: String? = null
        var universal: String? = null
        var genericApk: String? = null
        for (i in 0 until assets.length()) {
            val a = assets.optJSONObject(i) ?: continue
            val name = a.optString("name")
            val url = a.optString("browser_download_url")
            if (url.isBlank() || !name.endsWith(".apk", ignoreCase = true)) continue
            when {
                name.contains("arm64-v8a", ignoreCase = true) -> arm64 = url
                name.contains("armeabi-v7a", ignoreCase = true) -> armV7 = url
                name.contains("universal", ignoreCase = true) -> universal = url
                genericApk == null -> genericApk = url
            }
        }
        return when {
            isArm64 -> arm64 ?: universal ?: genericApk ?: armV7
            isArmV7 -> armV7 ?: universal ?: genericApk ?: arm64
            else -> universal ?: genericApk ?: arm64 ?: armV7
        }
    }

    private data class SemVer(val core: List<Int>, val preRelease: String?)

    private fun parseSemVer(raw: String): SemVer {
        val clean = raw.trim().removePrefix("v").removePrefix("V").substringBefore('+')
        val dash = clean.indexOf('-')
        val coreStr = if (dash >= 0) clean.substring(0, dash) else clean
        val pre = if (dash >= 0) clean.substring(dash + 1).ifBlank { null } else null
        val core = coreStr.split(".").map { it.toIntOrNull() ?: 0 }
        return SemVer(core, pre)
    }

    private fun comparePreRelease(a: String?, b: String?): Int {
        // Stable (null) is greater than any pre-release (e.g. 0.5.1 > 0.5.1-beta.1).
        if (a == null && b == null) return 0
        if (a == null) return 1
        if (b == null) return -1
        val pa = a.split(".")
        val pb = b.split(".")
        val n = maxOf(pa.size, pb.size)
        for (i in 0 until n) {
            val ta = pa.getOrNull(i) ?: return -1
            val tb = pb.getOrNull(i) ?: return 1
            val na = ta.toIntOrNull()
            val nb = tb.toIntOrNull()
            val cmp = when {
                na != null && nb != null -> na.compareTo(nb)
                na != null -> -1 // numeric identifiers have lower precedence than non-numeric
                nb != null -> 1
                else -> ta.compareTo(tb)
            }
            if (cmp != 0) return cmp
        }
        return 0
    }

    internal fun isNewer(latest: String, current: String): Boolean {
        val l = parseSemVer(latest)
        val c = parseSemVer(current)
        val maxLen = maxOf(l.core.size, c.core.size, 3)
        for (i in 0 until maxLen) {
            val lv = l.core.getOrElse(i) { 0 }
            val cv = c.core.getOrElse(i) { 0 }
            if (lv != cv) return lv > cv
        }
        return comparePreRelease(l.preRelease, c.preRelease) > 0
    }
}
