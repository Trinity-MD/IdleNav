package br.com.trinityds.idlenav.update

import android.app.Activity
import android.content.Context
import br.com.trinityds.idlenav.BuildConfig
import com.google.android.play.core.appupdate.AppUpdateInfo
import com.google.android.play.core.appupdate.AppUpdateManager
import com.google.android.play.core.appupdate.AppUpdateManagerFactory
import com.google.android.play.core.appupdate.AppUpdateOptions
import com.google.android.play.core.install.InstallStateUpdatedListener
import com.google.android.play.core.install.model.AppUpdateType
import com.google.android.play.core.install.model.InstallStatus
import com.google.android.play.core.install.model.UpdateAvailability
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Play Store flavor updater using official Google Play In-App Updates (Flexible flow).
 * Zero APK sideloading or REQUEST_INSTALL_PACKAGES permission.
 */
class PlatformAppUpdater(private val appContext: Context) : AppUpdater {
    override val channelName: String = "Google Play"

    private val _state = MutableStateFlow<UpdateUiState>(UpdateUiState.Idle)
    override val state: StateFlow<UpdateUiState> = _state.asStateFlow()

    private val manager: AppUpdateManager = AppUpdateManagerFactory.create(appContext)
    private var cachedInfo: AppUpdateInfo? = null
    private var latestVersionLabel: String = "Play Store"

    private val installListener = InstallStateUpdatedListener { state ->
        when (state.installStatus()) {
            InstallStatus.DOWNLOADING -> {
                val total = state.totalBytesToDownload().coerceAtLeast(1L)
                val pct = ((state.bytesDownloaded() * 100L) / total).toInt().coerceIn(0, 100)
                _state.value = UpdateUiState.Downloading(pct, latestVersionLabel)
            }
            InstallStatus.DOWNLOADED -> {
                _state.value = UpdateUiState.ReadyToInstall(latestVersionLabel)
            }
            InstallStatus.FAILED -> {
                _state.value = UpdateUiState.Error("Falha ao baixar atualização pela Google Play.")
            }
            InstallStatus.CANCELED -> {
                _state.value = UpdateUiState.Idle
            }
            else -> Unit
        }
    }

    init {
        manager.registerListener(installListener)
    }

    override fun checkForUpdates(manual: Boolean) {
        if (manual) {
            _state.value = UpdateUiState.Checking
        }
        manager.appUpdateInfo
            .addOnSuccessListener { info ->
                cachedInfo = info
                if (info.installStatus() == InstallStatus.DOWNLOADED) {
                    latestVersionLabel = "vCode ${info.availableVersionCode()}"
                    _state.value = UpdateUiState.ReadyToInstall(latestVersionLabel)
                    return@addOnSuccessListener
                }
                val isAvail = info.updateAvailability() == UpdateAvailability.UPDATE_AVAILABLE &&
                    info.isUpdateTypeAllowed(AppUpdateType.FLEXIBLE)
                if (isAvail) {
                    latestVersionLabel = "Versão #${info.availableVersionCode()}"
                    _state.value = UpdateUiState.Available(
                        latestVersion = latestVersionLabel,
                        notes = "Nova atualização oficial disponível via Google Play In-App Update."
                    )
                } else if (manual) {
                    _state.value = UpdateUiState.UpToDate(BuildConfig.VERSION_NAME)
                }
            }
            .addOnFailureListener {
                if (manual) {
                    _state.value = UpdateUiState.Error(
                        "Não foi possível consultar a Google Play Store agora."
                    )
                }
            }
    }

    override fun startUpdate(activity: Activity) {
        val info = cachedInfo
        if (info == null) {
            checkForUpdates(manual = true)
            return
        }
        try {
            manager.startUpdateFlowForResult(
                info,
                activity,
                AppUpdateOptions.newBuilder(AppUpdateType.FLEXIBLE).build(),
                REQ_CODE_PLAY_UPDATE
            )
        } catch (e: Exception) {
            _state.value = UpdateUiState.Error("Erro ao iniciar atualização: ${e.message ?: "desconhecido"}")
        }
    }

    override fun installDownloadedUpdate(activity: Activity) {
        manager.completeUpdate()
    }

    override fun dismiss() {
        _state.value = UpdateUiState.Idle
    }

    override fun release() {
        try {
            manager.unregisterListener(installListener)
        } catch (_: Exception) {
        }
    }

    companion object {
        private const val REQ_CODE_PLAY_UPDATE = 7102
    }
}
