package br.com.trinityds.idlenav.ui

import android.content.Context
import android.os.BatteryManager
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.LockOpen
import androidx.compose.material.icons.filled.TouchApp
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.roundToInt

/**
 * Draggable Gaming Hub style floating trigger button.
 */
@Composable
fun FloatingTouchLockButton(
    onActivate: () -> Unit,
    modifier: Modifier = Modifier
) {
    var offsetX by remember { mutableFloatStateOf(0f) }
    var offsetY by remember { mutableFloatStateOf(0f) }

    Box(modifier = modifier.fillMaxSize()) {
        FloatingActionButton(
            onClick = onActivate,
            containerColor = Color(0xEE131930),
            contentColor = Color(0xFF22D3EE),
            shape = CircleShape,
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .navigationBarsPadding()
                .padding(end = 18.dp, bottom = 24.dp)
                .size(54.dp)
                .offset { IntOffset(offsetX.roundToInt(), offsetY.roundToInt()) }
                .border(1.5.dp, Color(0xFF6D5EFC), CircleShape)
                .pointerInput(Unit) {
                    detectDragGestures { change, dragAmount ->
                        change.consume()
                        offsetX += dragAmount.x
                        offsetY += dragAmount.y
                    }
                }
        ) {
            Icon(
                imageVector = Icons.Default.TouchApp,
                contentDescription = "Proteção de Toque",
                modifier = Modifier.size(26.dp)
            )
        }
    }
}

/**
 * Full-screen Samsung Gaming Hub style Touch Protection overlay:
 * - Sibling background blocker absorbs accidental taps without stealing drags from Slider / SlideToUnlockBar
 * - Adjustable 1% to 100% dim/blackout
 * - Smooth slide-to-unlock padlock + double-tap emergency unlock backup on header
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun TouchProtectionOverlay(
    dimPercent: Int,
    activeAccountsCount: Int,
    idleTotalEnabled: Boolean,
    onDimPercentChange: (Int) -> Unit,
    onUnlock: () -> Unit
) {
    val context = LocalContext.current
    var clockText by remember { mutableStateOf("") }
    var batteryPct by remember { mutableIntStateOf(100) }
    var burnInShiftIdx by remember { mutableIntStateOf(0) }

    LaunchedEffect(Unit) {
        val fmt = SimpleDateFormat("HH:mm", Locale.getDefault())
        while (true) {
            clockText = fmt.format(Date())
            val bm = context.getSystemService(Context.BATTERY_SERVICE) as? BatteryManager
            batteryPct = bm?.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY) ?: 100
            burnInShiftIdx = (burnInShiftIdx + 1) % 4
            delay(15_000L)
        }
    }

    val overlayAlpha = (0.20f + (dimPercent / 100f) * 0.785f).coerceIn(0.20f, 0.985f)
    val contentVisibility = (1.0f - (dimPercent / 100f) * 0.50f).coerceIn(0.50f, 1.0f)
    val shiftDpX = when (burnInShiftIdx) {
        1 -> 6.dp
        2 -> (-6).dp
        else -> 0.dp
    }
    val shiftDpY = when (burnInShiftIdx) {
        1 -> 4.dp
        3 -> (-4).dp
        else -> 0.dp
    }

    Box(modifier = Modifier.fillMaxSize()) {
        // Sibling touch-absorber layer BEHIND controls so GeckoView gets zero accidental touches,
        // while Slider and SlideToUnlockBar on top receive unrestricted drag gestures.
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = overlayAlpha))
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {}
                )
        )

        Column(
            modifier = Modifier
                .fillMaxSize()
                .navigationBarsPadding()
                .padding(horizontal = 24.dp, vertical = 48.dp)
                .offset(x = shiftDpX, y = shiftDpY)
                .alpha(contentVisibility),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                modifier = Modifier.combinedClickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = {},
                    onDoubleClick = onUnlock
                )
            ) {
                Text(
                    text = clockText.ifBlank { "--:--" },
                    fontSize = 50.sp,
                    fontWeight = FontWeight.Light,
                    color = Color(0xFFCBD5E1)
                )
                Spacer(Modifier.height(6.dp))
                Text(
                    text = if (idleTotalEnabled) {
                        "Proteção de Toque • Idle Total (0 FPS vídeo)"
                    } else {
                        "Proteção de Toque • Tela esmaecida"
                    },
                    fontSize = 13.sp,
                    color = Color(0xFF94A3B8)
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = "$activeAccountsCount conta(s) ativa(s) • Bateria $batteryPct%",
                    fontSize = 12.sp,
                    color = Color(0xFF22D3EE)
                )
            }

            // 1% to 100% dimness slider
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(Color(0x9912182B))
                    .border(1.dp, Color(0x66334155), RoundedCornerShape(18.dp))
                    .padding(horizontal = 18.dp, vertical = 14.dp),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        text = "Esmaecimento da tela",
                        fontSize = 13.sp,
                        color = Color(0xFFCBD5E1)
                    )
                    Text(
                        text = "$dimPercent%",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color(0xFF22D3EE)
                    )
                }
                Spacer(Modifier.height(4.dp))
                Slider(
                    value = dimPercent.toFloat(),
                    onValueChange = { onDimPercentChange(it.roundToInt().coerceIn(1, 100)) },
                    valueRange = 1f..100f,
                    colors = SliderDefaults.colors(
                        thumbColor = Color(0xFF22D3EE),
                        activeTrackColor = Color(0xFF6D5EFC),
                        inactiveTrackColor = Color(0xFF1E293B)
                    )
                )
            }

            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                SlideToUnlockBar(onUnlock = onUnlock)
                Spacer(Modifier.height(8.dp))
                Text(
                    text = "Dica: toque duplo no relógio também desbloqueia",
                    fontSize = 11.sp,
                    color = Color(0xFF64748B)
                )
            }
        }
    }
}

@Composable
private fun SlideToUnlockBar(onUnlock: () -> Unit) {
    val thumbSizeDp = 60.dp
    val density = LocalDensity.current

    BoxWithConstraints(
        modifier = Modifier
            .fillMaxWidth()
            .height(68.dp)
            .clip(RoundedCornerShape(34.dp))
            .background(Color(0xCC11162B))
            .border(1.5.dp, Color(0xFF6D5EFC), RoundedCornerShape(34.dp))
            .padding(4.dp)
    ) {
        val maxDragPx = with(density) { (maxWidth - thumbSizeDp).toPx().coerceAtLeast(1f) }
        var dragPx by remember { mutableFloatStateOf(0f) }
        val progress = (dragPx / maxDragPx).coerceIn(0f, 1f)

        Text(
            text = if (progress >= 0.62f) "Solte para desbloquear" else "Arraste o cadeado →",
            color = Color(0xFFE2E8F0).copy(alpha = (1f - progress * 0.4f)),
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.align(Alignment.Center)
        )

        Box(
            modifier = Modifier
                .offset { IntOffset(dragPx.roundToInt(), 0) }
                .size(thumbSizeDp)
                .clip(CircleShape)
                .background(if (progress >= 0.62f) Color(0xFF22D3EE) else Color(0xFF6D5EFC))
                .pointerInput(maxDragPx) {
                    detectHorizontalDragGestures(
                        onHorizontalDrag = { change, dragAmount ->
                            change.consume()
                            dragPx = (dragPx + dragAmount).coerceIn(0f, maxDragPx)
                        },
                        onDragEnd = {
                            if (dragPx >= maxDragPx * 0.62f) {
                                onUnlock()
                            } else {
                                dragPx = 0f
                            }
                        },
                        onDragCancel = {
                            dragPx = 0f
                        }
                    )
                },
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = if (progress >= 0.62f) Icons.Default.LockOpen else Icons.Default.Lock,
                contentDescription = "Desbloquear",
                tint = Color.White,
                modifier = Modifier.size(26.dp)
            )
        }
    }
}
