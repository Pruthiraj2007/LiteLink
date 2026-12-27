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
                    .build()
                client.newCall(req).execute().use { resp ->
                    if (!resp.isSuccessful) {
                        return@withContext AndroidUpdateState.Error("Could not reach GitHub Releases (HTTP ${resp.code})")
                    }
                    val json = JSONObject(resp.body?.string().orEmpty())
                    val tag = json.optString("tag_name").removePrefix("v")
                    val title = json.optString("name", "LiteLink v$tag")
                    val body = json.optString("body").take(500)
                    val htmlUrl = json.optString("html_url", RELEASES_URL)

                    if (isNewer(tag, currentVersion)) {
                        AndroidUpdateState.Available(tag, title, body, htmlUrl)
                    } else {
                        AndroidUpdateState.UpToDate(currentVersion)
                    }
                }
            }.getOrElse {
                AndroidUpdateState.Error("Offline or unable to check GitHub Releases.")
            }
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
