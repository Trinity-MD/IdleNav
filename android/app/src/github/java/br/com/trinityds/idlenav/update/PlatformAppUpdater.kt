package br.com.trinityds.idlenav.update

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import br.com.trinityds.idlenav.BuildConfig
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/**
 * GitHub flavor updater: checks Trinity-MD/IdleNav releases, downloads the signed arm64 APK,
 * and launches Android's package installer directly inside the app.
 */
class PlatformAppUpdater(private val appContext: Context) : AppUpdater {
    override val channelName: String = "GitHub Releases"

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val _state = MutableStateFlow<UpdateUiState>(UpdateUiState.Idle)
    override val state: StateFlow<UpdateUiState> = _state.asStateFlow()

    private var downloadUrl: String? = null
    private var latestTag: String = ""
    private var downloadedApk: File? = null

    private fun isInstalledFromPlayStore(): Boolean {
        return try {
            val installer = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                appContext.packageManager.getInstallSourceInfo(appContext.packageName).installingPackageName
            } else {
                @Suppress("DEPRECATION")
                appContext.packageManager.getInstallerPackageName(appContext.packageName)
            }
            installer == "com.android.vending"
        } catch (_: Exception) {
            false
        }
    }

    override fun checkForUpdates(manual: Boolean) {
        if (isInstalledFromPlayStore()) {
            if (manual) {
                _state.value = UpdateUiState.Error("Instalação vinda da Play Store — atualize pela loja oficial.")
            }
            return
        }
        if (manual) {
            _state.value = UpdateUiState.Checking
        }
        scope.launch {
            try {
                val conn = (URL(LATEST_RELEASE_API).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 8000
                    readTimeout = 8000
                    setRequestProperty("Accept", "application/vnd.github+json")
                    setRequestProperty("User-Agent", "IdleNav-Android/${BuildConfig.VERSION_NAME}")
                }
                if (conn.responseCode != 200) {
                    if (manual) {
                        _state.value = UpdateUiState.Error("GitHub retornou HTTP ${conn.responseCode}")
                    }
                    conn.disconnect()
                    return@launch
                }

                val body = conn.inputStream.bufferedReader().use { it.readText() }
                conn.disconnect()
                val json = JSONObject(body)
                val tag = json.optString("tag_name").trim()
                val bodyNotes = json.optString("body").trim()
                    .lineSequence()
                    .filter { it.isNotBlank() && !it.startsWith("**Desenvolvido") }
                    .take(5)
                    .joinToString("\n")
                val assets = json.optJSONArray("assets")

                var apkAssetUrl: String? = null
                var apkSize = 0L
                if (assets != null) {
                    for (i in 0 until assets.length()) {
                        val a = assets.getJSONObject(i)
                        val name = a.optString("name")
                        if (name.endsWith(".apk", ignoreCase = true)) {
                            apkAssetUrl = a.optString("browser_download_url")
                            apkSize = a.optLong("size", 0L)
                            if (name.contains("arm64", ignoreCase = true)) break
                        }
                    }
                }

                if (tag.isNotBlank() && apkAssetUrl != null && isNewerVersion(tag, BuildConfig.VERSION_NAME)) {
                    latestTag = tag
                    downloadUrl = apkAssetUrl
                    val mb = if (apkSize > 0) "${(apkSize / (1024 * 1024))} MB" else ""
                    _state.value = UpdateUiState.Available(
                        latestVersion = tag,
                        notes = bodyNotes.ifBlank { "Nova versão $tag disponível no GitHub Releases." },
                        sizeLabel = mb
                    )
                } else if (manual) {
                    _state.value = UpdateUiState.UpToDate(BuildConfig.VERSION_NAME)
                }
            } catch (e: Exception) {
                if (manual) {
                    _state.value = UpdateUiState.Error("Falha ao buscar atualizações: ${e.message ?: "sem conexão"}")
                }
            }
        }
    }

    override fun startUpdate(activity: Activity) {
        val url = downloadUrl ?: return
        val ver = latestTag.ifBlank { "nova" }
        _state.value = UpdateUiState.Downloading(0, ver)

        scope.launch {
            try {
                val updatesDir = File(appContext.cacheDir, "updates").apply { mkdirs() }
                updatesDir.listFiles()?.forEach { it.delete() }
                val outFile = File(updatesDir, "IdleNav-update.apk")

                val conn = (URL(url).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 15000
                    readTimeout = 30000
                    instanceFollowRedirects = true
                    setRequestProperty("User-Agent", "IdleNav-Android/${BuildConfig.VERSION_NAME}")
                }
                val total = conn.contentLengthLong.coerceAtLeast(1L)
                var downloaded = 0L
                var lastPct = -1

                conn.inputStream.use { input ->
                    outFile.outputStream().use { output ->
                        val buf = ByteArray(16 * 1024)
                        while (true) {
                            val read = input.read(buf)
                            if (read <= 0) break
                            output.write(buf, 0, read)
                            downloaded += read
                            val pct = ((downloaded * 100L) / total).toInt().coerceIn(0, 100)
                            if (pct != lastPct) {
                                lastPct = pct
                                _state.value = UpdateUiState.Downloading(pct, ver)
                            }
                        }
                    }
                }
                conn.disconnect()
                downloadedApk = outFile
                _state.value = UpdateUiState.ReadyToInstall(ver)
            } catch (e: Exception) {
                _state.value = UpdateUiState.Error("Erro no download: ${e.message ?: "tente novamente"}")
            }
        }
    }

    override fun installDownloadedUpdate(activity: Activity) {
        val file = downloadedApk ?: return
        if (!file.isFile) return

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !activity.packageManager.canRequestPackageInstalls()) {
            val permIntent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${activity.packageName}")
            )
            activity.startActivity(permIntent)
            _state.value = UpdateUiState.Error(
                "Autorize 'Instalar apps desconhecidos' para o IdleNav e toque em Instalar novamente."
            )
            return
        }

        val apkUri = FileProvider.getUriForFile(
            appContext,
            "${appContext.packageName}.update_provider",
            file
        )
        val installIntent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(apkUri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        activity.startActivity(installIntent)
    }

    override fun dismiss() {
        _state.value = UpdateUiState.Idle
    }

    override fun release() {
        scope.cancel()
    }

    companion object {
        private const val LATEST_RELEASE_API =
            "https://api.github.com/repos/Trinity-MD/IdleNav/releases/latest"

        fun isNewerVersion(remoteTag: String, localVer: String): Boolean {
            val r = parseSemver(remoteTag)
            val l = parseSemver(localVer)
            for (i in 0 until 3) {
                if (r[i] > l[i]) return true
                if (r[i] < l[i]) return false
            }
            return false
        }

        private fun parseSemver(raw: String): List<Int> {
            val clean = raw.trim().removePrefix("v").substringBefore("-")
            val parts = clean.split(".")
            return (0 until 3).map { idx -> parts.getOrNull(idx)?.toIntOrNull() ?: 0 }
        }
    }
}
