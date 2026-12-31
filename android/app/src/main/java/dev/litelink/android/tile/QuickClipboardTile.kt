package dev.litelink.android.tile

import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import android.widget.Toast
import dev.litelink.android.LiteLinkService
import dev.litelink.android.MainActivity
import dev.litelink.android.Prefs

class QuickClipboardTile : TileService() {

    override fun onStartListening() {
        super.onStartListening()
        refreshTileState()
    }

    override fun onClick() {
        super.onClick()
        val paired = Prefs.loadPairedPc(this)
        if (paired == null) {
            Toast.makeText(this, "Pair a PC in LiteLink first", Toast.LENGTH_SHORT).show()
            openMainActivity()
            return
        }

        LiteLinkService.start(this)
        val svc = LiteLinkService.activeInstance
        if (svc == null) {
            Toast.makeText(this, "Starting LiteLink sync…", Toast.LENGTH_SHORT).show()
            openMainActivity()
            return
        }

        val pushed = svc.pushClipboardNow(auto = false)
        if (pushed) {
            qsTile?.let { tile ->
                tile.state = Tile.STATE_ACTIVE
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    tile.subtitle = "Sent to ${paired.displayName}"
                }
                tile.updateTile()
            }
            Toast.makeText(this, "Clipboard sent to ${paired.displayName}", Toast.LENGTH_SHORT).show()
        } else {
            Toast.makeText(this, "Copy text first, then tap again", Toast.LENGTH_SHORT).show()
            refreshTileState()
        }
    }

    private fun refreshTileState() {
        val tile = qsTile ?: return
        val paired = Prefs.loadPairedPc(this)
        val connected = LiteLinkService.connected.value
        tile.label = "Push Clipboard"
        tile.state = when {
            paired == null -> Tile.STATE_UNAVAILABLE
            connected -> Tile.STATE_ACTIVE
            else -> Tile.STATE_INACTIVE
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            tile.subtitle = when {
                paired == null -> "Not paired"
                connected -> paired.displayName
                else -> "Offline"
            }
        }
        tile.updateTile()
    }

    private fun openMainActivity() {
        val intent = Intent(this, MainActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            val pending = PendingIntent.getActivity(
                this,
                0,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
            startActivityAndCollapse(pending)
        } else {
            @Suppress("DEPRECATION")
            startActivityAndCollapse(intent)
        }
    }
}
