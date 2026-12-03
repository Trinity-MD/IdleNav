package br.com.trinityds.idlenav.data

import android.content.Context
import br.com.trinityds.idlenav.model.AccountConfig
import br.com.trinityds.idlenav.model.LayoutMode
import br.com.trinityds.idlenav.model.RenderQuality
import org.json.JSONArray
import org.json.JSONObject

data class PersistedConfig(
    val accounts: List<AccountConfig> = listOf(
        AccountConfig(
            id = "acc_1",
            name = "Perfil 1",
            url = "",
            profileContextId = "idlenav_acc_1",
            started = true
        )
    ),
    val layoutMode: LayoutMode = LayoutMode.SINGLE,
    val slot1AccountId: String? = "acc_1",
    val slot2AccountId: String? = null,
    val touchDimPercent: Int = 92,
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
    val showFloatingTouchButton: Boolean = true
)

class ConfigRepository(context: Context) {
    private val prefs = context.getSharedPreferences("idlenav_config_v2", Context.MODE_PRIVATE)

    fun load(): PersistedConfig {
        val raw = prefs.getString("config_json", null) ?: return PersistedConfig()
        return try {
            val root = JSONObject(raw)
            val arr = root.optJSONArray("accounts") ?: JSONArray()
            val accounts = buildList {
                for (i in 0 until arr.length()) {
                    val obj = arr.getJSONObject(i)
                    val id = obj.optString("id").ifBlank { "acc_${i + 1}" }
                    add(
                        AccountConfig(
                            id = id,
                            name = obj.optString("name").ifBlank { "Perfil ${i + 1}" },
                            url = normalizeOptionalUrl(obj.optString("url")),
                            profileContextId = obj.optString("profileContextId").ifBlank { "idlenav_$id" },
                            started = obj.optBoolean("started", true)
                        )
                    )
                }
            }.ifEmpty { PersistedConfig().accounts }

            val modeStr = root.optString("layoutMode", LayoutMode.SINGLE.name)
            val mode = LayoutMode.entries.firstOrNull { it.name == modeStr } ?: LayoutMode.SINGLE
            val slot1 = root.optString("slot1AccountId").takeIf { it.isNotBlank() } ?: accounts.firstOrNull()?.id
            val slot2 = root.optString("slot2AccountId").takeIf { it.isNotBlank() }
            val qualStr = root.optString("renderQuality", RenderQuality.NATIVE.key)
            val qual = RenderQuality.entries.firstOrNull { it.key == qualStr } ?: RenderQuality.NATIVE

            PersistedConfig(
                accounts = accounts,
                layoutMode = mode,
                slot1AccountId = slot1,
                slot2AccountId = slot2,
                touchDimPercent = root.optInt("touchDimPercent", 92).coerceIn(1, 100),
                renderQuality = qual,
                pageZoomPct = root.optInt("pageZoomPct", 100).coerceIn(50, 150),
                desktopMode = root.optBoolean("desktopMode", false),
                doubleTapZoomEnabled = root.optBoolean("doubleTapZoomEnabled", false),
                pinchZoomEnabled = root.optBoolean("pinchZoomEnabled", false),
                splitRatio = root.optDouble("splitRatio", 0.5).toFloat().coerceIn(0.15f, 0.85f),
                onboardingCompleted = root.optBoolean("onboardingCompleted", false),
                batteryReminderDismissed = root.optBoolean("batteryReminderDismissed", false),
                autoIdleOnMinimize = root.optBoolean("autoIdleOnMinimize", true),
                autoIdleOnTouchLock = root.optBoolean("autoIdleOnTouchLock", true),
                globalMuted = root.optBoolean("globalMuted", false),
                showFloatingTouchButton = root.optBoolean("showFloatingTouchButton", true)
            )
        } catch (_: Exception) {
            PersistedConfig()
        }
    }

    fun save(config: PersistedConfig) {
        val root = JSONObject()
        val arr = JSONArray()
        for (acc in config.accounts) {
            arr.put(
                JSONObject().apply {
                    put("id", acc.id)
                    put("name", acc.name)
                    put("url", acc.url)
                    put("profileContextId", acc.profileContextId)
                    put("started", acc.started)
                }
            )
        }
        root.put("accounts", arr)
        root.put("layoutMode", config.layoutMode.name)
        root.put("slot1AccountId", config.slot1AccountId ?: "")
        root.put("slot2AccountId", config.slot2AccountId ?: "")
        root.put("touchDimPercent", config.touchDimPercent.coerceIn(1, 100))
        root.put("renderQuality", config.renderQuality.key)
        root.put("pageZoomPct", config.pageZoomPct.coerceIn(50, 150))
        root.put("desktopMode", config.desktopMode)
        root.put("doubleTapZoomEnabled", config.doubleTapZoomEnabled)
        root.put("pinchZoomEnabled", config.pinchZoomEnabled)
        root.put("splitRatio", config.splitRatio.coerceIn(0.15f, 0.85f).toDouble())
        root.put("onboardingCompleted", config.onboardingCompleted)
        root.put("batteryReminderDismissed", config.batteryReminderDismissed)
        root.put("autoIdleOnMinimize", config.autoIdleOnMinimize)
        root.put("autoIdleOnTouchLock", config.autoIdleOnTouchLock)
        root.put("globalMuted", config.globalMuted)
        root.put("showFloatingTouchButton", config.showFloatingTouchButton)

        prefs.edit().putString("config_json", root.toString()).apply()
    }

    companion object {
        fun normalizeOptionalUrl(raw: String?): String {
            val trimmed = raw?.trim().orEmpty()
            if (trimmed.isEmpty()) return ""
            if (trimmed.startsWith("http://") || trimmed.startsWith("https://")) {
                return trimmed
            }
            return if (trimmed.contains(" ") || !trimmed.contains(".")) {
                "https://www.google.com/search?q=${android.net.Uri.encode(trimmed)}"
            } else {
                "https://$trimmed"
            }
        }
    }
}
