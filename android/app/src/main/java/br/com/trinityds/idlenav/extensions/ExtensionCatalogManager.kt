package br.com.trinityds.idlenav.extensions

import android.content.Context
import br.com.trinityds.idlenav.model.CatalogExtension
import br.com.trinityds.idlenav.model.ExtensionCatalogState
import br.com.trinityds.idlenav.model.InstalledPlugin
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

data class ActivePluginPayload(
    val id: String,
    val matches: List<String>,
    val runAt: String,
    val world: String,
    val code: String
)

/**
 * Manages the remote GitHub extension catalog and locally downloaded JS plugins
 * independently from the APK/AAB release cycle.
 */
class ExtensionCatalogManager(private val appContext: Context) {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val pluginsRoot = File(appContext.filesDir, "idlenav_plugins").apply { mkdirs() }
    private val registryFile = File(pluginsRoot, "registry.json")
    private val catalogCacheFile = File(pluginsRoot, "catalog_cache.json")

    private val _state = MutableStateFlow(ExtensionCatalogState())
    val state: StateFlow<ExtensionCatalogState> = _state.asStateFlow()

    init {
        val initialInstalled = loadRegistry()
        val cachedCatalog = loadCatalogCache()
        _state.value = ExtensionCatalogState(
            catalog = cachedCatalog,
            installed = initialInstalled
        )
    }

    fun refreshCatalog(silent: Boolean = false) {
        scope.launch {
            _state.update { it.copy(loading = true, lastError = if (silent) it.lastError else null) }
            try {
                val url = "$CATALOG_URL?t=${System.currentTimeMillis()}"
                val response = httpGetText(url)
                when (response.code) {
                    200 -> {
                        val parsed = parseCatalogJson(response.body)
                        if (parsed.isNotEmpty()) {
                            catalogCacheFile.writeText(response.body, Charsets.UTF_8)
                        }
                        _state.update {
                            it.copy(
                                loading = false,
                                catalog = parsed,
                                lastError = null
                            )
                        }
                    }
                    404 -> {
                        // Before catalog.json is pushed to main during local testing,
                        // expose the BlockIdle v2 descriptor whose JS scripts already live on main.
                        val fallback = defaultFallbackCatalog()
                        _state.update {
                            it.copy(
                                loading = false,
                                catalog = if (it.catalog.isNotEmpty()) it.catalog else fallback,
                                lastError = null
                            )
                        }
                    }
                    else -> {
                        _state.update {
                            it.copy(
                                loading = false,
                                lastError = if (silent) null else "Não foi possível consultar catálogo (HTTP ${response.code})."
                            )
                        }
                    }
                }
            } catch (e: Exception) {
                val msg = e.message?.takeIf { it.isNotBlank() } ?: "sem conexão"
                _state.update {
                    it.copy(
                        loading = false,
                        lastError = if (silent) null else "Falha ao atualizar catálogo: $msg"
                    )
                }
            }
        }
    }

    fun installOrUpdate(entry: CatalogExtension, onApplied: () -> Unit) {
        if (!SAFE_ID_REGEX.matches(entry.id) || entry.scripts.isEmpty()) {
            _state.update { it.copy(lastError = "Extensão '${entry.name}' possui identificador ou scripts inválidos.") }
            return
        }

        scope.launch {
            val previousInstalled = _state.value.installed.firstOrNull { it.id == entry.id }
            val wasUpdate = previousInstalled != null
            val preserveEnabled = previousInstalled?.enabled ?: true

            _state.update {
                it.copy(
                    busyExtensionId = entry.id,
                    lastError = null,
                    statusMessage = "Baixando ${entry.name} v${entry.version}..."
                )
            }

            val tmpDir = File(pluginsRoot, "${entry.id}__tmp")
            val finalDir = File(pluginsRoot, entry.id)

            try {
                if (tmpDir.exists()) tmpDir.deleteRecursively()
                tmpDir.mkdirs()

                val downloadedFiles = mutableListOf<String>()
                entry.scripts.forEachIndexed { index, rawRef ->
                    val scriptUrl = resolveScriptUrl(rawRef)
                    val res = httpGetText("$scriptUrl?t=${System.currentTimeMillis()}")
                    if (res.code != 200 || res.body.isBlank()) {
                        throw IllegalStateException("Falha ao baixar script #${index + 1} (HTTP ${res.code}).")
                    }
                    val fileName = "script_$index.js"
                    File(tmpDir, fileName).writeText(res.body, Charsets.UTF_8)
                    downloadedFiles.add(fileName)
                }

                if (finalDir.exists()) finalDir.deleteRecursively()
                if (!tmpDir.renameTo(finalDir)) {
                    tmpDir.copyRecursively(finalDir, overwrite = true)
                    tmpDir.deleteRecursively()
                }

                val nextPlugin = InstalledPlugin(
                    id = entry.id,
                    name = entry.name,
                    version = entry.version,
                    game = entry.game,
                    author = entry.author,
                    description = entry.description,
                    matches = entry.matches,
                    runAt = entry.runAt.ifBlank { "document_start" },
                    world = entry.world.ifBlank { "MAIN" },
                    enabled = preserveEnabled,
                    scriptFiles = downloadedFiles,
                    installedAt = System.currentTimeMillis()
                )

                val nextList = (_state.value.installed.filterNot { it.id == entry.id } + nextPlugin)
                    .sortedBy { it.name.lowercase() }
                saveRegistry(nextList)

                _state.update {
                    it.copy(
                        busyExtensionId = null,
                        installed = nextList,
                        lastError = null,
                        statusMessage = if (wasUpdate) {
                            "${entry.name} atualizada para v${entry.version}!"
                        } else {
                            "${entry.name} v${entry.version} instalada!"
                        }
                    )
                }
                withContext(Dispatchers.Main) { onApplied() }
            } catch (e: Exception) {
                tmpDir.deleteRecursively()
                _state.update {
                    it.copy(
                        busyExtensionId = null,
                        statusMessage = null,
                        lastError = "Erro ao instalar ${entry.name}: ${e.message ?: "falha de rede"}"
                    )
                }
            }
        }
    }

    fun setPluginEnabled(pluginId: String, enabled: Boolean, onApplied: () -> Unit) {
        scope.launch {
            val current = _state.value.installed
            if (current.none { it.id == pluginId }) return@launch
            val updated = current.map { if (it.id == pluginId) it.copy(enabled = enabled) else it }
            saveRegistry(updated)
            val pluginName = updated.firstOrNull { it.id == pluginId }?.name ?: pluginId
            _state.update {
                it.copy(
                    installed = updated,
                    lastError = null,
                    statusMessage = if (enabled) "$pluginName ativada." else "$pluginName desativada."
                )
            }
            withContext(Dispatchers.Main) { onApplied() }
        }
    }

    fun uninstallPlugin(pluginId: String, onApplied: () -> Unit) {
        scope.launch {
            val current = _state.value.installed
            val removed = current.firstOrNull { it.id == pluginId } ?: return@launch
            if (SAFE_ID_REGEX.matches(pluginId)) {
                File(pluginsRoot, pluginId).deleteRecursively()
            }
            val updated = current.filterNot { it.id == pluginId }
            saveRegistry(updated)
            _state.update {
                it.copy(
                    installed = updated,
                    lastError = null,
                    statusMessage = "${removed.name} removida."
                )
            }
            withContext(Dispatchers.Main) { onApplied() }
        }
    }

    fun clearMessages() {
        _state.update { it.copy(lastError = null, statusMessage = null) }
    }

    fun loadActivePluginPayloads(): List<ActivePluginPayload> {
        val current = _state.value.installed.ifEmpty { loadRegistry() }
        return current
            .filter { it.enabled && SAFE_ID_REGEX.matches(it.id) }
            .mapNotNull { plugin ->
                val dir = File(pluginsRoot, plugin.id)
                if (!dir.exists()) return@mapNotNull null
                val combined = plugin.scriptFiles
                    .mapNotNull { fileName ->
                        val f = File(dir, fileName)
                        if (f.exists() && f.isFile) f.readText(Charsets.UTF_8) else null
                    }
                    .joinToString(separator = "\n;\n")
                if (combined.isBlank()) return@mapNotNull null
                ActivePluginPayload(
                    id = plugin.id,
                    matches = plugin.matches,
                    runAt = plugin.runAt,
                    world = plugin.world,
                    code = combined
                )
            }
    }

    private fun resolveScriptUrl(rawRef: String): String {
        val trimmed = rawRef.trim()
        require(!trimmed.contains("..")) { "Caminho de script inválido." }
        return if (trimmed.startsWith("https://")) {
            require(trimmed.startsWith("https://raw.githubusercontent.com/Trinity-MD/IdleNav/")) {
                "Origem de script não autorizada."
            }
            trimmed
        } else {
            require(!trimmed.startsWith("http://") && !trimmed.startsWith("/")) {
                "URL de script inválida."
            }
            "$EXTENSIONS_BASE_URL$trimmed"
        }
    }

    private data class HttpTextResponse(val code: Int, val body: String)

    private fun httpGetText(urlStr: String): HttpTextResponse {
        val conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
            requestMethod = "GET"
            connectTimeout = 10_000
            readTimeout = 15_000
            setRequestProperty("Cache-Control", "no-cache")
            setRequestProperty("User-Agent", "IdleNav-Android")
        }
        return try {
            val code = conn.responseCode
            val stream = if (code in 200..299) conn.inputStream else conn.errorStream
            val body = stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }.orEmpty()
            HttpTextResponse(code, body)
        } finally {
            conn.disconnect()
        }
    }

    private fun parseCatalogJson(raw: String): List<CatalogExtension> {
        if (raw.isBlank()) return emptyList()
        return try {
            val root = JSONObject(raw)
            val arr = root.optJSONArray("extensions") ?: return emptyList()
            buildList {
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val id = obj.optString("id").trim()
                    if (!SAFE_ID_REGEX.matches(id)) continue
                    val matches = jsonStringList(obj.optJSONArray("matches"))
                    val scripts = jsonStringList(obj.optJSONArray("scripts"))
                    if (matches.isEmpty() || scripts.isEmpty()) continue
                    add(
                        CatalogExtension(
                            id = id,
                            name = obj.optString("name", id).ifBlank { id },
                            version = obj.optString("version", "1.0.0").ifBlank { "1.0.0" },
                            game = obj.optString("game", "Geral").ifBlank { "Geral" },
                            author = obj.optString("author", ""),
                            description = obj.optString("description", ""),
                            matches = matches,
                            runAt = obj.optString("runAt", "document_start").ifBlank { "document_start" },
                            world = obj.optString("world", "MAIN").ifBlank { "MAIN" },
                            scripts = scripts
                        )
                    )
                }
            }
        } catch (_: Exception) {
            emptyList()
        }
    }

    private fun loadCatalogCache(): List<CatalogExtension> {
        if (!catalogCacheFile.exists()) return emptyList()
        return try {
            parseCatalogJson(catalogCacheFile.readText(Charsets.UTF_8))
        } catch (_: Exception) {
            emptyList()
        }
    }

    private fun loadRegistry(): List<InstalledPlugin> {
        if (!registryFile.exists()) return emptyList()
        return try {
            val arr = JSONArray(registryFile.readText(Charsets.UTF_8))
            buildList {
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val id = obj.optString("id").trim()
                    if (!SAFE_ID_REGEX.matches(id)) continue
                    add(
                        InstalledPlugin(
                            id = id,
                            name = obj.optString("name", id),
                            version = obj.optString("version", "1.0.0"),
                            game = obj.optString("game", "Geral"),
                            author = obj.optString("author", ""),
                            description = obj.optString("description", ""),
                            matches = jsonStringList(obj.optJSONArray("matches")),
                            runAt = obj.optString("runAt", "document_start"),
                            world = obj.optString("world", "MAIN"),
                            enabled = obj.optBoolean("enabled", true),
                            scriptFiles = jsonStringList(obj.optJSONArray("scriptFiles")),
                            installedAt = obj.optLong("installedAt", 0L)
                        )
                    )
                }
            }
        } catch (_: Exception) {
            emptyList()
        }
    }

    private fun saveRegistry(list: List<InstalledPlugin>) {
        val arr = JSONArray()
        for (p in list) {
            arr.put(
                JSONObject().apply {
                    put("id", p.id)
                    put("name", p.name)
                    put("version", p.version)
                    put("game", p.game)
                    put("author", p.author)
                    put("description", p.description)
                    put("matches", JSONArray(p.matches))
                    put("runAt", p.runAt)
                    put("world", p.world)
                    put("enabled", p.enabled)
                    put("scriptFiles", JSONArray(p.scriptFiles))
                    put("installedAt", p.installedAt)
                }
            )
        }
        registryFile.writeText(arr.toString(), Charsets.UTF_8)
    }

    private fun jsonStringList(arr: JSONArray?): List<String> {
        if (arr == null) return emptyList()
        return buildList {
            for (i in 0 until arr.length()) {
                val s = arr.optString(i).trim()
                if (s.isNotEmpty()) add(s)
            }
        }
    }

    private fun defaultFallbackCatalog(): List<CatalogExtension> = listOf(
        CatalogExtension(
            id = "blockidle-metrics-craft",
            name = "BlockIdle - Métricas & Craft",
            version = "2.1.3",
            game = "BlockIdle",
            author = "Trinity DS",
            description = "Ponte passiva (/api/estado) + painel lateral com métricas em tempo real e árvore recursiva de craft com 971 receitas.",
            matches = listOf("https://blockidle.io/*", "https://*.blockidle.io/*"),
            runAt = "document_start",
            world = "MAIN",
            scripts = listOf(
                "blockidle-estado-extensao/v2/catalog_fallback.js",
                "blockidle-estado-extensao/v2/content.js"
            )
        )
    )

    companion object {
        private const val EXTENSIONS_BASE_URL = "https://raw.githubusercontent.com/Trinity-MD/IdleNav/main/extensions/"
        private const val CATALOG_URL = "${EXTENSIONS_BASE_URL}catalog.json"
        private val SAFE_ID_REGEX = Regex("^[a-zA-Z0-9._-]+$")
    }
}
