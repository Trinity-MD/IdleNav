package br.com.trinityds.idlenav.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Download
import androidx.compose.material.icons.filled.Extension
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.SystemUpdateAlt
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import br.com.trinityds.idlenav.model.CatalogExtension
import br.com.trinityds.idlenav.model.ExtensionCatalogState
import br.com.trinityds.idlenav.model.ExtensionItem
import br.com.trinityds.idlenav.model.InstalledPlugin

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ExtensionsSheet(
    catalogState: ExtensionCatalogState,
    legacyExtensions: List<ExtensionItem>,
    legacyStatusMessage: String?,
    onDismiss: () -> Unit,
    onRefreshCatalog: () -> Unit,
    onInstallOrUpdatePlugin: (CatalogExtension) -> Unit,
    onTogglePlugin: (String, Boolean) -> Unit,
    onUninstallPlugin: (String) -> Unit,
    onToggleLegacyExtension: (String, Boolean) -> Unit,
    onImportClick: () -> Unit,
    onUninstallLegacyExtension: (String) -> Unit
) {
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = Color(0xFF111629),
        contentColor = Color(0xFFF1F5F9)
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp)
                .padding(bottom = 24.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.weight(1f)
                ) {
                    Icon(
                        imageVector = Icons.Default.Extension,
                        contentDescription = null,
                        tint = Color(0xFF22D3EE)
                    )
                    Spacer(Modifier.width(8.dp))
                    Column {
                        Text(
                            text = "Extensões & Plugins",
                            fontSize = 17.sp,
                            fontWeight = FontWeight.Bold,
                            color = Color(0xFFF8FAFC)
                        )
                        Text(
                            text = "Catálogo online (GitHub) — atualize sem precisar atualizar o app",
                            fontSize = 11.5.sp,
                            color = Color(0xFF94A3B8)
                        )
                    }
                }

                Spacer(Modifier.width(8.dp))

                OutlinedButton(
                    onClick = onRefreshCatalog,
                    enabled = !catalogState.loading,
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                ) {
                    if (catalogState.loading) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(16.dp),
                            strokeWidth = 2.dp,
                            color = Color(0xFF22D3EE)
                        )
                    } else {
                        Icon(
                            Icons.Default.Refresh,
                            contentDescription = "Atualizar catálogo",
                            tint = Color(0xFF22D3EE),
                            modifier = Modifier.size(16.dp)
                        )
                    }
                    Spacer(Modifier.width(4.dp))
                    Text("Atualizar", fontSize = 12.sp, color = Color.White)
                }
            }

            val errorMsg = catalogState.lastError
            val infoMsg = catalogState.statusMessage ?: legacyStatusMessage
            if (!errorMsg.isNullOrBlank()) {
                Spacer(Modifier.height(10.dp))
                Text(
                    text = errorMsg,
                    fontSize = 12.sp,
                    color = Color(0xFFFCA5A5),
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF3F151D))
                        .padding(10.dp)
                )
            } else if (!infoMsg.isNullOrBlank()) {
                Spacer(Modifier.height(10.dp))
                Text(
                    text = infoMsg,
                    fontSize = 12.sp,
                    color = Color(0xFF22D3EE),
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF17223B))
                        .padding(10.dp)
                )
            }

            Spacer(Modifier.height(12.dp))

            LazyColumn(
                verticalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(max = 460.dp)
            ) {
                item(key = "hdr_installed") {
                    SectionTitle(
                        title = "Instaladas (${catalogState.installed.size})",
                        subtitle = if (catalogState.installed.isEmpty()) {
                            "Nenhuma extensão instalada ainda. Escolha uma no catálogo abaixo!"
                        } else {
                            "Ative ou desative por aqui; as abas serão recarregadas automaticamente."
                        }
                    )
                }

                items(catalogState.installed, key = { "inst_${it.id}" }) { plugin ->
                    val updateEntry = catalogState.availableUpdateFor(plugin.id)
                    val isBusy = catalogState.busyExtensionId == plugin.id
                    InstalledPluginCard(
                        plugin = plugin,
                        updateEntry = updateEntry,
                        isBusy = isBusy,
                        anyBusy = catalogState.busyExtensionId != null,
                        onToggle = { onTogglePlugin(plugin.id, it) },
                        onUninstall = { onUninstallPlugin(plugin.id) },
                        onUpdate = { if (updateEntry != null) onInstallOrUpdatePlugin(updateEntry) }
                    )
                }

                item(key = "hdr_catalog") {
                    Spacer(Modifier.height(4.dp))
                    HorizontalDivider(color = Color(0xFF222D4A))
                    Spacer(Modifier.height(6.dp))
                    SectionTitle(
                        title = "Catálogo Disponível (GitHub)",
                        subtitle = "Baixe plugins específicos por jogo sem depender de atualização do navegador."
                    )
                }

                if (catalogState.catalog.isEmpty() && !catalogState.loading) {
                    item(key = "empty_catalog") {
                        Text(
                            text = "Nenhuma extensão listada no momento. Toque em Atualizar para tentar novamente.",
                            fontSize = 12.sp,
                            color = Color(0xFF94A3B8),
                            modifier = Modifier.padding(vertical = 8.dp)
                        )
                    }
                } else {
                    items(catalogState.catalog, key = { "cat_${it.id}" }) { entry ->
                        val installedMatch = catalogState.installed.firstOrNull { it.id == entry.id }
                        val hasUpdate = installedMatch != null &&
                            ExtensionCatalogState.compareVersions(entry.version, installedMatch.version) > 0
                        val isBusy = catalogState.busyExtensionId == entry.id
                        CatalogPluginCard(
                            entry = entry,
                            isInstalled = installedMatch != null,
                            hasUpdate = hasUpdate,
                            isBusy = isBusy,
                            anyBusy = catalogState.busyExtensionId != null,
                            onInstallOrUpdate = { onInstallOrUpdatePlugin(entry) }
                        )
                    }
                }

                if (legacyExtensions.isNotEmpty()) {
                    item(key = "hdr_legacy") {
                        Spacer(Modifier.height(4.dp))
                        HorizontalDivider(color = Color(0xFF222D4A))
                        Spacer(Modifier.height(6.dp))
                        SectionTitle(
                            title = "Importadas (.xpi)",
                            subtitle = "Extensões carregadas manualmente via arquivo"
                        )
                    }
                    items(legacyExtensions, key = { "leg_${it.id}" }) { ext ->
                        LegacyExtensionCard(
                            ext = ext,
                            onToggle = { onToggleLegacyExtension(ext.id, it) },
                            onUninstall = { onUninstallLegacyExtension(ext.id) }
                        )
                    }
                }

                item(key = "import_footer") {
                    Spacer(Modifier.height(4.dp))
                    OutlinedButton(
                        onClick = onImportClick,
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Icon(
                            Icons.Default.Add,
                            contentDescription = null,
                            tint = Color(0xFF94A3B8),
                            modifier = Modifier.size(16.dp)
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = "Importar arquivo .xpi / .zip local",
                            fontSize = 12.sp,
                            color = Color(0xFFCBD5E1)
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun SectionTitle(title: String, subtitle: String) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(
            text = title,
            fontSize = 13.sp,
            fontWeight = FontWeight.Bold,
            color = Color(0xFF22D3EE)
        )
        Text(
            text = subtitle,
            fontSize = 11.5.sp,
            color = Color(0xFF94A3B8)
        )
    }
}

@Composable
private fun InstalledPluginCard(
    plugin: InstalledPlugin,
    updateEntry: CatalogExtension?,
    isBusy: Boolean,
    anyBusy: Boolean,
    onToggle: (Boolean) -> Unit,
    onUninstall: () -> Unit,
    onUpdate: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(Color(0xFF171E35))
            .border(
                1.dp,
                if (plugin.enabled) Color(0xFF6D5EFC) else Color(0xFF263050),
                RoundedCornerShape(12.dp)
            )
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = plugin.name,
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 14.sp,
                        color = Color.White
                    )
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = "v${plugin.version}",
                        fontSize = 11.sp,
                        color = Color(0xFF22D3EE)
                    )
                }
                Spacer(Modifier.height(3.dp))
                Text(
                    text = "${plugin.game} • ${plugin.matches.joinToString(", ")}",
                    fontSize = 11.sp,
                    color = Color(0xFFA78BFA)
                )
                if (plugin.description.isNotBlank()) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = plugin.description,
                        fontSize = 12.sp,
                        color = Color(0xFF94A3B8)
                    )
                }
            }

            IconButton(onClick = onUninstall, enabled = !anyBusy) {
                Icon(
                    imageVector = Icons.Default.Delete,
                    contentDescription = "Remover",
                    tint = Color(0xFFF87171)
                )
            }

            Switch(
                checked = plugin.enabled,
                onCheckedChange = onToggle,
                enabled = !anyBusy,
                colors = SwitchDefaults.colors(
                    checkedThumbColor = Color.White,
                    checkedTrackColor = Color(0xFF6D5EFC),
                    uncheckedTrackColor = Color(0xFF2D3656)
                )
            )
        }

        if (updateEntry != null) {
            Button(
                onClick = onUpdate,
                enabled = !anyBusy,
                colors = ButtonDefaults.buttonColors(
                    containerColor = Color(0xFF0E7490),
                    contentColor = Color.White
                ),
                modifier = Modifier.fillMaxWidth()
            ) {
                if (isBusy) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(16.dp),
                        strokeWidth = 2.dp,
                        color = Color.White
                    )
                    Spacer(Modifier.width(8.dp))
                    Text("Atualizando...", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                } else {
                    Icon(Icons.Default.SystemUpdateAlt, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(
                        text = "Atualizar para v${updateEntry.version}",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold
                    )
                }
            }
        }
    }
}

@Composable
private fun CatalogPluginCard(
    entry: CatalogExtension,
    isInstalled: Boolean,
    hasUpdate: Boolean,
    isBusy: Boolean,
    anyBusy: Boolean,
    onInstallOrUpdate: () -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(Color(0xFF141B30))
            .border(1.dp, Color(0xFF253052), RoundedCornerShape(12.dp))
            .padding(12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = entry.name,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 14.sp,
                    color = Color.White
                )
                Spacer(Modifier.width(6.dp))
                Text(
                    text = "v${entry.version}",
                    fontSize = 11.sp,
                    color = Color(0xFF22D3EE)
                )
            }
            Spacer(Modifier.height(3.dp))
            val meta = buildString {
                append(entry.game)
                if (entry.author.isNotBlank()) {
                    append(" • por ")
                    append(entry.author)
                }
            }
            Text(
                text = meta,
                fontSize = 11.sp,
                color = Color(0xFFA78BFA)
            )
            if (entry.description.isNotBlank()) {
                Spacer(Modifier.height(4.dp))
                Text(
                    text = entry.description,
                    fontSize = 12.sp,
                    color = Color(0xFF94A3B8)
                )
            }
        }

        Spacer(Modifier.width(10.dp))

        when {
            isBusy -> {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF1E293B))
                        .padding(horizontal = 10.dp, vertical = 8.dp)
                ) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(14.dp),
                        strokeWidth = 2.dp,
                        color = Color(0xFF22D3EE)
                    )
                    Spacer(Modifier.width(6.dp))
                    Text("Baixando", fontSize = 11.sp, color = Color.White)
                }
            }
            hasUpdate -> {
                Button(
                    onClick = onInstallOrUpdate,
                    enabled = !anyBusy,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = Color(0xFF0E7490),
                        contentColor = Color.White
                    ),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                ) {
                    Icon(Icons.Default.SystemUpdateAlt, contentDescription = null, modifier = Modifier.size(15.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Atualizar", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                }
            }
            isInstalled -> {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(Color(0xFF064E3B))
                        .padding(horizontal = 10.dp, vertical = 7.dp)
                ) {
                    Icon(
                        Icons.Default.CheckCircle,
                        contentDescription = null,
                        tint = Color(0xFFA7F3D0),
                        modifier = Modifier.size(14.dp)
                    )
                    Spacer(Modifier.width(4.dp))
                    Text("Instalada", fontSize = 11.5.sp, color = Color(0xFFA7F3D0), fontWeight = FontWeight.SemiBold)
                }
            }
            else -> {
                Button(
                    onClick = onInstallOrUpdate,
                    enabled = !anyBusy,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = Color(0xFF6D5EFC),
                        contentColor = Color.White
                    ),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                ) {
                    Icon(Icons.Default.Download, contentDescription = null, modifier = Modifier.size(15.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("Instalar", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

@Composable
private fun LegacyExtensionCard(
    ext: ExtensionItem,
    onToggle: (Boolean) -> Unit,
    onUninstall: () -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(Color(0xFF171E35))
            .border(
                1.dp,
                if (ext.enabled) Color(0xFF6D5EFC) else Color(0xFF263050),
                RoundedCornerShape(12.dp)
            )
            .padding(12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = ext.name,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 14.sp,
                    color = Color.White
                )
                Spacer(Modifier.width(6.dp))
                Text(
                    text = "v${ext.version}",
                    fontSize = 11.sp,
                    color = Color(0xFF22D3EE)
                )
            }
            if (ext.description.isNotBlank()) {
                Spacer(Modifier.height(4.dp))
                Text(
                    text = ext.description,
                    fontSize = 12.sp,
                    color = Color(0xFF94A3B8)
                )
            }
        }

        if (!ext.builtIn) {
            IconButton(onClick = onUninstall) {
                Icon(
                    imageVector = Icons.Default.Delete,
                    contentDescription = "Remover",
                    tint = Color(0xFFF87171)
                )
            }
        }

        Switch(
            checked = ext.enabled,
            onCheckedChange = onToggle,
            colors = SwitchDefaults.colors(
                checkedThumbColor = Color.White,
                checkedTrackColor = Color(0xFF6D5EFC),
                uncheckedTrackColor = Color(0xFF2D3656)
            )
        )
    }
}
