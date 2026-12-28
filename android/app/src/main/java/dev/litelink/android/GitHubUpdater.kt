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
                    val tag = json.optString("tag_name").removePrefix("v")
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
        val isArm64 = android.os.Build.SUPPORTED_ABIS.any { it.contains("arm64") }
        var universal: String? = null
        var arm64: String? = null
        for (i in 0 until assets.length()) {
            val a = assets.optJSONObject(i) ?: continue
            val name = a.optString("name")
            val url = a.optString("browser_download_url")
            if (url.isBlank()) continue
            if (name.contains("arm64-v8a", ignoreCase = true) && name.endsWith(".apk", ignoreCase = true)) {
                arm64 = url
            } else if (name.contains("Universal", ignoreCase = true) && name.endsWith(".apk", ignoreCase = true)) {
                universal = url
            }
        }
        return if (isArm64) (arm64 ?: universal) else (universal ?: arm64)
    }

    private fun isNewer(latest: String, current: String): Boolean {
        val l = latest.split(".").map { it.toIntOrNull() ?: 0 }
        val c = current.split(".").map { it.toIntOrNull() ?: 0 }
        for (i in 0..2) {
            val lv = l.getOrElse(i) { 0 }
            val cv = c.getOrElse(i) { 0 }
            if (lv != cv) return lv > cv
        }
        return false
    }
}
