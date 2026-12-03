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

data class CatalogExtension(
    val id: String,
    val name: String,
    val version: String,
    val game: String = "Geral",
    val author: String = "",
    val description: String = "",
    val matches: List<String> = emptyList(),
    val runAt: String = "document_start",
    val world: String = "MAIN",
    val scripts: List<String> = emptyList()
)

data class InstalledPlugin(
    val id: String,
    val name: String,
    val version: String,
    val game: String = "Geral",
    val author: String = "",
    val description: String = "",
    val matches: List<String> = emptyList(),
    val runAt: String = "document_start",
    val world: String = "MAIN",
    val enabled: Boolean = true,
    val scriptFiles: List<String> = emptyList(),
    val installedAt: Long = 0L
)

data class ExtensionCatalogState(
    val loading: Boolean = false,
    val busyExtensionId: String? = null,
    val catalog: List<CatalogExtension> = emptyList(),
    val installed: List<InstalledPlugin> = emptyList(),
    val lastError: String? = null,
    val statusMessage: String? = null
) {
    fun availableUpdateFor(pluginId: String): CatalogExtension? {
        val local = installed.firstOrNull { it.id == pluginId } ?: return null
        val remote = catalog.firstOrNull { it.id == pluginId } ?: return null
        return if (compareVersions(remote.version, local.version) > 0) remote else null
    }

    val updatesAvailableCount: Int
        get() = installed.count { availableUpdateFor(it.id) != null }

    companion object {
        fun compareVersions(a: String, b: String): Int {
            val pa = a.trim().removePrefix("v").split(".", "-", "+")
                .mapNotNull { part -> part.takeWhile { it.isDigit() }.toIntOrNull() }
            val pb = b.trim().removePrefix("v").split(".", "-", "+")
                .mapNotNull { part -> part.takeWhile { it.isDigit() }.toIntOrNull() }
            val len = maxOf(pa.size, pb.size)
            for (i in 0 until len) {
                val va = pa.getOrElse(i) { 0 }
                val vb = pb.getOrElse(i) { 0 }
                if (va != vb) return va.compareTo(vb)
            }
            return 0
        }
    }
}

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
    val doubleTapZoomEnabled: Boolean = false,
    val pinchZoomEnabled: Boolean = false,
    val splitRatio: Float = 0.5f,
    val onboardingCompleted: Boolean = false,
    val batteryReminderDismissed: Boolean = false,
    val autoIdleOnMinimize: Boolean = true,
    val autoIdleOnTouchLock: Boolean = true,
    val globalMuted: Boolean = false,
    val showFloatingTouchButton: Boolean = true,
    val extensions: List<ExtensionItem> = emptyList(),
    val extensionStatusMessage: String? = null,
    val extensionCatalog: ExtensionCatalogState = ExtensionCatalogState(),
    val batteryExemptionGranted: Boolean = false,
    val showBlockIdlePanel: Boolean = false
) {
    val activeAccountsCount: Int
        get() = accounts.count { it.started && it.url.isNotBlank() }
}
