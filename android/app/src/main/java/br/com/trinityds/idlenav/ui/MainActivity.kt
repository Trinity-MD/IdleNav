package br.com.trinityds.idlenav.ui

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.Color
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import br.com.trinityds.idlenav.service.NotificationHelper

class MainActivity : ComponentActivity() {
    private val viewModel: MainViewModel by viewModels()

    private val pickExtensionLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri: Uri? ->
        if (uri != null) {
            viewModel.importExtension(uri)
        }
    }

    private val requestNotifPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { _ -> }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        requestNotificationPermissionIfNeeded()
        handleIntentAccountFocus(intent)

        setContent {
            val state by viewModel.uiState.collectAsStateWithLifecycle()
            val updateState by viewModel.updateState.collectAsStateWithLifecycle()

            LaunchedEffect(state.touchProtection.active, state.touchProtection.dimPercent) {
                applyTouchProtectionWindowState(
                    active = state.touchProtection.active,
                    dimPercent = state.touchProtection.dimPercent
                )
            }

            MaterialTheme(
                colorScheme = darkColorScheme(
                    primary = Color(0xFF6D5EFC),
                    secondary = Color(0xFF22D3EE),
                    background = Color(0xFF0B1020),
                    surface = Color(0xFF111629)
                )
            ) {
                IdleNavScreen(
                    state = state,
                    updateState = updateState,
                    updateChannelName = viewModel.appUpdater.channelName,
                    geckoManager = viewModel.geckoManager,
                    onSelectSlot1 = viewModel::selectAccountForSlot1,
                    onSelectSlot2 = viewModel::selectAccountForSlot2,
                    onApplySplitSelection = viewModel::applySplitSelection,
                    onToggleLayout = viewModel::toggleLayoutMode,
                    onSplitRatioChange = viewModel::setSplitRatio,
                    onToggleIdleTotal = viewModel::toggleGlobalIdleTotal,
                    onActivateTouchProtection = viewModel::activateTouchProtection,
                    onDeactivateTouchProtection = viewModel::deactivateTouchProtection,
                    onTouchDimPercentChange = viewModel::setTouchDimPercent,
                    onRenderQualityChange = viewModel::setRenderQuality,
                    onPageZoomChange = viewModel::setPageZoomPct,
                    onDesktopModeChange = viewModel::setDesktopMode,
                    onDoubleTapZoomChange = viewModel::setDoubleTapZoomEnabled,
                    onPinchZoomChange = viewModel::setPinchZoomEnabled,
                    onAutoIdleMinimizeChange = viewModel::setAutoIdleOnMinimize,
                    onAutoIdleTouchLockChange = viewModel::setAutoIdleOnTouchLock,
                    onGlobalMutedChange = viewModel::setGlobalMuted,
                    onShowFloatingTouchButtonChange = viewModel::setShowFloatingTouchButton,
                    onAddAccount = viewModel::addAccount,
                    onEditAccount = viewModel::editAccount,
                    onToggleAccountStarted = viewModel::toggleAccountStarted,
                    onRemoveAccount = viewModel::removeAccount,
                    onReloadAccount = viewModel::reloadAccount,
                    onGoHome = viewModel::goHome,
                    onGoBack = viewModel::goBack,
                    onNavigateSlot = viewModel::navigateSlot,
                    onRefreshExtensionCatalog = { viewModel.refreshExtensionCatalog(silent = false) },
                    onInstallOrUpdatePlugin = viewModel::installOrUpdatePlugin,
                    onTogglePlugin = viewModel::togglePlugin,
                    onUninstallPlugin = viewModel::uninstallPlugin,
                    onToggleExtension = viewModel::toggleExtension,
                    onImportExtensionClick = {
                        pickExtensionLauncher.launch(arrayOf("application/zip", "application/x-xpinstall", "*/*"))
                    },
                    onUninstallExtension = viewModel::uninstallExtension,
                    onClearExtMessage = viewModel::clearExtensionMessage,
                    onSetShowBlockIdlePanel = viewModel::setShowBlockIdlePanel,
                    onRequestBatteryExemption = ::requestIgnoreBatteryOptimizations,
                    onResetBatteryReminder = viewModel::resetBatteryReminder,
                    onFinishOnboarding = viewModel::completeOnboarding,
                    onReopenOnboarding = viewModel::reopenOnboarding,
                    onCheckForUpdates = { viewModel.checkForUpdates(manual = true) },
                    onStartUpdate = { viewModel.startUpdate(this@MainActivity) },
                    onInstallUpdate = { viewModel.installDownloadedUpdate(this@MainActivity) },
                    onDismissUpdateBanner = viewModel::dismissUpdateBanner
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIntentAccountFocus(intent)
    }

    private fun handleIntentAccountFocus(intent: Intent?) {
        val focusAccId = intent?.getStringExtra(NotificationHelper.EXTRA_FOCUS_ACCOUNT_ID)
        if (!focusAccId.isNullOrBlank()) {
            viewModel.selectAccountForSlot1(focusAccId)
        }
    }

    override fun onResume() {
        super.onResume()
        viewModel.onAppBackgroundStateChanged(false)
    }

    override fun onPause() {
        viewModel.maybeNotifyBatteryWhenBackgrounded()
        viewModel.onAppBackgroundStateChanged(true)
        super.onPause()
    }

    private fun applyTouchProtectionWindowState(active: Boolean, dimPercent: Int) {
        val lp = window.attributes
        if (active) {
            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            val hardwareBrightness = (1.0f - (dimPercent / 100f)).coerceIn(0.01f, 0.95f)
            lp.screenBrightness = hardwareBrightness
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            lp.screenBrightness = WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
        }
        window.attributes = lp
    }

    private fun requestNotificationPermissionIfNeeded() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                requestNotifPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        }
    }

    private fun requestIgnoreBatteryOptimizations() {
        try {
            val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
                data = Uri.parse("package:$packageName")
            }
            startActivity(intent)
        } catch (_: Exception) {
            try {
                startActivity(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
            } catch (_: Exception) {
            }
        }
    }
}
