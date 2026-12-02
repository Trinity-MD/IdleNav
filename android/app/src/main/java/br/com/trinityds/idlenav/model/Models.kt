package br.com.trinityds.idlenav.model

import java.util.UUID

enum class LayoutMode(val maxSlots: Int) {
    SINGLE(1),
    SPLIT(2)
}

enum class RenderQuality(val key: String, val label: String) {
    NATIVE("native", "Nativo"),
    P720("720p", "720p"),
    P480("480p", "480p"),
    P360("360p", "360p"),
    P240("240p", "240p")
}

data class AccountConfig(
    val id: String = UUID.randomUUID().toString().take(8),
    val name: String,
    val url: String = "",
    val profileContextId: String = "acc_${UUID.randomUUID().toString().replace("-", "").take(12)}",
    val started: Boolean = true
)

data class AccountRuntimeState(
    val accountId: String,
    val currentUrl: String = "",
    val title: String = "",
    val loading: Boolean = false,
    val isRenderingSlot: Boolean = false,
    val isVideoKilled: Boolean = false
)

data class ExtensionItem(
    val id: String,
    val name: String,
    val version: String,
    val enabled: Boolean,
    val builtIn: Boolean,
    val sourceUri: String,
    val description: String = ""
)

data class TouchProtectionState(
    val active: Boolean = false,
    val dimPercent: Int = 92
)

data class AppUiState(
    val accounts: List<AccountConfig> = emptyList(),
    val runtimeStates: Map<String, AccountRuntimeState> = emptyMap(),
    val layoutMode: LayoutMode = LayoutMode.SINGLE,
    val slot1AccountId: String? = null,
    val slot2AccountId: String? = null,
    val globalIdleTotal: Boolean = false,
    val appInBackground: Boolean = false,
    val touchProtection: TouchProtectionState = TouchProtectionState(),
    val renderQuality: RenderQuality = RenderQuality.NATIVE,
    val pageZoomPct: Int = 100,
    val desktopMode: Boolean = false,
    val autoIdleOnMinimize: Boolean = true,
    val autoIdleOnTouchLock: Boolean = true,
    val globalMuted: Boolean = false,
    val showFloatingTouchButton: Boolean = true,
    val extensions: List<ExtensionItem> = emptyList(),
    val extensionStatusMessage: String? = null,
    val batteryExemptionGranted: Boolean = false,
    val showBlockIdlePanel: Boolean = false
) {
    val activeAccountsCount: Int
        get() = accounts.count { it.started && it.url.isNotBlank() }
}
