package dev.litelink.android.core

data class ChangelogEntry(
    val version: String,
    val title: String,
    val highlights: List<String>
)

object ChangelogData {
    val entries: List<ChangelogEntry> = listOf(
        ChangelogEntry(
            version = "1.0.14",
            title = "Rename Paired Devices, Transfer Cancel & Notification Hub",
            highlights = listOf(
                "Rename paired devices with persistent custom nicknames and 1-tap Reset (no reconnect needed).",
                "Cancel active file transfers from either Desktop or Android (including the Notification Shade) with partial file cleanup.",
                "Minimal Android Notification Center Hub: PC name + PC battery indicator when idle, always-visible Push Clip / Send File / Ring PC buttons, and automatic PC Media Controls card.",
                "5 selectable PC battery designs in Settings → Appearance (Airy Bar, Circular Ring, Fuel Cells, Battery Icon, Fill-Sweep Pill) rendered live on Home and in notifications."
            )
        ),
        ChangelogEntry(
            version = "1.0.13",
            title = "Cross-Device Connectivity & Windows Fixes",
            highlights = listOf(
                "Android now runs UDP discovery inside LiteLinkService (single-socket guard) so background mode auto-updates PC IP on DHCP changes.",
                "Desktop fixes firewall path false-positives, evicts stale WebSocket sessions on reconnect, widens Wi-Fi scan timeout to 500ms, and fixes About links.",
                "Added Paired/Online badges on Desktop Nearby Wi-Fi list, clearer PIN request label, wider Manual IP field, and dashed Files dropzone."
            )
        ),
        ChangelogEntry(
            version = "1.0.12",
            title = "Signed Release & Live-Verified Pixel Polish",
            highlights = listOf(
                "Fixed indeterminate progress bar overload for Material 3 Compose build compatibility.",
                "Delivers all live-verified Android pixel fixes from v1.0.11 across signed APKs and Desktop releases."
            )
        ),
        ChangelogEntry(
            version = "1.0.11",
            title = "Live-Verified Android Pixel Polish",
            highlights = listOf(
                "Moved Online pill next to endpoint so full PC names fit cleanly without truncation.",
                "Added distinct speaker − / + volume icons and smooth pill progress bars (removed Material 3 gap/stop dots).",
                "Connect tab marks already-paired PCs cleanly with Paired/Saved badge and improves scan spinner visibility.",
                "Added crisp outer ring to the selected theme swatch in Settings > Appearance."
            )
        ),
        ChangelogEntry(
            version = "1.0.10",
            title = "UI Polish & Android 16 Audio Controls",
            highlights = listOf(
                "Unified AiryCard borders and rounded pill buttons across Connect, Files, Settings, and About.",
                "Fixed PC Hero card layout (removed duplicate phone battery line, prevented Online pill clipping) and sized media/top-bar controls for narrow screens.",
                "Added MediaController fallback for media/volume commands, live AudioFeedback sent to PC, and Android 16 Background Volume Control helper in Settings > Sync."
            )
        ),
        ChangelogEntry(
            version = "1.0.9",
            title = "Soft-Depth Airy Bento & PC Media Info",
            highlights = listOf(
                "Adopted Soft-Depth / Airy Bento theme with exact DESIGN.md Daylight & Midnight tokens, soft card edges, pill actions, and quick Sun/Moon header toggle.",
                "PC Media Player now shows live track title, artist, source app (Spotify, YMusic, Chrome, VLC), and dynamic Play/Pause state.",
                "Hardened PC-to-phone volume control on main thread with OEM step scaling (15 vs 150 steps), adjust/set fallback, and mute-state detection."
            )
        ),
        ChangelogEntry(
            version = "1.0.8",
            title = "Windows & Linux Firewall Helper",
            highlights = listOf(
                "Added non-blocking Public/Private Wi-Fi firewall detection and 1-click Fix Firewall (Admin / pkexec) on Desktop.",
                "Added firewall profile options during Windows setup."
            )
        ),
        ChangelogEntry(
            version = "1.0.6",
            title = "InkMD Overhaul & Reliability",
            highlights = listOf(
                "Redesigned modular UI with native + animated brand splash and 4-step Welcome Wizard.",
                "Live phone rename synced directly to your paired PC without re-pairing.",
                "Improved QR pairing supporting both litelink:// and http:// links plus Paste QR fallback.",
                "Added Quick Settings tile for one-tap clipboard push to PC.",
                "Tabbed Settings hub and dedicated About LiteLink screen."
            )
        ),
        ChangelogEntry(
            version = "1.0.5",
            title = "Theme Suite & Charging Telemetry",
            highlights = listOf(
                "Added 7 curated themes: Midnight, Daylight, AMOLED, Ocean, Nord, Emerald, and Sunset.",
                "Live charging speed detection (Fast vs Normal), wattage, and temperature sync.",
                "Improved notification mirroring stability on Android 13+."
            )
        ),
        ChangelogEntry(
            version = "1.0.4",
            title = "Share Sheet & Streaming Uploads",
            highlights = listOf(
                "Shared 64 KB chunked streaming uploads for large files with low memory footprint.",
                "Added Android Share menu receiver for files and plain text.",
                "Live upload and download progress indicators."
            )
        ),
        ChangelogEntry(
            version = "1.0.3",
            title = "6-Digit PIN Pairing & Media Remote",
            highlights = listOf(
                "Added 6-digit Laptop PIN pairing fallback alongside QR scanning.",
                "PC Media Remote controls for play/pause, skip, volume, and mute.",
                "Added Ring PC quick action."
            )
        ),
        ChangelogEntry(
            version = "1.0.2",
            title = "GitHub Releases Updater",
            highlights = listOf(
                "Built-in status-only update checker against GitHub Releases.",
                "ABI-aware APK download selection for arm64-v8a and armeabi-v7a."
            )
        ),
        ChangelogEntry(
            version = "1.0.1",
            title = "Active Subnet Discovery & Battery Tips",
            highlights = listOf(
                "Added active LAN subnet scanning and Bluetooth paired-device reference list.",
                "Added battery optimization exemption shortcut for reliable screen-off sync."
            )
        ),
        ChangelogEntry(
            version = "1.0.0",
            title = "Initial Local-First Release",
            highlights = listOf(
                "Direct Wi-Fi pairing with zero cloud relays.",
                "Two-way clipboard sync, file transfers, and notification mirroring.",
                "Persistent foreground sync service with automatic reconnection."
            )
        )
    )
}
