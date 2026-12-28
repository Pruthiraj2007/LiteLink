package dev.litelink.android.core

import dev.litelink.android.BuildConfig

object AppInfo {
    const val APP_NAME = "LiteLink"
    const val TAGLINE = "Local-first phone & PC companion"
    val VERSION_NAME: String get() = BuildConfig.VERSION_NAME
    val VERSION_CODE: Int get() = BuildConfig.VERSION_CODE
    const val LICENSE = "MIT License"
    const val AUTHOR = "Pruthiraj Lenka"
    const val REPO_URL = "https://github.com/Pruthiraj2007/LiteLink"
    const val RELEASES_URL = "https://github.com/Pruthiraj2007/LiteLink/releases/latest"
    const val ISSUES_URL = "https://github.com/Pruthiraj2007/LiteLink/issues"
    const val DEFAULT_PORT = 47890
}
