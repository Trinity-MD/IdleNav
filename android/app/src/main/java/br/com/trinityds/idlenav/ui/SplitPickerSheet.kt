package br.com.trinityds.idlenav.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import br.com.trinityds.idlenav.model.AccountConfig

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun SplitPickerSheet(
    accounts: List<AccountConfig>,
    initialSlot1Id: String?,
    initialSlot2Id: String?,
    onDismiss: () -> Unit,
    onApply: (slot1Id: String, slot2Id: String?) -> Unit
) {
    var selected1 by remember(initialSlot1Id) {
        mutableStateOf(initialSlot1Id ?: accounts.firstOrNull()?.id.orEmpty())
    }
    var selected2 by remember(initialSlot2Id) {
        mutableStateOf(
            initialSlot2Id?.takeIf { it != selected1 }
                ?: accounts.firstOrNull { it.id != selected1 }?.id
        )
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = Color(0xFF111629),
        contentColor = Color.White
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 18.dp)
                .padding(bottom = 26.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Default.GridView, contentDescription = null, tint = Color(0xFF22D3EE))
                Spacer(Modifier.width(8.dp))
                Column {
                    Text(
                        text = "Escolher Perfis das 2 Telas",
                        fontSize = 17.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color.White
                    )
                    Text(
                        text = "Os demais perfis ativos continuam farmando em 2º plano",
                        fontSize = 12.sp,
                        color = Color(0xFF94A3B8)
                    )
                }
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(Color(0xFF171E35))
                    .padding(14.dp)
            ) {
                Text("Tela 1 (T1)", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = Color(0xFF22D3EE))
                Spacer(Modifier.height(8.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    for (acc in accounts) {
                        val isChosen = acc.id == selected1
                        SlotChoiceChip(
                            label = acc.name,
                            active = isChosen,
                            dotColor = if (acc.started && acc.url.isNotBlank()) Color(0xFF22C55E) else Color(0xFF64748B),
                            onClick = {
                                if (acc.id == selected2) {
                                    selected2 = selected1
                                }
                                selected1 = acc.id
                            }
                        )
                    }
                }
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(Color(0xFF171E35))
                    .padding(14.dp)
            ) {
                Text("Tela 2 (T2)", fontSize = 13.sp, fontWeight = FontWeight.Bold, color = Color(0xFFA78BFA))
                Spacer(Modifier.height(8.dp))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    for (acc in accounts) {
                        val isChosen = acc.id == selected2
                        SlotChoiceChip(
                            label = acc.name,
                            active = isChosen,
                            dotColor = if (acc.started && acc.url.isNotBlank()) Color(0xFF22C55E) else Color(0xFF64748B),
                            onClick = {
                                if (acc.id == selected1) {
                                    val old2 = selected2
                                    if (old2 != null) selected1 = old2
                                }
                                selected2 = acc.id
                            }
                        )
                    }
                }
            }

            Button(
                onClick = {
                    if (selected1.isNotBlank()) {
                        onApply(selected1, selected2)
                    }
                    onDismiss()
                },
                colors = ButtonDefaults.buttonColors(
                    containerColor = Color(0xFF6D5EFC),
                    contentColor = Color.White
                ),
                modifier = Modifier.fillMaxWidth().height(48.dp)
            ) {
                Text("Aplicar nas 2 Telas", fontWeight = FontWeight.Bold, color = Color.White)
            }
        }
    }
}

@Composable
private fun SlotChoiceChip(
    label: String,
    active: Boolean,
    dotColor: Color,
    onClick: () -> Unit
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier
            .clip(RoundedCornerShape(10.dp))
            .background(if (active) Color(0xFF6D5EFC) else Color(0xFF0F1528))
            .border(
                1.dp,
                if (active) Color(0xFF22D3EE) else Color(0xFF2B355B),
                RoundedCornerShape(10.dp)
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 9.dp)
    ) {
        Box(
            modifier = Modifier
                .size(7.dp)
                .clip(CircleShape)
                .background(dotColor)
        )
        Spacer(Modifier.width(6.dp))
        Text(
            text = label,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
            color = Color.White
        )
    }
}
