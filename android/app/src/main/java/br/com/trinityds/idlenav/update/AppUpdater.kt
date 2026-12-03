package br.com.trinityds.idlenav.update

import android.app.Activity
import kotlinx.coroutines.flow.StateFlow

sealed class UpdateUiState {
    data object Idle : UpdateUiState()
    data object Checking : UpdateUiState()
    data class UpToDate(val currentVersion: String) : UpdateUiState()
    data class Available(
        val latestVersion: String,
        val notes: String,
        val sizeLabel: String = ""
    ) : UpdateUiState()
    data class Downloading(val progressPct: Int, val latestVersion: String) : UpdateUiState()
    data class ReadyToInstall(val latestVersion: String) : UpdateUiState()
    data class Error(val message: String) : UpdateUiState()
}

interface AppUpdater {
    val state: StateFlow<UpdateUiState>
    val channelName: String
    fun checkForUpdates(manual: Boolean = false)
    fun startUpdate(activity: Activity)
    fun installDownloadedUpdate(activity: Activity)
    fun dismiss()
    fun release()
}
