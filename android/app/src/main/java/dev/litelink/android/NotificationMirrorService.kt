package dev.litelink.android

import android.app.Notification
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.json.JSONObject

class NotificationMirrorService : NotificationListenerService() {
    companion object {
        @Volatile
        var instance: NotificationMirrorService? = null
    }

    override fun onListenerConnected() {
        instance = this
    }

    override fun onListenerDisconnected() {
        instance = null
    }

    override fun onNotificationPosted(sbn: StatusBarNotification) {
        if (sbn.packageName == packageName) return
        val extras = sbn.notification.extras
        val title = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty()
        val body = extras.getCharSequence(Notification.EXTRA_TEXT)?.toString().orEmpty()
        if (title.isBlank() && body.isBlank()) return

        val appLabel = runCatching {
            val ai = packageManager.getApplicationInfo(sbn.packageName, 0)
            packageManager.getApplicationLabel(ai).toString()
        }.getOrDefault(sbn.packageName)

        // Forward active media player track title & artist straight to PC Media Remote!
        if (sbn.notification.category == Notification.CATEGORY_TRANSPORT ||
            extras.containsKey(Notification.EXTRA_MEDIA_SESSION)
        ) {
            LiteLinkService.activeInstance?.sendJson(JSONObject().apply {
                put("type", "media_update")
                put("title", title)
                put("artist", if (body.isNotBlank()) "$body • $appLabel" else appLabel)
                put("playing", true)
            })
            return
        }

        if (sbn.isOngoing) return

        LiteLinkService.recordNotifItem(
            MirroredNotifItem(id = sbn.key, app = appLabel, title = title, body = body)
        )
        LiteLinkService.activeInstance?.sendJson(JSONObject().apply {
            put("type", "notification")
            put("id", sbn.key)
            put("app", appLabel)
            put("package_name", sbn.packageName)
            put("title", title)
            put("body", body)
        })
    }

    override fun onNotificationRemoved(sbn: StatusBarNotification) {
        LiteLinkService.activeInstance?.sendJson(JSONObject().apply {
            put("type", "notification_removed")
            put("id", sbn.key)
        })
    }
}
