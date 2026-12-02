package br.com.trinityds.idlenav.ui

import android.app.Application
import android.content.Context
import android.net.Uri
import android.os.PowerManager
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import br.com.trinityds.idlenav.IdleNavApplication
import br.com.trinityds.idlenav.data.ConfigRepository
import br.com.trinityds.idlenav.data.PersistedConfig
import br.com.trinityds.idlenav.engine.GeckoEngineManager
import br.com.trinityds.idlenav.model.AccountConfig
import br.com.trinityds.idlenav.model.AppUiState
import br.com.trinityds.idlenav.model.LayoutMode
import br.com.trinityds.idlenav.model.RenderQuality
import br.com.trinityds.idlenav.model.TouchProtectionState
import br.com.trinityds.idlenav.service.IdleForegroundService
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

class MainViewModel(application: Application) : AndroidViewModel(application) {
    private val app = application as IdleNavApplication
    private val repo = app.configRepository
    val geckoManager: GeckoEngineManager = app.geckoManager

    private val _uiState = MutableStateFlow(AppUiState())
    val uiState: StateFlow<AppUiState> = _uiState.asStateFlow()

    init {
        val loaded = repo.load()
        geckoManager.initialize(
            blockIdleEnabled = loaded.blockIdleExtEnabled,
            quality = loaded.renderQuality,
            zoomPct = loaded.pageZoomPct,
            desktopMode = loaded.desktopMode,
            muted = loaded.globalMuted
        )

        _uiState.value = AppUiState(
            accounts = loaded.accounts,
            layoutMode = loaded.layoutMode,
            slot1AccountId = loaded.slot1AccountId ?: loaded.accounts.firstOrNull()?.id,
            slot2AccountId = resolveSlot2(loaded.accounts, loaded.slot1AccountId, loaded.slot2AccountId),
            touchProtection = TouchProtectionState(active = false, dimPercent = loaded.touchDimPercent),
            renderQuality = loaded.renderQuality,
            pageZoomPct = loaded.pageZoomPct,
            desktopMode = loaded.desktopMode,
            autoIdleOnMinimize = loaded.autoIdleOnMinimize,
            autoIdleOnTouchLock = loaded.autoIdleOnTouchLock,
            globalMuted = loaded.globalMuted,
            showFloatingTouchButton = loaded.showFloatingTouchButton,
            batteryExemptionGranted = checkBatteryExemption()
        )

        viewModelScope.launch {
            geckoManager.runtimeStates.collectLatest { map ->
                _uiState.update { it.copy(runtimeStates = map) }
            }
        }
        viewModelScope.launch {
            geckoManager.extensions.collectLatest { list ->
                _uiState.update { it.copy(extensions = list) }
            }
        }
        viewModelScope.launch {
            geckoManager.extensionMessage.collectLatest { msg ->
                _uiState.update { it.copy(extensionStatusMessage = msg) }
            }
        }

        syncEngineAndService()
    }

    private fun resolveSlot2(
        accounts: List<AccountConfig>,
        slot1Id: String?,
        preferredSlot2Id: String?
    ): String? {
        if (preferredSlot2Id != null && preferredSlot2Id != slot1Id && accounts.any { it.id == preferredSlot2Id }) {
            return preferredSlot2Id
        }
        return accounts.firstOrNull { it.id != slot1Id }?.id
    }

    private fun persist() {
        val s = _uiState.value
        val blockIdleEnabled = s.extensions
            .firstOrNull { it.id == GeckoEngineManager.BLOCKIDLE_EXT_ID }
            ?.enabled
            ?: false

        repo.save(
            PersistedConfig(
                accounts = s.accounts,
                layoutMode = s.layoutMode,
                slot1AccountId = s.slot1AccountId,
                slot2AccountId = s.slot2AccountId,
                touchDimPercent = s.touchProtection.dimPercent,
                blockIdleExtEnabled = blockIdleEnabled,
                renderQuality = s.renderQuality,
                pageZoomPct = s.pageZoomPct,
                desktopMode = s.desktopMode,
                autoIdleOnMinimize = s.autoIdleOnMinimize,
                autoIdleOnTouchLock = s.autoIdleOnTouchLock,
                globalMuted = s.globalMuted,
                showFloatingTouchButton = s.showFloatingTouchButton
            )
        )
    }

    private fun syncEngineAndService() {
        val s = _uiState.value
        geckoManager.syncAccounts(
            accounts = s.accounts,
            layoutMode = s.layoutMode,
            slot1Id = s.slot1AccountId,
            slot2Id = s.slot2AccountId,
            globalIdleTotal = s.globalIdleTotal,
            appInBackground = s.appInBackground,
            touchProtectionActive = s.touchProtection.active,
            autoIdleOnMinimize = s.autoIdleOnMinimize,
            autoIdleOnTouchLock = s.autoIdleOnTouchLock,
            renderQuality = s.renderQuality,
            pageZoomPct = s.pageZoomPct,
            desktopMode = s.desktopMode,
            globalMuted = s.globalMuted
        )

        val anyActive = s.activeAccountsCount > 0
        if (anyActive) {
            val allVideoKilled = s.globalIdleTotal ||
                (s.appInBackground && s.autoIdleOnMinimize) ||
                (s.touchProtection.active && s.autoIdleOnTouchLock)
            IdleForegroundService.sync(app, s.activeAccountsCount, allVideoKilled)
        }
    }

    fun selectAccountForSlot1(accountId: String) {
        _uiState.update { s ->
            val nextSlot2 = if (s.slot2AccountId == accountId) s.slot1AccountId else s.slot2AccountId
            val updatedAccounts = s.accounts.map { acc ->
                if (acc.id == accountId && !acc.started) acc.copy(started = true) else acc
            }
            s.copy(
                accounts = updatedAccounts,
                slot1AccountId = accountId,
                slot2AccountId = nextSlot2
            )
        }
        persist()
        syncEngineAndService()
    }

    fun selectAccountForSlot2(accountId: String) {
        _uiState.update { s ->
            val nextSlot1 = if (s.slot1AccountId == accountId) s.slot2AccountId else s.slot1AccountId
            val updatedAccounts = s.accounts.map { acc ->
                if (acc.id == accountId && !acc.started) acc.copy(started = true) else acc
            }
            s.copy(
                accounts = updatedAccounts,
                slot1AccountId = nextSlot1,
                slot2AccountId = accountId,
                layoutMode = LayoutMode.SPLIT
            )
        }
        persist()
        syncEngineAndService()
    }

    fun toggleLayoutMode() {
        _uiState.update { s ->
            val nextMode = if (s.layoutMode == LayoutMode.SINGLE) LayoutMode.SPLIT else LayoutMode.SINGLE
            val nextSlot2 = s.slot2AccountId ?: resolveSlot2(s.accounts, s.slot1AccountId, null)
            s.copy(layoutMode = nextMode, slot2AccountId = nextSlot2)
        }
        persist()
        syncEngineAndService()
    }

    fun toggleGlobalIdleTotal() {
        _uiState.update { it.copy(globalIdleTotal = !it.globalIdleTotal) }
        syncEngineAndService()
    }

    fun onAppBackgroundStateChanged(inBackground: Boolean) {
        if (_uiState.value.appInBackground == inBackground) return
        _uiState.update {
            it.copy(
                appInBackground = inBackground,
                batteryExemptionGranted = if (!inBackground) checkBatteryExemption() else it.batteryExemptionGranted
            )
        }
        syncEngineAndService()
    }

    fun activateTouchProtection() {
        _uiState.update {
            it.copy(touchProtection = it.touchProtection.copy(active = true))
        }
        syncEngineAndService()
    }

    fun deactivateTouchProtection() {
        _uiState.update {
            it.copy(touchProtection = it.touchProtection.copy(active = false))
        }
        syncEngineAndService()
    }

    fun setTouchDimPercent(percent: Int) {
        _uiState.update {
            it.copy(touchProtection = it.touchProtection.copy(dimPercent = percent.coerceIn(1, 100)))
        }
        persist()
    }

    fun setRenderQuality(quality: RenderQuality) {
        _uiState.update { it.copy(renderQuality = quality) }
        persist()
        syncEngineAndService()
    }

    fun setPageZoomPct(pct: Int) {
        _uiState.update { it.copy(pageZoomPct = pct.coerceIn(50, 150)) }
        persist()
        syncEngineAndService()
    }

    fun setDesktopMode(enabled: Boolean) {
        _uiState.update { it.copy(desktopMode = enabled) }
        persist()
        syncEngineAndService()
    }

    fun setAutoIdleOnMinimize(enabled: Boolean) {
        _uiState.update { it.copy(autoIdleOnMinimize = enabled) }
        persist()
        syncEngineAndService()
    }

    fun setAutoIdleOnTouchLock(enabled: Boolean) {
        _uiState.update { it.copy(autoIdleOnTouchLock = enabled) }
        persist()
        syncEngineAndService()
    }

    fun setGlobalMuted(muted: Boolean) {
        _uiState.update { it.copy(globalMuted = muted) }
        persist()
        syncEngineAndService()
    }

    fun setShowFloatingTouchButton(show: Boolean) {
        _uiState.update { it.copy(showFloatingTouchButton = show) }
        persist()
    }

    fun addAccount(name: String, rawUrl: String) {
        val cleanName = name.trim().ifBlank { "Perfil ${_uiState.value.accounts.size + 1}" }
        val cleanUrl = ConfigRepository.normalizeOptionalUrl(rawUrl)
        val newAcc = AccountConfig(name = cleanName, url = cleanUrl, started = true)

        _uiState.update { s ->
            val nextSlot2 = s.slot2AccountId ?: newAcc.id
            s.copy(
                accounts = s.accounts + newAcc,
                slot1AccountId = s.slot1AccountId ?: newAcc.id,
                slot2AccountId = if (s.slot1AccountId == null) null else nextSlot2
            )
        }
        persist()
        syncEngineAndService()
    }

    fun editAccount(accountId: String, newName: String, rawUrl: String) {
        val cleanName = newName.trim()
        val cleanUrl = ConfigRepository.normalizeOptionalUrl(rawUrl)
        var targetAccount: AccountConfig? = null

        _uiState.update { s ->
            val updated = s.accounts.map { acc ->
                if (acc.id == accountId) {
                    val next = acc.copy(
                        name = cleanName.ifBlank { acc.name },
                        url = cleanUrl
                    )
                    targetAccount = next
                    next
                } else {
                    acc
                }
            }
            s.copy(accounts = updated)
        }
        persist()
        targetAccount?.let { geckoManager.navigateAccount(it, it.url) }
        syncEngineAndService()
    }

    fun navigateSlot(accountId: String, rawUrl: String) {
        val cleanUrl = ConfigRepository.normalizeOptionalUrl(rawUrl)
        var targetAccount: AccountConfig? = null
        _uiState.update { s ->
            val updated = s.accounts.map { acc ->
                if (acc.id == accountId) {
                    val next = acc.copy(url = cleanUrl, started = true)
                    targetAccount = next
                    next
                } else {
                    acc
                }
            }
            s.copy(accounts = updated)
        }
        persist()
        targetAccount?.let { geckoManager.navigateAccount(it, it.url) }
        syncEngineAndService()
    }

    fun goHome(accountId: String) {
        navigateSlot(accountId, "")
    }

    fun goBack(accountId: String) {
        geckoManager.goBack(accountId)
    }

    fun toggleAccountStarted(accountId: String) {
        _uiState.update { s ->
            val updated = s.accounts.map {
                if (it.id == accountId) it.copy(started = !it.started) else it
            }
            s.copy(accounts = updated)
        }
        persist()
        syncEngineAndService()
    }

    fun removeAccount(accountId: String) {
        _uiState.update { s ->
            if (s.accounts.size <= 1) return@update s
            val remaining = s.accounts.filterNot { it.id == accountId }
            val nextSlot1 = if (s.slot1AccountId == accountId) remaining.firstOrNull()?.id else s.slot1AccountId
            val nextSlot2 = resolveSlot2(remaining, nextSlot1, if (s.slot2AccountId == accountId) null else s.slot2AccountId)
            s.copy(
                accounts = remaining,
                slot1AccountId = nextSlot1,
                slot2AccountId = nextSlot2
            )
        }
        persist()
        syncEngineAndService()
    }

    fun reloadAccount(accountId: String) {
        geckoManager.reloadAccount(accountId)
    }

    fun toggleExtension(extId: String, enabled: Boolean) {
        geckoManager.setExtensionEnabled(extId, enabled) {
            persist()
        }
    }

    fun importExtension(uri: Uri) {
        geckoManager.importExtensionFromUri(uri)
    }

    fun uninstallExtension(extId: String) {
        geckoManager.uninstallExtension(extId)
    }

    fun clearExtensionMessage() {
        geckoManager.clearExtensionMessage()
    }

    fun setShowBlockIdlePanel(show: Boolean) {
        _uiState.update { it.copy(showBlockIdlePanel = show) }
    }

    fun checkBatteryExemption(): Boolean {
        val pm = app.getSystemService(Context.POWER_SERVICE) as? PowerManager ?: return false
        return pm.isIgnoringBatteryOptimizations(app.packageName)
    }
}
