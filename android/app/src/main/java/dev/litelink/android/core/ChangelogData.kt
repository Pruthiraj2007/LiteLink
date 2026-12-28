package dev.litelink.android.core

data class ChangelogEntry(
    val version: String,
    val title: String,
    val highlights: List<String>
)

object ChangelogData {
    val entries: List<ChangelogEntry> = listOf(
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
