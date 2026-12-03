package br.com.trinityds.idlenav.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.BatteryChargingFull
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.GridView
import androidx.compose.material.icons.filled.TouchApp
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import br.com.trinityds.idlenav.R

@Composable
fun OnboardingOverlay(
    batteryExemptionGranted: Boolean,
    onRequestBatteryExemption: () -> Unit,
    onFinish: () -> Unit
) {
    var step by remember { mutableIntStateOf(0) }
    val totalSteps = 4

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0xEE080C18))
            .padding(22.dp),
        contentAlignment = Alignment.Center
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(22.dp))
                .background(Color(0xFF111629))
                .border(1.dp, Color(0xFF2B355B), RoundedCornerShape(22.dp))
                .padding(22.dp),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "Passo ${step + 1} de $totalSteps",
                    fontSize = 12.sp,
                    color = Color(0xFF22D3EE),
                    fontWeight = FontWeight.SemiBold
                )
                TextButton(onClick = onFinish) {
                    Text("Pular", color = Color(0xFF94A3B8), fontSize = 13.sp)
                }
            }

            Spacer(Modifier.height(10.dp))

            when (step) {
                0 -> {
                    Image(
                        painter = painterResource(id = R.drawable.ic_launcher_foreground),
                        contentDescription = null,
                        modifier = Modifier
                            .size(72.dp)
                            .clip(RoundedCornerShape(16.dp))
                    )
                    Spacer(Modifier.height(14.dp))
                    Text(
                        text = "Bem-vindo ao IdleNav",
                        fontSize = 20.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color.White,
                        textAlign = TextAlign.Center
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = "Crie quantos perfis isolados quiser no topo (+). Para economizar GPU no celular, apenas 1 (1T) ou 2 telas (2T) ficam renderizando — todas as demais continuam rodando em 2º plano com o vídeo pausado.",
                        fontSize = 13.5.sp,
                        color = Color(0xFFCBD5E1),
                        textAlign = TextAlign.Center
                    )
                    Spacer(Modifier.height(12.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Icon(Icons.Default.GridView, contentDescription = null, tint = Color(0xFF22D3EE), modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = "No modo 2T, arraste a barra do meio livremente e toque em \"Telas\" para escolher quais perfis ficam visíveis.",
                            fontSize = 12.sp,
                            color = Color(0xFF94A3B8)
                        )
                    }
                }

                1 -> {
                    Box(
                        modifier = Modifier
                            .size(64.dp)
                            .clip(CircleShape)
                            .background(if (batteryExemptionGranted) Color(0xFF064E3B) else Color(0xFF451A03)),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = if (batteryExemptionGranted) Icons.Default.CheckCircle else Icons.Default.BatteryChargingFull,
                            contentDescription = null,
                            tint = if (batteryExemptionGranted) Color(0xFF34D399) else Color(0xFFFBBF24),
                            modifier = Modifier.size(34.dp)
                        )
                    }
                    Spacer(Modifier.height(14.dp))
                    Text(
                        text = "Importante: Bateria Sem Restrições",
                        fontSize = 19.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color.White,
                        textAlign = TextAlign.Center
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = "Sem essa permissão, Android (especialmente Samsung/Xiaomi) pode matar o processo em 2º plano e causar tela branca ao voltar.\n\nNo botão abaixo, toque em Bateria → Sem restrições.",
                        fontSize = 13.5.sp,
                        color = Color(0xFFCBD5E1),
                        textAlign = TextAlign.Center
                    )
                    Spacer(Modifier.height(14.dp))
                    Button(
                        onClick = onRequestBatteryExemption,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = if (batteryExemptionGranted) Color(0xFF065F46) else Color(0xFFD97706),
                            contentColor = Color.White
                        ),
                        modifier = Modifier.fillMaxWidth().height(46.dp)
                    ) {
                        Text(
                            text = if (batteryExemptionGranted) "Bateria Sem Restrições: ATIVA" else "Configurar Bateria Agora",
                            fontWeight = FontWeight.Bold,
                            color = Color.White
                        )
                    }
                }

                2 -> {
                    Box(
                        modifier = Modifier
                            .size(64.dp)
                            .clip(CircleShape)
                            .background(Color(0xFF1E1B4B)),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = Icons.Default.TouchApp,
                            contentDescription = null,
                            tint = Color(0xFF22D3EE),
                            modifier = Modifier.size(34.dp)
                        )
                    }
                    Spacer(Modifier.height(14.dp))
                    Text(
                        text = "Idle Total & Proteção de Toque",
                        fontSize = 19.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color.White,
                        textAlign = TextAlign.Center
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = "• Botão Idle no topo (e ao minimizar): zera a renderização de vídeo (0 FPS GPU) mantendo sua conexão ativa.\n\n• Botão flutuante do canto: trava toques acidentais, esmaece a tela de 1% a 100% e mantém o farm acordado (arraste o cadeado ou dê 2 toques no relógio para destravar).",
                        fontSize = 13.5.sp,
                        color = Color(0xFFCBD5E1),
                        textAlign = TextAlign.Center
                    )
                }

                else -> {
                    Box(
                        modifier = Modifier
                            .size(64.dp)
                            .clip(CircleShape)
                            .background(Color(0xFF172554)),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = Icons.Default.Tune,
                            contentDescription = null,
                            tint = Color(0xFF22D3EE),
                            modifier = Modifier.size(34.dp)
                        )
                    }
                    Spacer(Modifier.height(14.dp))
                    Text(
                        text = "Zoom da Interface & Extensões",
                        fontSize = 19.sp,
                        fontWeight = FontWeight.Bold,
                        color = Color.White,
                        textAlign = TextAlign.Center
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = "Em Configurações (⚙️) você ajusta:\n• Zoom da interface (60%–125%) sem encolher a extensão\n• Zoom por toque duplo / pinça e Modo Desktop\n• Escala 3D WebGL (Nativo até 240p) e Extensões (.xpi / .zip)\n\nVocê pode rever este tutorial quando quiser em ⚙️.",
                        fontSize = 13.5.sp,
                        color = Color(0xFFCBD5E1),
                        textAlign = TextAlign.Center
                    )
                }
            }

            Spacer(Modifier.height(18.dp))

            // Step indicator dots
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (i in 0 until totalSteps) {
                    Box(
                        modifier = Modifier
                            .size(if (i == step) 10.dp else 7.dp)
                            .clip(CircleShape)
                            .background(if (i == step) Color(0xFF22D3EE) else Color(0xFF334155))
                    )
                }
            }

            Spacer(Modifier.height(18.dp))

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                if (step > 0) {
                    OutlinedButton(
                        onClick = { step-- },
                        modifier = Modifier.weight(1f).height(46.dp)
                    ) {
                        Text("Voltar", color = Color.White)
                    }
                }
                Button(
                    onClick = {
                        if (step < totalSteps - 1) step++ else onFinish()
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = Color(0xFF6D5EFC),
                        contentColor = Color.White
                    ),
                    modifier = Modifier.weight(1f).height(46.dp)
                ) {
                    Text(
                        text = if (step < totalSteps - 1) "Próximo" else "Começar a usar",
                        fontWeight = FontWeight.Bold,
                        color = Color.White
                    )
                }
            }
        }
    }
}
