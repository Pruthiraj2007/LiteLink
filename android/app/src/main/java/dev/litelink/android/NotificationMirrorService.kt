package dev.litelink.android

import android.app.Notification
import android.content.ComponentName
import android.content.Context
import android.media.AudioManager
import android.media.session.MediaController
import android.media.session.MediaSession
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.os.Build
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.json.JSONObject

class NotificationMirrorService : NotificationListenerService() {
    companion object {
        @Volatile
        var instance: NotificationMirrorService? = null

        @Volatile
        var activeMediaToken: MediaSession.Token? = null

        /** Rebind the listener if Notification Access is granted but Android dropped the service. */
        fun rebindIfNeeded(ctx: Context) {
            if (instance == null && LiteLinkService.hasNotificationAccess(ctx)) {
                runCatching {
                    requestRebind(ComponentName(ctx, NotificationMirrorService::class.java))
                }
            }
        }

        private fun pickActiveController(ctx: Context): MediaController? {
            if (LiteLinkService.hasNotificationAccess(ctx)) {
                val msm = ctx.getSystemService(MediaSessionManager::class.java)
                val comp = ComponentName(ctx, NotificationMirrorService::class.java)
                val sessions = runCatching { msm?.getActiveSessions(comp) }.getOrNull().orEmpty()
                val playing = sessions.firstOrNull {
                    it.playbackState?.state == PlaybackState.STATE_PLAYING
                }
                if (playing != null) return playing
                if (sessions.isNotEmpty()) return sessions.first()
            }
            return activeMediaToken?.let { token ->
                runCatching { MediaController(ctx, token) }.getOrNull()
            }
        }

        /** Control the active media session via authorized NotificationListenerService token. */
        fun tryControlActiveMedia(ctx: Context, action: String): Boolean {
            val controller = pickActiveController(ctx) ?: return false
            return runCatching {
                when (action) {
                    "play_pause" -> {
                        val isPlaying = controller.playbackState?.state == PlaybackState.STATE_PLAYING
                        if (isPlaying) controller.transportControls.pause()
                        else controller.transportControls.play()
                        true
                    }
                    "next" -> {
                        controller.transportControls.skipToNext()
                        true
                    }
                    "prev" -> {
                        controller.transportControls.skipToPrevious()
                        true
                    }
                    "vol_up", "volume_up" -> {
                        controller.adjustVolume(AudioManager.ADJUST_RAISE, AudioManager.FLAG_SHOW_UI)
                        true
                    }
                    "vol_down", "volume_down" -> {
                        controller.adjustVolume(AudioManager.ADJUST_LOWER, AudioManager.FLAG_SHOW_UI)
                        true
                    }
                    "mute" -> {
                        controller.adjustVolume(AudioManager.ADJUST_TOGGLE_MUTE, AudioManager.FLAG_SHOW_UI)
                        true
                    }
                    else -> false
                }
            }.getOrDefault(false)
        }
    }

    // Bounded set of notification keys we actually forwarded so removals for skipped/ongoing
    // notifications are never echoed to the PC.
    private val forwardedKeys = LinkedHashSet<String>()

    private fun trackForwardedKey(key: String) {
        synchronized(forwardedKeys) {
            forwardedKeys.remove(key)
            forwardedKeys.add(key)
            while (forwardedKeys.size > 256) {
                val it = forwardedKeys.iterator()
                if (it.hasNext()) {
                    it.next()
                    it.remove()
                }
            }
        }
    }

    override fun onListenerConnected() {
        instance = this
        if (LiteLinkService.activeInstance == null) {
            LiteLinkService.cancelStaleMediaNotification(this)
        }
    }

    override fun onListenerDisconnected() {
        instance = null
    }

    override fun onDestroy() {
        instance = null
        synchronized(forwardedKeys) { forwardedKeys.clear() }
        super.onDestroy()
    }

    override fun onNotificationPosted(sbn: StatusBarNotification) {
        if (sbn.packageName == packageName) return
        val flags = sbn.notification.flags
        if ((flags and Notification.FLAG_GROUP_SUMMARY) != 0) return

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
            if (token != null) {
                activeMediaToken = token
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

        // Filter background/service/ongoing/non-clearable alerts after media forwarding.
        val category = sbn.notification.category
        if (sbn.isOngoing ||
            (flags and Notification.FLAG_FOREGROUND_SERVICE) != 0 ||
            (flags and Notification.FLAG_NO_CLEAR) != 0 ||
            category == Notification.CATEGORY_SERVICE ||
            category == Notification.CATEGORY_STATUS
        ) {
            return
        }

        // Suppress duplicate app label when title simply repeats the app name.
        val trimmedTitle = title.trim()
        val trimmedBody = body.trim()
        val displayTitle: String
        val displayBody: String
        if (trimmedTitle.equals(appLabel.trim(), ignoreCase = true)) {
            if (trimmedBody.isBlank()) return
            displayTitle = trimmedBody
            displayBody = ""
        } else {
            displayTitle = trimmedTitle
            displayBody = trimmedBody
        }
        if (displayTitle.isBlank() && displayBody.isBlank()) return

        trackForwardedKey(sbn.key)
        LiteLinkService.recordNotifItem(
            MirroredNotifItem(id = sbn.key, app = appLabel, title = displayTitle, body = displayBody)
        )
        LiteLinkService.activeInstance?.sendJson(JSONObject().apply {
            put("type", "notification")
            put("id", sbn.key)
            put("app", appLabel)
            put("package_name", sbn.packageName)
            put("title", displayTitle)
            put("body", displayBody)
        })
    }

    override fun onNotificationRemoved(sbn: StatusBarNotification) {
        val wasForwarded = synchronized(forwardedKeys) { forwardedKeys.remove(sbn.key) }
        if (!wasForwarded) return
        LiteLinkService.removeNotifItem(sbn.key)
        LiteLinkService.activeInstance?.sendJson(JSONObject().apply {
            put("type", "notification_removed")
            put("id", sbn.key)
        })
    }
}
