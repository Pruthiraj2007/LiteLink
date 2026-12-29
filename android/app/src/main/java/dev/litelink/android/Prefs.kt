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

    const val MAX_DEVICE_NAME_LEN = 48

    fun deviceName(ctx: Context): String {
        val custom = prefs(ctx).getString("device_name", null)?.trim()
        return if (!custom.isNullOrBlank()) custom else Build.MODEL
    }

    fun hasCustomDeviceName(ctx: Context): Boolean =
        !prefs(ctx).getString("device_name", null)?.trim().isNullOrBlank()

    fun setDeviceName(ctx: Context, name: String): Boolean {
        val cleaned = name.trim().replace(Regex("\\s+"), " ").take(MAX_DEVICE_NAME_LEN)
        if (cleaned.isBlank()) return false
        prefs(ctx).edit().putString("device_name", cleaned).apply()
        return true
    }

    fun resetDeviceName(ctx: Context) {
        prefs(ctx).edit().remove("device_name").apply()
    }

    fun hasCompletedOnboarding(ctx: Context): Boolean =
        prefs(ctx).getBoolean("onboarding_completed", false)

    fun setOnboardingCompleted(ctx: Context, done: Boolean) {
        prefs(ctx).edit().putBoolean("onboarding_completed", done).apply()
    }

    fun isDarkTheme(ctx: Context): Boolean =
        themeMode(ctx) != "light"

    fun setDarkTheme(ctx: Context, dark: Boolean) {
        setThemeMode(ctx, if (dark) "dark" else "light")
    }

    fun themeMode(ctx: Context): String {
        val p = prefs(ctx)
        p.getString("theme_mode", null)?.let { return it }
        return if (p.getBoolean("dark_theme", false)) "dark" else "light"
    }

    fun setThemeMode(ctx: Context, mode: String) {
        prefs(ctx).edit()
            .putString("theme_mode", mode)
            .putBoolean("dark_theme", mode != "light")
            .apply()
    }

    fun keepRunningInBackground(ctx: Context): Boolean =
        prefs(ctx).getBoolean("keep_running_bg", false)

    fun setKeepRunningInBackground(ctx: Context, enabled: Boolean) {
        prefs(ctx).edit().putBoolean("keep_running_bg", enabled).apply()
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
            name = p.getString("pc_name", "LiteLink PC") ?: "LiteLink PC",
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
