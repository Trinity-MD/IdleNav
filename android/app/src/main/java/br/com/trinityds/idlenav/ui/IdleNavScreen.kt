package br.com.trinityds.idlenav.ui

import android.content.res.Configuration
import android.view.ViewGroup
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Extension
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Language
import androidx.compose.material.icons.filled.PauseCircle
import androidx.compose.material.icons.filled.PlayCircle
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import br.com.trinityds.idlenav.R
import br.com.trinityds.idlenav.engine.GeckoEngineManager
import br.com.trinityds.idlenav.model.AccountConfig
import br.com.trinityds.idlenav.model.AppUiState
import br.com.trinityds.idlenav.model.LayoutMode
import br.com.trinityds.idlenav.model.RenderQuality
import org.mozilla.geckoview.GeckoView

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun IdleNavScreen(
    state: AppUiState,
    geckoManager: GeckoEngineManager,
    onSelectSlot1: (String) -> Unit,
    onSelectSlot2: (String) -> Unit,
    onToggleLayout: () -> Unit,
    onToggleIdleTotal: () -> Unit,
    onActivateTouchProtection: () -> Unit,
    onDeactivateTouchProtection: () -> Unit,
    onTouchDimPercentChange: (Int) -> Unit,
    onRenderQualityChange: (RenderQuality) -> Unit,
    onPageZoomChange: (Int) -> Unit,
    onDesktopModeChange: (Boolean) -> Unit,
    onAutoIdleMinimizeChange: (Boolean) -> Unit,
    onAutoIdleTouchLockChange: (Boolean) -> Unit,
    onGlobalMutedChange: (Boolean) -> Unit,
    onShowFloatingTouchButtonChange: (Boolean) -> Unit,
    onAddAccount: (String, String) -> Unit,
    onEditAccount: (String, String, String) -> Unit,
    onToggleAccountStarted: (String) -> Unit,
    onRemoveAccount: (String) -> Unit,
    onReloadAccount: (String) -> Unit,
    onGoHome: (String) -> Unit,
    onGoBack: (String) -> Unit,
    onNavigateSlot: (String, String) -> Unit,
    onToggleExtension: (String, Boolean) -> Unit,
    onImportExtensionClick: () -> Unit,
    onUninstallExtension: (String) -> Unit,
    onClearExtMessage: () -> Unit,
    onSetShowBlockIdlePanel: (Boolean) -> Unit,
    onRequestBatteryExemption: () -> Unit
) {
    var showAddDialog by remember { mutableStateOf(false) }
    var editingAccount by remember { mutableStateOf<AccountConfig?>(null) }
    var showExtensionsSheet by remember { mutableStateOf(false) }
    var showSettingsSheet by remember { mutableStateOf(false) }
    val isLandscape = LocalConfiguration.current.orientation == Configuration.ORIENTATION_LANDSCAPE

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0xFF0B1020))
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
        ) {
            TopControlBar(
                state = state,
                onSelectAccount = onSelectSlot1,
                onAddClick = { showAddDialog = true },
                onToggleLayout = onToggleLayout,
                onToggleIdleTotal = onToggleIdleTotal,
                onOpenSettings = { showSettingsSheet = true }
            )

            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .background(Color.Black)
            ) {
                if (state.globalIdleTotal) {
                    IdleTotalCurtain(
                        activeAccountsCount = state.activeAccountsCount,
                        onRestoreVideo = onToggleIdleTotal
                    )
                } else if (state.layoutMode == LayoutMode.SINGLE || state.accounts.size <= 1) {
                    val acc1 = state.accounts.firstOrNull { it.id == state.slot1AccountId }
                        ?: state.accounts.firstOrNull()
                    if (acc1 != null) {
                        key(acc1.id) {
                            AccountSlotPane(
                                slotLabel = "Tela 1",
                                account = acc1,
                                allAccounts = state.accounts,
                                currentUrl = state.runtimeStates[acc1.id]?.currentUrl?.takeIf { it.isNotBlank() }
                                    ?: acc1.url,
                                geckoManager = geckoManager,
                                onSelectAccount = onSelectSlot1,
                                onEditProfile = { editingAccount = acc1 },
                                onGoHome = { onGoHome(acc1.id) },
                                onGoBack = { onGoBack(acc1.id) },
                                onReload = { onReloadAccount(acc1.id) },
                                onNavigate = { url -> onNavigateSlot(acc1.id, url) },
                                onToggleStarted = { onToggleAccountStarted(acc1.id) },
                                onRemove = if (state.accounts.size > 1) ({ onRemoveAccount(acc1.id) }) else null,
                                onOpenExtensions = { showExtensionsSheet = true },
                                onOpenSettings = { showSettingsSheet = true },
                                modifier = Modifier.fillMaxSize()
                            )
                        }
                    }
                } else {
                    val acc1 = state.accounts.firstOrNull { it.id == state.slot1AccountId }
                        ?: state.accounts.firstOrNull()
                    val acc2 = state.accounts.firstOrNull { it.id == state.slot2AccountId && it.id != acc1?.id }
                        ?: state.accounts.firstOrNull { it.id != acc1?.id }

                    if (isLandscape) {
                        Row(
                            modifier = Modifier.fillMaxSize(),
                            horizontalArrangement = Arrangement.spacedBy(2.dp)
                        ) {
                            if (acc1 != null) {
                                key("s1_${acc1.id}") {
                                    AccountSlotPane(
                                        slotLabel = "Tela 1",
                                        account = acc1,
                                        allAccounts = state.accounts,
                                        currentUrl = state.runtimeStates[acc1.id]?.currentUrl?.takeIf { it.isNotBlank() }
                                            ?: acc1.url,
                                        geckoManager = geckoManager,
                                        onSelectAccount = onSelectSlot1,
                                        onEditProfile = { editingAccount = acc1 },
                                        onGoHome = { onGoHome(acc1.id) },
                                        onGoBack = { onGoBack(acc1.id) },
                                        onReload = { onReloadAccount(acc1.id) },
                                        onNavigate = { url -> onNavigateSlot(acc1.id, url) },
                                        onToggleStarted = { onToggleAccountStarted(acc1.id) },
                                        onRemove = if (state.accounts.size > 1) ({ onRemoveAccount(acc1.id) }) else null,
                                        onOpenExtensions = { showExtensionsSheet = true },
                                        onOpenSettings = { showSettingsSheet = true },
                                        modifier = Modifier
                                            .weight(1f)
                                            .fillMaxHeight()
                                    )
                                }
                            }
                            if (acc2 != null) {
                                key("s2_${acc2.id}") {
                                    AccountSlotPane(
                                        slotLabel = "Tela 2",
                                        account = acc2,
                                        allAccounts = state.accounts,
                                        currentUrl = state.runtimeStates[acc2.id]?.currentUrl?.takeIf { it.isNotBlank() }
                                            ?: acc2.url,
                                        geckoManager = geckoManager,
                                        onSelectAccount = onSelectSlot2,
                                        onEditProfile = { editingAccount = acc2 },
                                        onGoHome = { onGoHome(acc2.id) },
                                        onGoBack = { onGoBack(acc2.id) },
                                        onReload = { onReloadAccount(acc2.id) },
                                        onNavigate = { url -> onNavigateSlot(acc2.id, url) },
                                        onToggleStarted = { onToggleAccountStarted(acc2.id) },
                                        onRemove = if (state.accounts.size > 1) ({ onRemoveAccount(acc2.id) }) else null,
                                        onOpenExtensions = { showExtensionsSheet = true },
                                        onOpenSettings = { showSettingsSheet = true },
                                        modifier = Modifier
                                            .weight(1f)
                                            .fillMaxHeight()
                                    )
                                }
                            }
                        }
                    } else {
                        Column(
                            modifier = Modifier.fillMaxSize(),
                            verticalArrangement = Arrangement.spacedBy(2.dp)
                        ) {
                            if (acc1 != null) {
                                key("s1_${acc1.id}") {
                                    AccountSlotPane(
                                        slotLabel = "Tela 1",
                                        account = acc1,
                                        allAccounts = state.accounts,
                                        currentUrl = state.runtimeStates[acc1.id]?.currentUrl?.takeIf { it.isNotBlank() }
                                            ?: acc1.url,
                                        geckoManager = geckoManager,
                                        onSelectAccount = onSelectSlot1,
                                        onEditProfile = { editingAccount = acc1 },
                                        onGoHome = { onGoHome(acc1.id) },
                                        onGoBack = { onGoBack(acc1.id) },
                                        onReload = { onReloadAccount(acc1.id) },
                                        onNavigate = { url -> onNavigateSlot(acc1.id, url) },
                                        onToggleStarted = { onToggleAccountStarted(acc1.id) },
                                        onRemove = if (state.accounts.size > 1) ({ onRemoveAccount(acc1.id) }) else null,
                                        onOpenExtensions = { showExtensionsSheet = true },
                                        onOpenSettings = { showSettingsSheet = true },
                                        modifier = Modifier
                                            .weight(1f)
                                            .fillMaxWidth()
                                    )
                                }
                            }
                            if (acc2 != null) {
                                key("s2_${acc2.id}") {
                                    AccountSlotPane(
                                        slotLabel = "Tela 2",
                                        account = acc2,
                                        allAccounts = state.accounts,
                                        currentUrl = state.runtimeStates[acc2.id]?.currentUrl?.takeIf { it.isNotBlank() }
                                            ?: acc2.url,
                                        geckoManager = geckoManager,
                                        onSelectAccount = onSelectSlot2,
                                        onEditProfile = { editingAccount = acc2 },
                                        onGoHome = { onGoHome(acc2.id) },
                                        onGoBack = { onGoBack(acc2.id) },
                                        onReload = { onReloadAccount(acc2.id) },
                                        onNavigate = { url -> onNavigateSlot(acc2.id, url) },
                                        onToggleStarted = { onToggleAccountStarted(acc2.id) },
                                        onRemove = if (state.accounts.size > 1) ({ onRemoveAccount(acc2.id) }) else null,
                                        onOpenExtensions = { showExtensionsSheet = true },
                                        onOpenSettings = { showSettingsSheet = true },
                                        modifier = Modifier
                                            .weight(1f)
                                            .fillMaxWidth()
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        if (state.showFloatingTouchButton && !state.touchProtection.active) {
            FloatingTouchLockButton(onActivate = onActivateTouchProtection)
        }

        if (state.touchProtection.active) {
            TouchProtectionOverlay(
                dimPercent = state.touchProtection.dimPercent,
                activeAccountsCount = state.activeAccountsCount,
                idleTotalEnabled = state.autoIdleOnTouchLock || state.globalIdleTotal,
                onDimPercentChange = onTouchDimPercentChange,
                onUnlock = onDeactivateTouchProtection
            )
        }
    }

    if (showAddDialog) {
        ProfileFormDialog(
            title = "Novo Perfil Isolado",
            confirmLabel = "Criar",
            initialName = "Perfil ${state.accounts.size + 1}",
            initialUrl = "",
            onDismiss = { showAddDialog = false },
            onConfirm = { name, url ->
                onAddAccount(name, url)
                showAddDialog = false
            }
        )
    }

    editingAccount?.let { target ->
        ProfileFormDialog(
            title = "Editar Perfil",
            confirmLabel = "Salvar",
            initialName = target.name,
            initialUrl = target.url,
            onDismiss = { editingAccount = null },
            onConfirm = { name, url ->
                onEditAccount(target.id, name, url)
                editingAccount = null
            }
        )
    }

    if (showSettingsSheet) {
        SettingsSheet(
            state = state,
            onDismiss = { showSettingsSheet = false },
            onRenderQualityChange = onRenderQualityChange,
            onPageZoomChange = onPageZoomChange,
            onDesktopModeChange = onDesktopModeChange,
            onAutoIdleMinimizeChange = onAutoIdleMinimizeChange,
            onAutoIdleTouchLockChange = onAutoIdleTouchLockChange,
            onGlobalMutedChange = onGlobalMutedChange,
            onShowFloatingTouchButtonChange = onShowFloatingTouchButtonChange,
            onTouchDimPercentChange = onTouchDimPercentChange,
            onActivateTouchProtection = onActivateTouchProtection,
            onOpenExtensions = { showExtensionsSheet = true },
            onRequestBatteryExemption = onRequestBatteryExemption
        )
    }

    if (showExtensionsSheet) {
        ExtensionsSheet(
            extensions = state.extensions,
            statusMessage = state.extensionStatusMessage,
            onDismiss = {
                onClearExtMessage()
                showExtensionsSheet = false
            },
            onToggleExtension = onToggleExtension,
            onImportClick = onImportExtensionClick,
            onUninstallExtension = onUninstallExtension
        )
    }

    if (state.showBlockIdlePanel) {
        ModalBottomSheet(
            onDismissRequest = { onSetShowBlockIdlePanel(false) },
            containerColor = Color(0xFF12151E)
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(520.dp)
            ) {
                Text(
                    text = "BlockIdle — Métricas, DPS & Craft",
                    color = Color.White,
                    fontWeight = FontWeight.Bold,
                    fontSize = 14.sp,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)
                )
                AndroidView(
                    factory = { ctx ->
                        WebView(ctx).apply {
                            settings.javaScriptEnabled = true
                            settings.domStorageEnabled = true
                            settings.allowFileAccess = true
                            webViewClient = WebViewClient()
                            loadUrl("file:///android_asset/panel/blockidle_panel.html")
                        }
                    },
                    modifier = Modifier.fillMaxSize()
                )
            }
        }
    }
}

@Composable
private fun TopControlBar(
    state: AppUiState,
    onSelectAccount: (String) -> Unit,
    onAddClick: () -> Unit,
    onToggleLayout: () -> Unit,
    onToggleIdleTotal: () -> Unit,
    onOpenSettings: () -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(Color(0xFF0E1428))
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Row(
            modifier = Modifier
                .weight(1f)
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            for (acc in state.accounts) {
                val runtime = state.runtimeStates[acc.id]
                val isRendering = acc.id == state.slot1AccountId ||
                    (state.layoutMode == LayoutMode.SPLIT && acc.id == state.slot2AccountId)
                val chipBg = if (isRendering) Color(0xFF6D5EFC) else Color(0xFF192242)
                val dotColor = when {
                    !acc.started -> Color(0xFF64748B)
                    runtime?.isRenderingSlot == true -> Color(0xFF22D3EE)
                    acc.url.isNotBlank() -> Color(0xFF22C55E)
                    else -> Color(0xFF94A3B8)
                }

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .height(40.dp)
                        .clip(RoundedCornerShape(20.dp))
                        .background(chipBg)
                        .border(
                            1.dp,
                            if (isRendering) Color(0xFF22D3EE) else Color(0xFF2B355B),
                            RoundedCornerShape(20.dp)
                        )
                        .clickable { onSelectAccount(acc.id) }
                        .padding(horizontal = 14.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(dotColor)
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = acc.name,
                        color = Color.White,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }

            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(CircleShape)
                    .background(Color(0xFF1E293B))
                    .border(1.dp, Color(0xFF334155), CircleShape)
                    .clickable(onClick = onAddClick),
                contentAlignment = Alignment.Center
            ) {
                Icon(Icons.Default.Add, contentDescription = "Novo Perfil", tint = Color(0xFF22D3EE), modifier = Modifier.size(22.dp))
            }
        }

        // Layout 1T / 2T toggle (min 40dp touch target)
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier
                .height(40.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(if (state.layoutMode == LayoutMode.SPLIT) Color(0xFF6D5EFC) else Color(0xFF192242))
                .border(1.dp, Color(0xFF334155), RoundedCornerShape(10.dp))
                .clickable(onClick = onToggleLayout)
                .padding(horizontal = 10.dp)
        ) {
            Icon(Icons.Default.GridView, contentDescription = "Telas", tint = Color.White, modifier = Modifier.size(16.dp))
            Spacer(Modifier.width(4.dp))
            Text(
                text = if (state.layoutMode == LayoutMode.SPLIT) "2T" else "1T",
                color = Color.White,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold
            )
        }

        // Idle Total button
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier
                .height(40.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(if (state.globalIdleTotal) Color(0xFFDC2626) else Color(0xFF192242))
                .border(1.dp, Color(0xFF334155), RoundedCornerShape(10.dp))
                .clickable(onClick = onToggleIdleTotal)
                .padding(horizontal = 10.dp)
        ) {
            Icon(Icons.Default.VisibilityOff, contentDescription = "Idle Total", tint = Color.White, modifier = Modifier.size(16.dp))
            Spacer(Modifier.width(4.dp))
            Text(
                text = if (state.globalIdleTotal) "OFF" else "Idle",
                color = Color.White,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold
            )
        }

        // Settings button (44dp)
        IconButton(
            onClick = onOpenSettings,
            modifier = Modifier
                .size(42.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(Color(0xFF192242))
        ) {
            Icon(Icons.Default.Settings, contentDescription = "Configurações", tint = Color(0xFF22D3EE), modifier = Modifier.size(22.dp))
        }
    }
}

@Composable
private fun IdleTotalCurtain(
    activeAccountsCount: Int,
    onRestoreVideo: () -> Unit
) {
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black),
        contentAlignment = Alignment.Center
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            modifier = Modifier.padding(24.dp)
        ) {
            Icon(
                imageVector = Icons.Default.VisibilityOff,
                contentDescription = null,
                tint = Color(0xFF22D3EE),
                modifier = Modifier.size(52.dp)
            )
            Spacer(Modifier.height(14.dp))
            Text(
                text = "IDLE TOTAL ATIVO",
                color = Color.White,
                fontSize = 20.sp,
                fontWeight = FontWeight.Bold
            )
            Spacer(Modifier.height(8.dp))
            Text(
                text = "Renderização de vídeo/WebGL desligada (0 FPS GPU).\n$activeAccountsCount perfil(is) continuam ativos em segundo plano.",
                color = Color(0xFF94A3B8),
                fontSize = 14.sp,
                textAlign = TextAlign.Center
            )
            Spacer(Modifier.height(20.dp))
            Button(
                onClick = onRestoreVideo,
                colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF6D5EFC)),
                modifier = Modifier.height(48.dp)
            ) {
                Text("Reativar Vídeo Agora", color = Color.White, fontWeight = FontWeight.Bold, fontSize = 14.sp)
            }
        }
    }
}

@Composable
private fun AccountSlotPane(
    slotLabel: String,
    account: AccountConfig,
    allAccounts: List<AccountConfig>,
    currentUrl: String,
    geckoManager: GeckoEngineManager,
    onSelectAccount: (String) -> Unit,
    onEditProfile: () -> Unit,
    onGoHome: () -> Unit,
    onGoBack: () -> Unit,
    onReload: () -> Unit,
    onNavigate: (String) -> Unit,
    onToggleStarted: () -> Unit,
    onRemove: (() -> Unit)?,
    onOpenExtensions: () -> Unit,
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier
) {
    var slotMenuOpen by remember { mutableStateOf(false) }
    var editingUrl by remember { mutableStateOf(false) }
    var urlInput by remember(currentUrl) { mutableStateOf(currentUrl) }

    val session = if (account.started && account.url.isNotBlank()) geckoManager.getSession(account.id) else null

    Column(modifier = modifier.border(1.dp, Color(0xFF1F2947))) {
        // Touch-friendly 46dp slot navigation bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(Color(0xFF131930))
                .padding(horizontal = 6.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Box {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .height(38.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF1B2444))
                        .clickable { slotMenuOpen = true }
                        .padding(horizontal = 10.dp)
                ) {
                    Text(
                        text = "${account.name} ▼",
                        color = Color(0xFF22D3EE),
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                DropdownMenu(
                    expanded = slotMenuOpen,
                    onDismissRequest = { slotMenuOpen = false }
                ) {
                    for (cand in allAccounts) {
                        DropdownMenuItem(
                            text = { Text("$slotLabel: ${cand.name}") },
                            onClick = {
                                slotMenuOpen = false
                                onSelectAccount(cand.id)
                            }
                        )
                    }
                }
            }

            IconButton(onClick = onEditProfile, modifier = Modifier.size(38.dp)) {
                Icon(Icons.Default.Edit, contentDescription = "Renomear Perfil", tint = Color(0xFF94A3B8), modifier = Modifier.size(18.dp))
            }

            IconButton(onClick = onGoHome, modifier = Modifier.size(38.dp)) {
                Icon(Icons.Default.Home, contentDescription = "Início", tint = Color.White, modifier = Modifier.size(20.dp))
            }

            if (session != null) {
                IconButton(onClick = onGoBack, modifier = Modifier.size(38.dp)) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Voltar", tint = Color.White, modifier = Modifier.size(18.dp))
                }
            }

            // Address bar
            Box(
                modifier = Modifier
                    .weight(1f)
                    .height(38.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(Color(0xFF0B1020))
                    .border(1.dp, Color(0xFF253052), RoundedCornerShape(8.dp))
                    .clickable {
                        urlInput = currentUrl
                        editingUrl = true
                    }
                    .padding(horizontal = 10.dp),
                contentAlignment = Alignment.CenterStart
            ) {
                Text(
                    text = currentUrl.ifBlank { "Pesquisar ou digitar URL..." },
                    color = if (currentUrl.isBlank()) Color(0xFF64748B) else Color(0xFFE2E8F0),
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }

            if (session != null) {
                IconButton(onClick = onReload, modifier = Modifier.size(38.dp)) {
                    Icon(Icons.Default.Refresh, contentDescription = "Recarregar", tint = Color.White, modifier = Modifier.size(19.dp))
                }
                IconButton(onClick = onToggleStarted, modifier = Modifier.size(38.dp)) {
                    Icon(
                        imageVector = if (account.started) Icons.Default.PauseCircle else Icons.Default.PlayCircle,
                        contentDescription = if (account.started) "Pausar conta" else "Ligar conta",
                        tint = if (account.started) Color(0xFF22C55E) else Color(0xFF94A3B8),
                        modifier = Modifier.size(20.dp)
                    )
                }
            }
            if (onRemove != null) {
                IconButton(onClick = onRemove, modifier = Modifier.size(38.dp)) {
                    Icon(Icons.Default.Delete, contentDescription = "Excluir", tint = Color(0xFFF87171), modifier = Modifier.size(18.dp))
                }
            }
        }

        if (account.url.isBlank()) {
            HomePane(
                accountName = account.name,
                onNavigate = onNavigate,
                onEditProfile = onEditProfile,
                onOpenExtensions = onOpenExtensions,
                onOpenSettings = onOpenSettings,
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
            )
        } else if (session != null) {
            val viewHolder = remember(account.id) { mutableStateOf<GeckoView?>(null) }
            AndroidView(
                factory = { ctx ->
                    GeckoView(ctx).apply {
                        layoutParams = ViewGroup.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.MATCH_PARENT
                        )
                        geckoManager.attachSessionToView(account.id, this)
                        viewHolder.value = this
                    }
                },
                update = { gv ->
                    geckoManager.attachSessionToView(account.id, gv)
                },
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
            )
            DisposableEffect(account.id) {
                onDispose {
                    viewHolder.value?.let { geckoManager.detachView(it) }
                }
            }
        } else {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .background(Color(0xFF090D1A)),
                contentAlignment = Alignment.Center
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(
                        text = "${account.name} está desligada",
                        color = Color(0xFF94A3B8),
                        fontSize = 14.sp
                    )
                    Spacer(Modifier.height(12.dp))
                    Button(
                        onClick = onToggleStarted,
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF6D5EFC)),
                        modifier = Modifier.height(46.dp)
                    ) {
                        Text("Ligar ${account.name}", fontWeight = FontWeight.Bold)
                    }
                }
            }
        }
    }

    if (editingUrl) {
        AlertDialog(
            onDismissRequest = { editingUrl = false },
            title = { Text("Abrir URL ou Pesquisar — ${account.name}") },
            text = {
                OutlinedTextField(
                    value = urlInput,
                    onValueChange = { urlInput = it },
                    singleLine = true,
                    label = { Text("Site ou busca no Google") },
                    placeholder = { Text("https://...") },
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
                    keyboardActions = KeyboardActions(onGo = {
                        editingUrl = false
                        onNavigate(urlInput)
                    })
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        editingUrl = false
                        onNavigate(urlInput)
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF6D5EFC))
                ) { Text("Ir") }
            },
            dismissButton = {
                TextButton(onClick = { editingUrl = false }) { Text("Cancelar") }
            }
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun HomePane(
    accountName: String,
    onNavigate: (String) -> Unit,
    onEditProfile: () -> Unit,
    onOpenExtensions: () -> Unit,
    onOpenSettings: () -> Unit,
    modifier: Modifier = Modifier
) {
    var query by remember { mutableStateOf("") }

    Column(
        modifier = modifier
            .background(Color(0xFF0B1020))
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 22.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Image(
            painter = painterResource(id = R.drawable.ic_launcher_foreground),
            contentDescription = "IdleNav Logo",
            modifier = Modifier
                .size(72.dp)
                .clip(RoundedCornerShape(18.dp))
        )
        Spacer(Modifier.height(10.dp))
        Text(
            text = "IdleNav",
            color = Color.White,
            fontSize = 22.sp,
            fontWeight = FontWeight.Bold
        )
        Text(
            text = "Sessão isolada: $accountName",
            color = Color(0xFF22D3EE),
            fontSize = 13.sp
        )

        Spacer(Modifier.height(18.dp))

        OutlinedTextField(
            value = query,
            onValueChange = { query = it },
            singleLine = true,
            placeholder = { Text("Digite um site ou pesquise no Google...", color = Color(0xFF64748B)) },
            leadingIcon = { Icon(Icons.Default.Search, contentDescription = null, tint = Color(0xFF22D3EE)) },
            trailingIcon = {
                if (query.isNotBlank()) {
                    TextButton(onClick = { onNavigate(query) }) {
                        Text("Ir", color = Color(0xFF22D3EE), fontWeight = FontWeight.Bold)
                    }
                }
            },
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
            keyboardActions = KeyboardActions(onGo = { if (query.isNotBlank()) onNavigate(query) }),
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = Color(0xFF6D5EFC),
                unfocusedBorderColor = Color(0xFF2B355B),
                focusedTextColor = Color.White,
                unfocusedTextColor = Color.White,
                focusedContainerColor = Color(0xFF111629),
                unfocusedContainerColor = Color(0xFF111629)
            ),
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier.fillMaxWidth()
        )

        Spacer(Modifier.height(20.dp))

        Text(
            text = "Acesso rápido & recomendações",
            color = Color(0xFF94A3B8),
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.align(Alignment.Start)
        )
        Spacer(Modifier.height(10.dp))

        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            QuickSiteCard("Google", "https://www.google.com", onNavigate)
            QuickSiteCard("DuckDuckGo", "https://duckduckgo.com", onNavigate)
            QuickSiteCard("Wikipedia", "https://pt.wikipedia.org", onNavigate)
            QuickSiteCard("BlockIdle (Rec.)", "https://blockidle.io", onNavigate, highlight = true)
        }

        Spacer(Modifier.height(20.dp))

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            OutlinedButton(
                onClick = onEditProfile,
                modifier = Modifier
                    .weight(1f)
                    .height(46.dp)
            ) {
                Icon(Icons.Default.Edit, contentDescription = null, tint = Color(0xFF22D3EE), modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(6.dp))
                Text("Editar Perfil", color = Color.White, fontSize = 12.sp)
            }
            OutlinedButton(
                onClick = onOpenExtensions,
                modifier = Modifier
                    .weight(1f)
                    .height(46.dp)
            ) {
                Icon(Icons.Default.Extension, contentDescription = null, tint = Color(0xFFA78BFA), modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(6.dp))
                Text("Extensões", color = Color.White, fontSize = 12.sp)
            }
        }
    }
}

@Composable
private fun QuickSiteCard(
    title: String,
    url: String,
    onNavigate: (String) -> Unit,
    highlight: Boolean = false
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier
            .height(46.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (highlight) Color(0xFF1A2040) else Color(0xFF131930))
            .border(
                1.dp,
                if (highlight) Color(0xFF6D5EFC) else Color(0xFF263050),
                RoundedCornerShape(12.dp)
            )
            .clickable { onNavigate(url) }
            .padding(horizontal = 14.dp)
    ) {
        Icon(
            imageVector = Icons.Default.Language,
            contentDescription = null,
            tint = if (highlight) Color(0xFF22D3EE) else Color(0xFF94A3B8),
            modifier = Modifier.size(18.dp)
        )
        Spacer(Modifier.width(8.dp))
        Text(
            text = title,
            color = Color.White,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold
        )
    }
}

@Composable
private fun ProfileFormDialog(
    title: String,
    confirmLabel: String,
    initialName: String,
    initialUrl: String,
    onDismiss: () -> Unit,
    onConfirm: (String, String) -> Unit
) {
    var name by remember { mutableStateOf(initialName) }
    var url by remember { mutableStateOf(initialUrl) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    singleLine = true,
                    label = { Text("Nome do perfil") }
                )
                OutlinedTextField(
                    value = url,
                    onValueChange = { url = it },
                    singleLine = true,
                    label = { Text("URL inicial (vazio = Tela Home)") },
                    placeholder = { Text("Deixe vazio para abrir na Home") }
                )
            }
        },
        confirmButton = {
            Button(
                onClick = { onConfirm(name, url) },
                colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF6D5EFC))
            ) {
                Text(confirmLabel)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancelar") }
        }
    )
}
