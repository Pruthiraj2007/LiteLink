package dev.litelink.android

import android.app.Notification
import android.content.ComponentName
import android.content.Context
import android.media.session.MediaController
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.json.JSONObject

class NotificationMirrorService : NotificationListenerService() {
    companion object {
        @Volatile
        var instance: NotificationMirrorService? = null

        /** Rebind the listener if Notification Access is granted but Android dropped the service. */
        fun rebindIfNeeded(ctx: Context) {
            if (instance == null && LiteLinkService.hasNotificationAccess(ctx)) {
                runCatching {
                    requestRebind(ComponentName(ctx, NotificationMirrorService::class.java))
                }
            }
        }
    }

    override fun onListenerConnected() {
        instance = this
    }

    override fun onListenerDisconnected() {
        instance = null
    }

    override fun onDestroy() {
        instance = null
        super.onDestroy()
    }

    override fun onNotificationPosted(sbn: StatusBarNotification) {
        if (sbn.packageName == packageName) return
        if ((sbn.notification.flags and Notification.FLAG_GROUP_SUMMARY) != 0) return

        val extras = sbn.notification.extras ?: return
        val title = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString()
            ?: extras.getCharSequence(Notification.EXTRA_TITLE_BIG)?.toString()
            ?: ""
        val bigText = extras.getCharSequence(Notification.EXTRA_BIG_TEXT)?.toString().orEmpty()
        val normalText = extras.getCharSequence(Notification.EXTRA_TEXT)?.toString().orEmpty()
        val linesText = extras.getCharSequenceArray(Notification.EXTRA_TEXT_LINES)
            ?.filterNotNull()
            ?.takeLast(3)
            ?.joinToString(" • ") { it.toString() }
            .orEmpty()
        val body = when {
            bigText.isNotBlank() -> bigText
            normalText.isNotBlank() -> normalText
            linesText.isNotBlank() -> linesText
            else -> ""
        }
        if (title.isBlank() && body.isBlank()) return

        val appLabel = runCatching {
            val ai = packageManager.getApplicationInfo(sbn.packageName, 0)
            packageManager.getApplicationLabel(ai).toString()
        }.getOrDefault(sbn.packageName)

        // Forward active media player track title & artist straight to PC Media Remote!
        if (sbn.notification.category == Notification.CATEGORY_TRANSPORT ||
            extras.containsKey(Notification.EXTRA_MEDIA_SESSION)
        ) {
            val token = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                extras.getParcelable(Notification.EXTRA_MEDIA_SESSION, MediaSession.Token::class.java)
            } else {
                @Suppress("DEPRECATION")
                extras.getParcelable(Notification.EXTRA_MEDIA_SESSION)
            }
            val isPlaying = runCatching {
                token?.let {
                    MediaController(this, it).playbackState?.state == PlaybackState.STATE_PLAYING
                } ?: false
            }.getOrDefault(false)

            LiteLinkService.activeInstance?.sendJson(JSONObject().apply {
                put("type", "media_update")
                put("title", title)
                put("artist", if (body.isNotBlank()) "$body • $appLabel" else appLabel)
                put("playing", isPlaying)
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
