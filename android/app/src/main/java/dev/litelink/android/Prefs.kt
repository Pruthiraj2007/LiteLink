package dev.litelink.android

import android.content.Context
import android.os.Build
import java.util.UUID

data class PairedPc(
    val deviceId: String,
    val name: String,
    val ip: String,
    val port: Int,
    val token: String
)

object Prefs {
    private const val PREF_NAME = "litelink_prefs"

    private fun prefs(ctx: Context) = ctx.getSharedPreferences(PREF_NAME, Context.MODE_PRIVATE)

    fun deviceId(ctx: Context): String {
        val p = prefs(ctx)
        val existing = p.getString("device_id", null)
        if (!existing.isNullOrBlank()) return existing
        return ("and-" + UUID.randomUUID().toString().take(12)).also {
            p.edit().putString("device_id", it).apply()
        }
    }

    fun deviceName(ctx: Context): String =
        prefs(ctx).getString("device_name", null) ?: Build.MODEL

    fun isDarkTheme(ctx: Context): Boolean =
        prefs(ctx).getBoolean("dark_theme", true)

    fun setDarkTheme(ctx: Context, dark: Boolean) {
        prefs(ctx).edit().putBoolean("dark_theme", dark).apply()
    }

    fun savePairedPc(ctx: Context, pc: PairedPc) {
        prefs(ctx).edit()
            .putString("pc_id", pc.deviceId)
            .putString("pc_name", pc.name)
            .putString("pc_ip", pc.ip)
            .putInt("pc_port", pc.port)
            .putString("pc_token", pc.token)
            .apply()
    }

    fun loadPairedPc(ctx: Context): PairedPc? {
        val p = prefs(ctx)
        val token = p.getString("pc_token", null)?.trim()
        val ip = p.getString("pc_ip", null)?.trim()
        if (token.isNullOrBlank() || ip.isNullOrBlank()) return null
        val deviceId = p.getString("pc_id", "")?.trim().orEmpty()
        return PairedPc(
            deviceId = deviceId,
            name = p.getString("pc_name", "Windows PC") ?: "Windows PC",
            ip = ip,
            port = p.getInt("pc_port", 47890),
            token = token
        )
    }

    fun clearPairedPc(ctx: Context) {
        prefs(ctx).edit()
            .remove("pc_id")
            .remove("pc_name")
            .remove("pc_ip")
            .remove("pc_port")
            .remove("pc_token")
            .apply()
    }
}
