package br.com.trinityds.idlenav.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.HelpOutline
import androidx.compose.material.icons.filled.BatteryChargingFull
import androidx.compose.material.icons.filled.Extension
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.SystemUpdate
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import br.com.trinityds.idlenav.BuildConfig
import br.com.trinityds.idlenav.model.AppUiState
import br.com.trinityds.idlenav.model.RenderQuality
import br.com.trinityds.idlenav.update.UpdateUiState
import kotlin.math.roundToInt

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun SettingsSheet(
    state: AppUiState,
    updateState: UpdateUiState,
    updateChannelName: String,
    onDismiss: () -> Unit,
    onRenderQualityChange: (RenderQuality) -> Unit,
    onPageZoomChange: (Int) -> Unit,
    onDesktopModeChange: (Boolean) -> Unit,
    onDoubleTapZoomChange: (Boolean) -> Unit,
    onPinchZoomChange: (Boolean) -> Unit,
    onAutoIdleMinimizeChange: (Boolean) -> Unit,
    onAutoIdleTouchLockChange: (Boolean) -> Unit,
    onGlobalMutedChange: (Boolean) -> Unit,
    onShowFloatingTouchButtonChange: (Boolean) -> Unit,
    onTouchDimPercentChange: (Int) -> Unit,
    onActivateTouchProtection: () -> Unit,
    onOpenExtensions: () -> Unit,
    onRequestBatteryExemption: () -> Unit,
    onResetBatteryReminder: () -> Unit,
    onCheckForUpdates: () -> Unit,
    onReopenOnboarding: () -> Unit
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = Color(0xFF111629),
        contentColor = Color(0xFFF1F5F9)
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 18.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Default.Settings, contentDescription = null, tint = Color(0xFF22D3EE))
                Spacer(Modifier.width(10.dp))
                Column {
                    Text(
                        text = "Configurações & Otimizações",
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color.White
                    )
                    Text(
                        text = "Zoom, desempenho WebGL, bateria e atualizações",
                        fontSize = 12.sp,
                        color = Color(0xFF94A3B8)
                    )
                }
            }

            // 1. Zoom da Interface / Página (50% - 150%) + Toques & Modo Desktop
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(Color(0xFF171E35))
                    .padding(14.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = "Zoom da Página / Interface",
                        fontSize = 14.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = Color.White
                    )
                    Text(
                        text = "${state.pageZoomPct}%",
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color(0xFF22D3EE)
                    )
                }
                Text(
                    text = "Diminua (60%–85%) para encolher a HUD mantendo a extensão legível",
                    fontSize = 12.sp,
                    color = Color(0xFF94A3B8)
                )
                Spacer(Modifier.height(10.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    for (preset in listOf(60, 75, 85, 100, 125)) {
                        val selected = state.pageZoomPct == preset
                        Text(
                            text = "$preset%",
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = if (selected) Color.White else Color(0xFFCBD5E1),
                            modifier = Modifier
                                .clip(RoundedCornerShape(10.dp))
                                .background(if (selected) Color(0xFF6D5EFC) else Color(0xFF0F1528))
                                .border(
                                    1.dp,
                                    if (selected) Color(0xFF22D3EE) else Color(0xFF2B355B),
                                    RoundedCornerShape(10.dp)
                                )
                                .clickable { onPageZoomChange(preset) }
                                .padding(horizontal = 12.dp, vertical = 8.dp)
                        )
                    }
                }
                Spacer(Modifier.height(6.dp))
                Slider(
                    value = state.pageZoomPct.toFloat(),
                    onValueChange = { onPageZoomChange(((it / 5f).roundToInt() * 5).coerceIn(50, 150)) },
                    valueRange = 50f..150f,
                    colors = SliderDefaults.colors(
                        thumbColor = Color(0xFF22D3EE),
                        activeTrackColor = Color(0xFF6D5EFC),
                        inactiveTrackColor = Color(0xFF0F1528)
                    )
                )
                HorizontalDivider(color = Color(0xFF253052))
                Spacer(Modifier.height(8.dp))
                SettingToggleRow(
                    title = "Zoom por toque duplo",
                    subtitle = "Desative para evitar zoom acidental ao tocar rápido no jogo",
                    checked = state.doubleTapZoomEnabled,
                    onCheckedChange = onDoubleTapZoomChange
                )
                Spacer(Modifier.height(8.dp))
                HorizontalDivider(color = Color(0xFF253052))
                Spacer(Modifier.height(8.dp))
                SettingToggleRow(
                    title = "Zoom por pinça (2 dedos)",
                    subtitle = "Permite aproximar/afastar manualmente com dois dedos",
                    checked = state.pinchZoomEnabled,
                    onCheckedChange = onPinchZoomChange
                )
                Spacer(Modifier.height(8.dp))
                HorizontalDivider(color = Color(0xFF253052))
                Spacer(Modifier.height(8.dp))
                SettingToggleRow(
                    title = "Modo Desktop (Viewport amplo)",
                    subtitle = "Simula tela de computador caso a interface mobile fique cortada",
                    checked = state.desktopMode,
                    onCheckedChange = onDesktopModeChange
                )
            }

            // 2. Qualidade 3D WebGL
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(Color(0xFF171E35))
                    .padding(14.dp)
            ) {
                Text(
                    text = "Escala de Renderização 3D / WebGL",
                    fontSize = 14.sp,
                    fontWeight = FontWeight.SemiBold,
                    color = Color.White
                )
                Text(
                    text = "Reduz resolução interna em jogos 3D para economizar GPU e aquecimento",
                    fontSize = 12.sp,
                    color = Color(0xFF94A3B8)
                )
                Spacer(Modifier.height(10.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    for (q in RenderQuality.entries) {
                        val selected = state.renderQuality == q
                        Text(
                            text = q.label,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = if (selected) Color.White else Color(0xFFCBD5E1),
                            modifier = Modifier
                                .clip(RoundedCornerShape(10.dp))
                                .background(if (selected) Color(0xFF6D5EFC) else Color(0xFF0F1528))
                                .border(
                                    1.dp,
                                    if (selected) Color(0xFF22D3EE) else Color(0xFF2B355B),
                                    RoundedCornerShape(10.dp)
                                )
                                .clickable { onRenderQualityChange(q) }
                                .padding(horizontal = 14.dp, vertical = 9.dp)
                        )
                    }
                }
            }

            // 3. Switches de Otimização
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(Color(0xFF171E35))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                SettingToggleRow(
                    title = "Idle Total ao minimizar",
                    subtitle = "Corta 100% do vídeo WebGL quando sair do app ou bloquear a tela",
                    checked = state.autoIdleOnMinimize,
                    onCheckedChange = onAutoIdleMinimizeChange
                )
                HorizontalDivider(color = Color(0xFF253052))
                SettingToggleRow(
                    title = "Idle Total na Proteção de Toque",
                    subtitle = "Zera FPS de vídeo quando ativar a tela esmaecida do Gaming Hub",
                    checked = state.autoIdleOnTouchLock,
                    onCheckedChange = onAutoIdleTouchLockChange
                )
                HorizontalDivider(color = Color(0xFF253052))
                SettingToggleRow(
                    title = "Mutar áudio das abas",
                    subtitle = "Silencia mídia e WebAudio em todas as contas ativas",
                    checked = state.globalMuted,
                    onCheckedChange = onGlobalMutedChange
                )
                HorizontalDivider(color = Color(0xFF253052))
                SettingToggleRow(
                    title = "Botão flutuante Proteção de Toque",
                    subtitle = "Exibe o botão rápido arrastável sobre o navegador",
                    checked = state.showFloatingTouchButton,
                    onCheckedChange = onShowFloatingTouchButtonChange
                )
            }

            // 4. Proteção de Toque rápida + brilho
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(Color(0xFF171E35))
                    .padding(14.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = "Esmaecimento padrão (1%–100%)",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        color = Color.White
                    )
                    Text(
                        text = "${state.touchProtection.dimPercent}%",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color(0xFF22D3EE)
                    )
                }
                Slider(
                    value = state.touchProtection.dimPercent.toFloat(),
                    onValueChange = { onTouchDimPercentChange(it.roundToInt().coerceIn(1, 100)) },
                    valueRange = 1f..100f,
                    colors = SliderDefaults.colors(
                        thumbColor = Color(0xFF22D3EE),
                        activeTrackColor = Color(0xFF6D5EFC),
                        inactiveTrackColor = Color(0xFF0F1528)
                    )
                )
                Button(
                    onClick = {
                        onDismiss()
                        onActivateTouchProtection()
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = Color(0xFF6D5EFC),
                        contentColor = Color.White
                    ),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text("Ativar Proteção de Toque Agora", fontWeight = FontWeight.Bold, color = Color.White)
                }
            }

            // 5. Bateria & Extensões
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Button(
                    onClick = onRequestBatteryExemption,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (state.batteryExemptionGranted) Color(0xFF065F46) else Color(0xFF78350F),
                        contentColor = Color.White
                    ),
                    modifier = Modifier
                        .weight(1f)
                        .height(48.dp)
                ) {
                    Icon(Icons.Default.BatteryChargingFull, contentDescription = null, tint = Color.White)
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = if (state.batteryExemptionGranted) "Bateria Livre" else "Config. Bateria",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color.White
                    )
                }

                val updatesCount = state.extensionCatalog.updatesAvailableCount
                Button(
                    onClick = {
                        onDismiss()
                        onOpenExtensions()
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = if (updatesCount > 0) Color(0xFF155E75) else Color(0xFF1E293B),
                        contentColor = Color.White
                    ),
                    modifier = Modifier
                        .weight(1f)
                        .height(48.dp)
                ) {
                    Icon(Icons.Default.Extension, contentDescription = null, tint = Color(0xFF22D3EE))
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = if (updatesCount > 0) "Extensões ($updatesCount)" else "Extensões",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color.White
                    )
                }
            }

            if (state.batteryReminderDismissed && !state.batteryExemptionGranted) {
                TextButton(
                    onClick = onResetBatteryReminder,
                    modifier = Modifier.align(Alignment.CenterHorizontally)
                ) {
                    Text("Reativar notificação de lembrete de bateria", color = Color(0xFF22D3EE), fontSize = 12.sp)
                }
            }

            // 6. Atualizações & Tutorial Inicial
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                OutlinedButton(
                    onClick = {
                        onDismiss()
                        onCheckForUpdates()
                    },
                    modifier = Modifier
                        .weight(1f)
                        .height(46.dp)
                ) {
                    Icon(Icons.Default.SystemUpdate, contentDescription = null, tint = Color(0xFF22D3EE))
                    Spacer(Modifier.width(6.dp))
                    val label = when (updateState) {
                        is UpdateUiState.Checking -> "Buscando..."
                        is UpdateUiState.UpToDate -> "Atualizado"
                        else -> "Atualizações"
                    }
                    Text(label, fontSize = 12.sp, color = Color.White)
                }

                OutlinedButton(
                    onClick = {
                        onDismiss()
                        onReopenOnboarding()
                    },
                    modifier = Modifier
                        .weight(1f)
                        .height(46.dp)
                ) {
                    Icon(Icons.AutoMirrored.Filled.HelpOutline, contentDescription = null, tint = Color(0xFFA78BFA))
                    Spacer(Modifier.width(6.dp))
                    Text("Rever Tutorial", fontSize = 12.sp, color = Color.White)
                }
            }

            Text(
                text = "IdleNav v${BuildConfig.VERSION_NAME} ($updateChannelName) • Trinity Mídia Digital e Tecnologia LTDA - ME",
                fontSize = 11.sp,
                color = Color(0xFF64748B),
                modifier = Modifier.align(Alignment.CenterHorizontally)
            )
        }
    }
}

@Composable
private fun SettingToggleRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 10.dp)) {
            Text(text = title, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = Color.White)
            Text(text = subtitle, fontSize = 11.5.sp, color = Color(0xFF94A3B8))
        }
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            colors = SwitchDefaults.colors(
                checkedThumbColor = Color.White,
                checkedTrackColor = Color(0xFF6D5EFC),
                uncheckedTrackColor = Color(0xFF0F1528)
            )
        )
    }
}
