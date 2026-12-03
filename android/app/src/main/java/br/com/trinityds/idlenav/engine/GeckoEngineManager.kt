package br.com.trinityds.idlenav.engine

import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import br.com.trinityds.idlenav.data.ConfigRepository
import br.com.trinityds.idlenav.extensions.ActivePluginPayload
import br.com.trinityds.idlenav.model.AccountConfig
import br.com.trinityds.idlenav.model.AccountRuntimeState
import br.com.trinityds.idlenav.model.ExtensionItem
import br.com.trinityds.idlenav.model.LayoutMode
import br.com.trinityds.idlenav.model.RenderQuality
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import org.json.JSONArray
import org.json.JSONObject
import org.mozilla.geckoview.GeckoResult
import org.mozilla.geckoview.GeckoRuntime
import org.mozilla.geckoview.GeckoRuntimeSettings
import org.mozilla.geckoview.GeckoSession
import org.mozilla.geckoview.GeckoSessionSettings
import org.mozilla.geckoview.GeckoView
import org.mozilla.geckoview.WebExtension
import org.mozilla.geckoview.WebExtensionController
import java.io.File

class GeckoEngineManager(private val appContext: Context) {

    val runtime: GeckoRuntime by lazy {
        val settings = GeckoRuntimeSettings.Builder()
            .javaScriptEnabled(true)
            .consoleOutput(true)
            .doubleTapZoomingEnabled(false)
            .inputAutoZoomEnabled(false)
            .forceUserScalableEnabled(false)
            .build()
        GeckoRuntime.create(appContext, settings)
    }

    var onProcessRecovered: ((accountId: String, accountName: String) -> Unit)? = null

    private val sessions = mutableMapOf<String, GeckoSession>()
    private val accountNames = mutableMapOf<String, String>()
    private val lastRecoveryNotifyAt = mutableMapOf<String, Long>()
    private val attachedViews = mutableMapOf<GeckoSession, GeckoView>()
    private val lastIdleKilledByAccount = mutableMapOf<String, Boolean>()
    private val corePorts = mutableSetOf<WebExtension.Port>()

    private val installedExtensions = mutableMapOf<String, WebExtension>()
    private var pluginPayloadsProvider: (() -> List<ActivePluginPayload>)? = null
    private var pluginRevision = 0L
    private val mainHandler = Handler(Looper.getMainLooper())

    private val _runtimeStates = MutableStateFlow<Map<String, AccountRuntimeState>>(emptyMap())
    val runtimeStates: StateFlow<Map<String, AccountRuntimeState>> = _runtimeStates.asStateFlow()

    private val _extensions = MutableStateFlow<List<ExtensionItem>>(emptyList())
    val extensions: StateFlow<List<ExtensionItem>> = _extensions.asStateFlow()

    private val _extensionMessage = MutableStateFlow<String?>(null)
    val extensionMessage: StateFlow<String?> = _extensionMessage.asStateFlow()

    private var currentRenderQuality: RenderQuality = RenderQuality.NATIVE
    private var currentZoomPct: Int = 100
    private var currentDesktopMode: Boolean = false
    private var currentDoubleTapZoom: Boolean = false
    private var currentPinchZoom: Boolean = false
    private var currentMuted: Boolean = false
    private var initialized = false

    fun setPluginPayloadsProvider(provider: () -> List<ActivePluginPayload>) {
        pluginPayloadsProvider = provider
    }

    fun initialize(
        quality: RenderQuality,
        zoomPct: Int,
        desktopMode: Boolean,
        doubleTapZoom: Boolean,
        pinchZoom: Boolean,
        muted: Boolean
    ) {
        if (initialized) return
        initialized = true
        currentRenderQuality = quality
        currentZoomPct = zoomPct.coerceIn(50, 150)
        currentDesktopMode = desktopMode
        currentDoubleTapZoom = doubleTapZoom
        currentPinchZoom = pinchZoom
        currentMuted = muted
        runtime.settings.doubleTapZoomingEnabled = doubleTapZoom
        runtime.settings.forceUserScalableEnabled = pinchZoom || (zoomPct != 100)
        runtime.settings.inputAutoZoomEnabled = false
        installBuiltInCoreExtension()
        cleanupLegacyBuiltInBlockIdle()
        refreshExtensionsList()
    }

    private fun installBuiltInCoreExtension() {
        runtime.webExtensionController
            .installBuiltIn("resource://android/assets/extensions/idlenav-core/")
            .accept(
                { ext ->
                    if (ext != null) {
                        installedExtensions[ext.id] = ext
                        ext.setMessageDelegate(
                            object : WebExtension.MessageDelegate {
                                override fun onConnect(port: WebExtension.Port) {
                                    corePorts.add(port)
                                    port.setDelegate(object : WebExtension.PortDelegate {
                                        override fun onDisconnect(disconnectedPort: WebExtension.Port) {
                                            corePorts.remove(disconnectedPort)
                                        }
                                    })
                                    pushSettingsToPorts()
                                    pushPluginsToPort(port)
                                }
                            },
                            "idlenav_core"
                        )
                        refreshExtensionsList()
                    }
                },
                { err ->
                    _extensionMessage.value = "Erro no núcleo KeepAlive: ${err?.message ?: "desconhecido"}"
                }
            )
    }

    private fun cleanupLegacyBuiltInBlockIdle() {
        runtime.webExtensionController.list().accept(
            { list ->
                val legacy = (list ?: emptyList()).firstOrNull { it.id == LEGACY_BLOCKIDLE_EXT_ID }
                if (legacy != null) {
                    runtime.webExtensionController.uninstall(legacy).accept(
                        { refreshExtensionsList() },
                        {
                            runtime.webExtensionController.disable(legacy, WebExtensionController.EnableSource.USER)
                                .accept({ refreshExtensionsList() }, { refreshExtensionsList() })
                        }
                    )
                }
            },
            { _ -> }
        )
    }

    /**
     * Safely attaches [session] to [view], releasing any previous host view first so switching
     * tabs/slots never conflicts on the Gecko compositor surface.
     */
    fun attachSessionToView(accountId: String, view: GeckoView) {
        val session = sessions[accountId] ?: return
        val prevOwner = attachedViews[session]
        if (prevOwner != null && prevOwner !== view) {
            if (prevOwner.session === session) {
                prevOwner.releaseSession()
            }
            attachedViews.remove(session)
        }
        if (view.session !== session) {
            if (view.session != null) {
                view.releaseSession()
            }
            view.setSession(session)
        }
        attachedViews[session] = view
    }

    fun detachView(view: GeckoView) {
        val s = view.session
        if (s != null) {
            if (attachedViews[s] === view) {
                attachedViews.remove(s)
            }
            view.releaseSession()
        }
    }

    fun syncAccounts(
        accounts: List<AccountConfig>,
        layoutMode: LayoutMode,
        slot1Id: String?,
        slot2Id: String?,
        globalIdleTotal: Boolean,
        appInBackground: Boolean,
        touchProtectionActive: Boolean,
        autoIdleOnMinimize: Boolean,
        autoIdleOnTouchLock: Boolean,
        renderQuality: RenderQuality,
        pageZoomPct: Int,
        desktopMode: Boolean,
        doubleTapZoomEnabled: Boolean,
        pinchZoomEnabled: Boolean,
        globalMuted: Boolean
    ) {
        val desktopModeChanged = currentDesktopMode != desktopMode
        currentRenderQuality = renderQuality
        currentZoomPct = pageZoomPct.coerceIn(50, 150)
        currentDesktopMode = desktopMode
        currentDoubleTapZoom = doubleTapZoomEnabled
        currentPinchZoom = pinchZoomEnabled
        currentMuted = globalMuted

        if (initialized) {
            runtime.settings.doubleTapZoomingEnabled = doubleTapZoomEnabled
            runtime.settings.forceUserScalableEnabled = pinchZoomEnabled || (currentZoomPct != 100)
            runtime.settings.inputAutoZoomEnabled = false
        }

        for (acc in accounts) {
            accountNames[acc.id] = acc.name
        }

        if (desktopModeChanged) {
            val targetUa = if (desktopMode) {
                GeckoSessionSettings.USER_AGENT_MODE_DESKTOP
            } else {
                GeckoSessionSettings.USER_AGENT_MODE_MOBILE
            }
            val targetVp = if (desktopMode) {
                GeckoSessionSettings.VIEWPORT_MODE_DESKTOP
            } else {
                GeckoSessionSettings.VIEWPORT_MODE_MOBILE
            }
            for (s in sessions.values) {
                s.settings.userAgentMode = targetUa
                s.settings.viewportMode = targetVp
                s.reload()
            }
        }

        val validIds = accounts.map { it.id }.toSet()
        val staleIds = sessions.keys.filter { it !in validIds }
        for (stale in staleIds) {
            closeSession(stale)
        }

        val effectiveIdle = globalIdleTotal ||
            (appInBackground && autoIdleOnMinimize) ||
            (touchProtectionActive && autoIdleOnTouchLock)

        val visibleSlots = buildSet {
            if (!appInBackground && !effectiveIdle) {
                slot1Id?.let { add(it) }
                if (layoutMode == LayoutMode.SPLIT) {
                    slot2Id?.let { add(it) }
                }
            }
        }

        for (acc in accounts) {
            if (acc.started && acc.url.isNotBlank()) {
                val session = getOrCreateSession(acc)
                val shouldKillVideo = effectiveIdle || (acc.id !in visibleSlots)
                lastIdleKilledByAccount[acc.id] = shouldKillVideo

                _runtimeStates.update { map ->
                    val prev = map[acc.id] ?: AccountRuntimeState(acc.id, currentUrl = acc.url)
                    map + (acc.id to prev.copy(
                        isRenderingSlot = acc.id in visibleSlots,
                        isVideoKilled = shouldKillVideo
                    ))
                }
                session.setActive(true)
            } else {
                closeSession(acc.id)
                _runtimeStates.update { map ->
                    map + (acc.id to AccountRuntimeState(
                        accountId = acc.id,
                        currentUrl = acc.url,
                        isRenderingSlot = false,
                        isVideoKilled = true
                    ))
                }
            }
        }

        pushSettingsToPorts()
    }

    private fun closeSession(accountId: String) {
        val removed = sessions.remove(accountId)
        if (removed != null) {
            val view = attachedViews.remove(removed)
            if (view != null && view.session === removed) {
                view.releaseSession()
            }
            removed.close()
        }
        lastIdleKilledByAccount.remove(accountId)
    }

    private fun pushSettingsToPorts() {
        val allKilled = lastIdleKilledByAccount.values.isNotEmpty() && lastIdleKilledByAccount.values.all { it }
        for (port in corePorts.toList()) {
            try {
                port.postMessage(JSONObject().put("cmd", "set_idle_total").put("enabled", allKilled))
                port.postMessage(JSONObject().put("cmd", "set_render_quality").put("quality", currentRenderQuality.key))
                port.postMessage(JSONObject().put("cmd", "set_zoom").put("zoomPct", currentZoomPct))
                port.postMessage(JSONObject().put("cmd", "set_double_tap_zoom").put("enabled", currentDoubleTapZoom))
                port.postMessage(JSONObject().put("cmd", "set_muted").put("muted", currentMuted))
            } catch (_: Exception) {
            }
        }
    }

    fun pushPluginsToAllPorts(reloadTabs: Boolean) {
        val payloads = pluginPayloadsProvider?.invoke().orEmpty()
        val revision = ++pluginRevision
        for (port in corePorts.toList()) {
            pushPluginsToPort(port, payloads, revision)
        }
        if (reloadTabs && sessions.isNotEmpty()) {
            mainHandler.postDelayed({
                sessions.values.forEach { it.reload() }
            }, 180L)
        }
    }

    private fun pushPluginsToPort(
        port: WebExtension.Port,
        payloads: List<ActivePluginPayload> = pluginPayloadsProvider?.invoke().orEmpty(),
        revision: Long = pluginRevision
    ) {
        try {
            port.postMessage(
                JSONObject()
                    .put("cmd", "plugins_begin")
                    .put("revision", revision)
            )
            for (pl in payloads) {
                val chunks = pl.code.chunked(PLUGIN_CHUNK_CHARS)
                val matchesArr = JSONArray(pl.matches)
                chunks.forEachIndexed { idx, chunk ->
                    port.postMessage(
                        JSONObject()
                            .put("cmd", "plugin_chunk")
                            .put("id", pl.id)
                            .put("matches", matchesArr)
                            .put("runAt", pl.runAt)
                            .put("world", pl.world)
                            .put("chunkIndex", idx)
                            .put("data", chunk)
                    )
                }
            }
            port.postMessage(
                JSONObject()
                    .put("cmd", "plugins_commit")
                    .put("revision", revision)
            )
        } catch (_: Exception) {
        }
    }

    fun getSession(accountId: String): GeckoSession? = sessions[accountId]

    fun reloadAccount(accountId: String) {
        sessions[accountId]?.reload()
    }

    fun goBack(accountId: String) {
        sessions[accountId]?.goBack()
    }

    fun navigateAccount(account: AccountConfig, rawUrl: String) {
        val normalized = ConfigRepository.normalizeOptionalUrl(rawUrl)
        if (normalized.isBlank()) {
            closeSession(account.id)
            return
        }
        val updatedAcc = account.copy(url = normalized, started = true)
        val existing = sessions[account.id]
        if (existing != null) {
            existing.loadUri(normalized)
        } else {
            getOrCreateSession(updatedAcc)
        }
    }

    private fun getOrCreateSession(account: AccountConfig): GeckoSession {
        sessions[account.id]?.let { return it }

        val sessionSettings = GeckoSessionSettings.Builder()
            .usePrivateMode(false)
            .contextId(account.profileContextId)
            .userAgentMode(
                if (currentDesktopMode) {
                    GeckoSessionSettings.USER_AGENT_MODE_DESKTOP
                } else {
                    GeckoSessionSettings.USER_AGENT_MODE_MOBILE
                }
            )
            .viewportMode(
                if (currentDesktopMode) {
                    GeckoSessionSettings.VIEWPORT_MODE_DESKTOP
                } else {
                    GeckoSessionSettings.VIEWPORT_MODE_MOBILE
                }
            )
            .build()

        val session = GeckoSession(sessionSettings)
        session.navigationDelegate = object : GeckoSession.NavigationDelegate {
            override fun onLocationChange(
                session: GeckoSession,
                url: String?,
                perms: MutableList<GeckoSession.PermissionDelegate.ContentPermission>,
                hasUserGesture: Boolean
            ) {
                val safeUrl = url.orEmpty()
                _runtimeStates.update { map ->
                    val prev = map[account.id] ?: AccountRuntimeState(account.id)
                    map + (account.id to prev.copy(currentUrl = safeUrl))
                }
                pushSettingsToPorts()
            }
        }

        session.progressDelegate = object : GeckoSession.ProgressDelegate {
            override fun onPageStart(session: GeckoSession, url: String) {
                _runtimeStates.update { map ->
                    val prev = map[account.id] ?: AccountRuntimeState(account.id)
                    map + (account.id to prev.copy(loading = true, currentUrl = url))
                }
            }

            override fun onPageStop(session: GeckoSession, success: Boolean) {
                _runtimeStates.update { map ->
                    val prev = map[account.id] ?: AccountRuntimeState(account.id)
                    map + (account.id to prev.copy(loading = false))
                }
                pushSettingsToPorts()
            }
        }

        session.contentDelegate = object : GeckoSession.ContentDelegate {
            override fun onTitleChange(session: GeckoSession, title: String?) {
                _runtimeStates.update { map ->
                    val prev = map[account.id] ?: AccountRuntimeState(account.id)
                    map + (account.id to prev.copy(title = title.orEmpty()))
                }
            }

            override fun onCrash(session: GeckoSession) {
                handleProcessLost(account, session)
            }

            override fun onKill(session: GeckoSession) {
                handleProcessLost(account, session)
            }
        }

        session.permissionDelegate = object : GeckoSession.PermissionDelegate {
            override fun onContentPermissionRequest(
                session: GeckoSession,
                perm: GeckoSession.PermissionDelegate.ContentPermission
            ): GeckoResult<Int> {
                return GeckoResult.fromValue(GeckoSession.PermissionDelegate.ContentPermission.VALUE_ALLOW)
            }

            override fun onAndroidPermissionsRequest(
                session: GeckoSession,
                permissions: Array<out String>?,
                callback: GeckoSession.PermissionDelegate.Callback
            ) {
                callback.grant()
            }
        }

        session.open(runtime)
        session.loadUri(account.url)
        sessions[account.id] = session
        return session
    }

    private fun handleProcessLost(account: AccountConfig, session: GeckoSession) {
        val targetUrl = _runtimeStates.value[account.id]?.currentUrl?.takeIf { it.isNotBlank() } ?: account.url
        if (targetUrl.isNotBlank()) {
            session.loadUri(targetUrl)
        }
        val now = System.currentTimeMillis()
        val last = lastRecoveryNotifyAt[account.id] ?: 0L
        if (now - last > 5_000L) {
            lastRecoveryNotifyAt[account.id] = now
            onProcessRecovered?.invoke(account.id, accountNames[account.id] ?: account.name)
        }
    }

    fun setExtensionEnabled(extId: String, enabled: Boolean, onUpdated: ((Boolean) -> Unit)? = null) {
        val ext = installedExtensions[extId] ?: return
        val result = if (enabled) {
            runtime.webExtensionController.enable(ext, WebExtensionController.EnableSource.USER)
        } else {
            runtime.webExtensionController.disable(ext, WebExtensionController.EnableSource.USER)
        }
        result.accept(
            { updated ->
                if (updated != null) installedExtensions[updated.id] = updated
                refreshExtensionsList()
                // Reload open tabs so disabling/enabling takes immediate effect on injected page DOM
                sessions.values.forEach { it.reload() }
                onUpdated?.invoke(enabled)
            },
            { err ->
                _extensionMessage.value = "Falha ao alterar extensão: ${err?.message ?: "erro"}"
                refreshExtensionsList()
            }
        )
    }

    fun importExtensionFromUri(uri: Uri) {
        val fileName = resolveDisplayName(uri) ?: "ext_${System.currentTimeMillis()}.xpi"
        val destDir = File(appContext.filesDir, "user_extensions").apply { mkdirs() }
        val destFile = File(destDir, fileName)

        try {
            appContext.contentResolver.openInputStream(uri)?.use { input ->
                destFile.outputStream().use { output ->
                    input.copyTo(output)
                }
            } ?: throw IllegalStateException("Não foi possível ler o arquivo selecionado.")
        } catch (e: Exception) {
            _extensionMessage.value = "Erro ao copiar extensão: ${e.message}"
            return
        }

        runtime.webExtensionController.install(Uri.fromFile(destFile).toString()).accept(
            { ext ->
                if (ext != null) {
                    installedExtensions[ext.id] = ext
                    _extensionMessage.value = "Extensão '${ext.metaData.name ?: fileName}' carregada!"
                }
                refreshExtensionsList()
            },
            { err ->
                destFile.delete()
                _extensionMessage.value = "Extensão inválida (.xpi/.zip necessário): ${err?.message ?: "falha"}"
            }
        )
    }

    fun uninstallExtension(extId: String) {
        if (extId == CORE_EXT_ID) return
        val ext = installedExtensions[extId] ?: return
        runtime.webExtensionController.uninstall(ext).accept(
            {
                installedExtensions.remove(extId)
                _extensionMessage.value = "Extensão removida."
                refreshExtensionsList()
            },
            { err ->
                _extensionMessage.value = "Erro ao remover extensão: ${err?.message ?: "falha"}"
            }
        )
    }

    fun clearExtensionMessage() {
        _extensionMessage.value = null
    }

    fun refreshExtensionsList() {
        runtime.webExtensionController.list().accept(
            { list ->
                val items = (list ?: emptyList())
                    .filter { it.id != CORE_EXT_ID && it.id != LEGACY_BLOCKIDLE_EXT_ID }
                    .map { ext ->
                        installedExtensions[ext.id] = ext
                        ExtensionItem(
                            id = ext.id,
                            name = ext.metaData.name ?: ext.id,
                            version = ext.metaData.version ?: "1.0",
                            enabled = ext.metaData.enabled,
                            builtIn = ext.isBuiltIn,
                            sourceUri = ext.location,
                            description = ext.metaData.description
                                ?: "Extensão importada pelo usuário"
                        )
                    }
                _extensions.value = items
            },
            { _ -> }
        )
    }

    private fun resolveDisplayName(uri: Uri): String? {
        appContext.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
            val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            if (idx >= 0 && cursor.moveToFirst()) {
                return cursor.getString(idx)
            }
        }
        return uri.lastPathSegment
    }

    companion object {
        const val CORE_EXT_ID = "idlenav-core@trinityds.com.br"
        const val LEGACY_BLOCKIDLE_EXT_ID = "blockidle@trinityds.com.br"
        private const val PLUGIN_CHUNK_CHARS = 150_000
    }
}
