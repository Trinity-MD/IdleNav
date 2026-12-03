package br.com.trinityds.idlenav.ui

import android.app.Activity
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
import br.com.trinityds.idlenav.extensions.ExtensionCatalogManager
import br.com.trinityds.idlenav.model.AccountConfig
import br.com.trinityds.idlenav.model.AppUiState
import br.com.trinityds.idlenav.model.CatalogExtension
import br.com.trinityds.idlenav.model.LayoutMode
import br.com.trinityds.idlenav.model.RenderQuality
import br.com.trinityds.idlenav.model.TouchProtectionState
import br.com.trinityds.idlenav.service.IdleForegroundService
import br.com.trinityds.idlenav.service.NotificationHelper
import br.com.trinityds.idlenav.update.PlatformAppUpdater
import br.com.trinityds.idlenav.update.UpdateUiState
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
    private val extensionCatalogManager: ExtensionCatalogManager = app.extensionCatalogManager
    val appUpdater = PlatformAppUpdater(app)

    private val _uiState = MutableStateFlow(AppUiState())
    val uiState: StateFlow<AppUiState> = _uiState.asStateFlow()
    val updateState: StateFlow<UpdateUiState> = appUpdater.state

    init {
        val loaded = repo.load()
        geckoManager.setPluginPayloadsProvider {
            extensionCatalogManager.loadActivePluginPayloads()
        }
        geckoManager.initialize(
            quality = loaded.renderQuality,
            zoomPct = loaded.pageZoomPct,
            desktopMode = loaded.desktopMode,
            doubleTapZoom = loaded.doubleTapZoomEnabled,
            pinchZoom = loaded.pinchZoomEnabled,
            muted = loaded.globalMuted
        )

        geckoManager.onProcessRecovered = { accId, accName ->
            NotificationHelper.notifyProcessRecovered(app, accId, accName)
        }

        _uiState.value = AppUiState(
            accounts = loaded.accounts,
            layoutMode = loaded.layoutMode,
            slot1AccountId = loaded.slot1AccountId ?: loaded.accounts.firstOrNull()?.id,
            slot2AccountId = resolveSlot2(loaded.accounts, loaded.slot1AccountId, loaded.slot2AccountId),
            touchProtection = TouchProtectionState(active = false, dimPercent = loaded.touchDimPercent),
            renderQuality = loaded.renderQuality,
            pageZoomPct = loaded.pageZoomPct,
            desktopMode = loaded.desktopMode,
            doubleTapZoomEnabled = loaded.doubleTapZoomEnabled,
            pinchZoomEnabled = loaded.pinchZoomEnabled,
            splitRatio = loaded.splitRatio,
            onboardingCompleted = loaded.onboardingCompleted,
            batteryReminderDismissed = loaded.batteryReminderDismissed,
            autoIdleOnMinimize = loaded.autoIdleOnMinimize,
            autoIdleOnTouchLock = loaded.autoIdleOnTouchLock,
            globalMuted = loaded.globalMuted,
            showFloatingTouchButton = loaded.showFloatingTouchButton,
            extensionCatalog = extensionCatalogManager.state.value,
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
        viewModelScope.launch {
            extensionCatalogManager.state.collectLatest { catalogState ->
                _uiState.update { it.copy(extensionCatalog = catalogState) }
            }
        }

        syncEngineAndService()
        appUpdater.checkForUpdates(manual = false)
        extensionCatalogManager.refreshCatalog(silent = true)
    }

    override fun onCleared() {
        appUpdater.release()
        super.onCleared()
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
        repo.save(
            PersistedConfig(
                accounts = s.accounts,
                layoutMode = s.layoutMode,
                slot1AccountId = s.slot1AccountId,
                slot2AccountId = s.slot2AccountId,
                touchDimPercent = s.touchProtection.dimPercent,
                renderQuality = s.renderQuality,
                pageZoomPct = s.pageZoomPct,
                desktopMode = s.desktopMode,
                doubleTapZoomEnabled = s.doubleTapZoomEnabled,
                pinchZoomEnabled = s.pinchZoomEnabled,
                splitRatio = s.splitRatio,
                onboardingCompleted = s.onboardingCompleted,
                batteryReminderDismissed = s.batteryReminderDismissed,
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
            doubleTapZoomEnabled = s.doubleTapZoomEnabled,
            pinchZoomEnabled = s.pinchZoomEnabled,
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

    fun applySplitSelection(slot1Id: String, slot2Id: String?) {
        _uiState.update { s ->
            val resolvedSlot2 = if (slot2Id != null && slot2Id != slot1Id) slot2Id else resolveSlot2(s.accounts, slot1Id, null)
            val updatedAccounts = s.accounts.map { acc ->
                if ((acc.id == slot1Id || acc.id == resolvedSlot2) && !acc.started) acc.copy(started = true) else acc
            }
            s.copy(
                accounts = updatedAccounts,
                slot1AccountId = slot1Id,
                slot2AccountId = resolvedSlot2,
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

    fun setSplitRatio(ratio: Float, commit: Boolean) {
        val clamped = ratio.coerceIn(0.15f, 0.85f)
        _uiState.update { it.copy(splitRatio = clamped) }
        if (commit) persist()
    }

    fun toggleGlobalIdleTotal() {
        _uiState.update { it.copy(globalIdleTotal = !it.globalIdleTotal) }
        syncEngineAndService()
    }

    fun onAppBackgroundStateChanged(inBackground: Boolean) {
        if (_uiState.value.appInBackground == inBackground) return
        val latestFromDisk = repo.load()
        val granted = checkBatteryExemption()
        _uiState.update {
            it.copy(
                appInBackground = inBackground,
                batteryExemptionGranted = granted,
                batteryReminderDismissed = latestFromDisk.batteryReminderDismissed
            )
        }
        if (!inBackground && granted) {
            NotificationHelper.cancelBatteryWarning(app)
        }
        syncEngineAndService()
    }

    fun maybeNotifyBatteryWhenBackgrounded() {
        val s = _uiState.value
        val latest = repo.load()
        val granted = checkBatteryExemption()
        if (s.activeAccountsCount > 0 && !granted && !latest.batteryReminderDismissed) {
            NotificationHelper.notifyBatteryOptimizationWarning(app)
        }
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

    fun setDoubleTapZoomEnabled(enabled: Boolean) {
        _uiState.update { it.copy(doubleTapZoomEnabled = enabled) }
        persist()
        syncEngineAndService()
    }

    fun setPinchZoomEnabled(enabled: Boolean) {
        _uiState.update { it.copy(pinchZoomEnabled = enabled) }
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

    fun completeOnboarding() {
        _uiState.update { it.copy(onboardingCompleted = true) }
        persist()
    }

    fun reopenOnboarding() {
        _uiState.update { it.copy(onboardingCompleted = false) }
        persist()
    }

    fun resetBatteryReminder() {
        _uiState.update { it.copy(batteryReminderDismissed = false) }
        persist()
    }

    fun checkForUpdates(manual: Boolean = true) {
        appUpdater.checkForUpdates(manual)
    }

    fun startUpdate(activity: Activity) {
        appUpdater.startUpdate(activity)
    }

    fun installDownloadedUpdate(activity: Activity) {
        appUpdater.installDownloadedUpdate(activity)
    }

    fun dismissUpdateBanner() {
        appUpdater.dismiss()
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

    fun refreshExtensionCatalog(silent: Boolean = false) {
        extensionCatalogManager.refreshCatalog(silent = silent)
    }

    fun installOrUpdatePlugin(entry: CatalogExtension) {
        extensionCatalogManager.installOrUpdate(entry) {
            geckoManager.pushPluginsToAllPorts(reloadTabs = true)
        }
    }

    fun togglePlugin(pluginId: String, enabled: Boolean) {
        extensionCatalogManager.setPluginEnabled(pluginId, enabled) {
            geckoManager.pushPluginsToAllPorts(reloadTabs = true)
        }
    }

    fun uninstallPlugin(pluginId: String) {
        extensionCatalogManager.uninstallPlugin(pluginId) {
            geckoManager.pushPluginsToAllPorts(reloadTabs = true)
        }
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
        extensionCatalogManager.clearMessages()
    }

    fun setShowBlockIdlePanel(show: Boolean) {
        _uiState.update { it.copy(showBlockIdlePanel = show) }
    }

    fun checkBatteryExemption(): Boolean {
        val pm = app.getSystemService(Context.POWER_SERVICE) as? PowerManager ?: return false
        return pm.isIgnoringBatteryOptimizations(app.packageName)
    }
}
