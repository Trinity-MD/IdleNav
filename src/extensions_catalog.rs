use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::config::{app_data_dir, ensure_app_dirs, ExtensionConfig};

pub const WM_APP_CATALOG_EVENT: u32 = WM_APP + 105;

pub const EXTENSIONS_BASE_URL: &str =
    "https://raw.githubusercontent.com/Trinity-MD/IdleNav/main/extensions/";
pub const CATALOG_URL: &str =
    "https://raw.githubusercontent.com/Trinity-MD/IdleNav/main/extensions/catalog.json";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const PANEL_EMPTY_HTML: &str = r#"<!DOCTYPE html>
<html lang="pt-BR">
<head>
  <meta charset="utf-8" />
  <title>IdleNav - Painel de Extensões</title>
  <style>
    html, body {
      margin: 0; padding: 0; width: 100%; height: 100%;
      background: #12151E; color: #E2E8F0;
      font-family: "Segoe UI", system-ui, sans-serif;
      display: flex; align-items: center; justify-content: center;
    }
    .box {
      max-width: 280px; padding: 18px; border-radius: 10px;
      background: #191D2A; border: 1px solid #262D42; text-align: center;
    }
    h3 { margin: 0 0 8px 0; font-size: 14px; color: #38BDF8; }
    p { margin: 0; font-size: 12px; color: #94A3B8; line-height: 1.45; }
  </style>
</head>
<body>
  <div class="box">
    <h3>Painel sem extensão ativa</h3>
    <p>Abra o Inspetor &rarr; <b>Extensões</b> e instale ou ative um plugin pelo <b>Catálogo GitHub</b>.</p>
  </div>
</body>
</html>"#;

fn default_game() -> String {
    "Geral".to_string()
}

fn default_run_at() -> String {
    "document_start".to_string()
}

fn default_world() -> String {
    "MAIN".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogExtension {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default = "default_game")]
    pub game: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub matches: Vec<String>,
    #[serde(rename = "runAt", default = "default_run_at")]
    pub run_at: String,
    #[serde(default = "default_world")]
    pub world: String,
    #[serde(default)]
    pub scripts: Vec<String>,
    #[serde(rename = "desktopPanel", default)]
    pub desktop_panel: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledCatalogPlugin {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default = "default_game")]
    pub game: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub matches: Vec<String>,
    #[serde(default = "default_run_at")]
    pub run_at: String,
    #[serde(default = "default_world")]
    pub world: String,
    pub enabled: bool,
    pub folder_path: String,
    #[serde(default)]
    pub has_desktop_panel: bool,
    #[serde(default)]
    pub installed_at: i64,
}

#[derive(Debug, Clone, Default)]
pub struct CatalogUiState {
    pub loading: bool,
    pub busy_id: Option<String>,
    pub catalog: Vec<CatalogExtension>,
    pub installed: Vec<InstalledCatalogPlugin>,
    pub status_message: Option<String>,
    pub last_error: Option<String>,
}

impl CatalogUiState {
    pub fn installed_by_id(&self, id: &str) -> Option<&InstalledCatalogPlugin> {
        self.installed.iter().find(|p| p.id == id)
    }

    pub fn available_update_for(&self, id: &str) -> Option<&CatalogExtension> {
        let local = self.installed_by_id(id)?;
        let remote = self.catalog.iter().find(|c| c.id == id)?;
        if compare_versions(&remote.version, &local.version).is_gt() {
            Some(remote)
        } else {
            None
        }
    }

    pub fn updates_available_count(&self) -> usize {
        self.installed
            .iter()
            .filter(|p| self.available_update_for(&p.id).is_some())
            .count()
    }
}

#[derive(Debug)]
pub enum CatalogEvent {
    CatalogLoaded(Result<Vec<CatalogExtension>, String>),
    PluginInstalled {
        plugin_id: String,
        is_update: bool,
        result: Result<InstalledCatalogPlugin, String>,
    },
}

#[derive(Debug, Deserialize)]
struct CatalogRoot {
    #[serde(default)]
    extensions: Vec<CatalogExtension>,
}

pub fn plugins_root_dir() -> PathBuf {
    app_data_dir().join("plugins")
}

fn registry_file_path() -> PathBuf {
    plugins_root_dir().join("registry.json")
}

fn catalog_cache_path() -> PathBuf {
    plugins_root_dir().join("catalog_cache.json")
}

pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    fn parse_parts(v: &str) -> Vec<u64> {
        v.trim()
            .trim_start_matches('v')
            .split(['.', '-', '+'])
            .filter_map(|p| {
                let digits: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
                if digits.is_empty() {
                    None
                } else {
                    digits.parse::<u64>().ok()
                }
            })
            .collect()
    }
    let pa = parse_parts(a);
    let pb = parse_parts(b);
    let max_len = pa.len().max(pb.len());
    for i in 0..max_len {
        let va = *pa.get(i).unwrap_or(&0);
        let vb = *pb.get(i).unwrap_or(&0);
        match va.cmp(&vb) {
            std::cmp::Ordering::Equal => continue,
            ord => return ord,
        }
    }
    std::cmp::Ordering::Equal
}

pub fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
}

pub fn parse_catalog_json(raw: &str) -> Result<Vec<CatalogExtension>, String> {
    let root: CatalogRoot =
        serde_json::from_str(raw).map_err(|e| format!("JSON do catálogo inválido: {e}"))?;
    Ok(root
        .extensions
        .into_iter()
        .filter(|e| is_safe_id(&e.id) && !e.matches.is_empty() && !e.scripts.is_empty())
        .collect())
}

pub fn load_registry() -> Vec<InstalledCatalogPlugin> {
    let path = registry_file_path();
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(list) = serde_json::from_str::<Vec<InstalledCatalogPlugin>>(&raw) else {
        return Vec::new();
    };
    list.into_iter()
        .filter(|p| is_safe_id(&p.id) && Path::new(&p.folder_path).join("manifest.json").is_file())
        .collect()
}

pub fn save_registry(list: &[InstalledCatalogPlugin]) -> std::io::Result<()> {
    ensure_app_dirs()?;
    fs::create_dir_all(plugins_root_dir())?;
    let raw = serde_json::to_string_pretty(list)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    fs::write(registry_file_path(), raw)
}

pub fn load_catalog_cache() -> Vec<CatalogExtension> {
    let Ok(raw) = fs::read_to_string(catalog_cache_path()) else {
        return Vec::new();
    };
    parse_catalog_json(&raw).unwrap_or_default()
}

fn save_catalog_cache(raw: &str) {
    let _ = ensure_app_dirs();
    if fs::create_dir_all(plugins_root_dir()).is_ok() {
        let _ = fs::write(catalog_cache_path(), raw);
    }
}

fn resolve_script_url(raw_ref: &str) -> Result<String, String> {
    let trimmed = raw_ref.trim();
    if trimmed.is_empty() || trimmed.contains("..") {
        return Err("Caminho de arquivo inválido no catálogo.".to_string());
    }
    if trimmed.starts_with("https://") {
        if !trimmed.starts_with("https://raw.githubusercontent.com/Trinity-MD/IdleNav/") {
            return Err("URL de extensão fora do repositório oficial.".to_string());
        }
        Ok(trimmed.to_string())
    } else if trimmed.starts_with("http://") || trimmed.starts_with('/') || trimmed.starts_with('\\') {
        Err("Protocolo ou caminho de script inválido.".to_string())
    } else {
        Ok(format!("{EXTENSIONS_BASE_URL}{trimmed}"))
    }
}

fn http_get_text(url: &str) -> Result<String, String> {
    let ts = chrono::Utc::now().timestamp_millis();
    let full_url = if url.contains('?') {
        format!("{url}&t={ts}")
    } else {
        format!("{url}?t={ts}")
    };

    let output = Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-fsSL",
            "--max-time",
            "15",
            "-H",
            "Cache-Control: no-cache",
            "-A",
            "IdleNav-Desktop",
            &full_url,
        ])
        .output()
        .map_err(|e| format!("Falha ao executar curl.exe: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Falha HTTP ao baixar ({})", output.status)
        } else {
            stderr
        });
    }

    String::from_utf8(output.stdout).map_err(|e| format!("Resposta UTF-8 inválida: {e}"))
}

pub fn build_chromium_manifest_json(
    entry: &CatalogExtension,
    js_filenames: &[String],
) -> Result<String, String> {
    let run_at = match entry.run_at.as_str() {
        "document_start" | "document_end" | "document_idle" => entry.run_at.as_str(),
        _ => "document_start",
    };
    let world = if entry.world.eq_ignore_ascii_case("ISOLATED") {
        "ISOLATED"
    } else {
        "MAIN"
    };
    let manifest = serde_json::json!({
        "manifest_version": 3,
        "name": entry.name,
        "version": entry.version,
        "description": entry.description,
        "content_scripts": [
            {
                "matches": entry.matches,
                "js": js_filenames,
                "run_at": run_at,
                "world": world
            }
        ]
    });
    serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Falha ao serializar manifest.json: {e}"))
}

fn safe_js_filename(raw_ref: &str, index: usize, used: &mut HashSet<String>) -> String {
    let raw_name = raw_ref
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("script.js")
        .split('?')
        .next()
        .unwrap_or("script.js");
    let clean: String = raw_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
        .collect();
    let base = if clean.is_empty() || !clean.ends_with(".js") {
        format!("script_{index}.js")
    } else {
        clean
    };
    if used.insert(base.clone()) {
        base
    } else {
        let alt = format!("{index}_{base}");
        used.insert(alt.clone());
        alt
    }
}

pub fn install_or_update_sync(
    entry: &CatalogExtension,
    preserve_enabled: bool,
) -> Result<InstalledCatalogPlugin, String> {
    if !is_safe_id(&entry.id) || entry.scripts.is_empty() || entry.matches.is_empty() {
        return Err(format!(
            "Extensão '{}' possui metadados inválidos no catálogo.",
            entry.name
        ));
    }

    ensure_app_dirs().map_err(|e| format!("Falha ao preparar pasta AppData: {e}"))?;
    let root = plugins_root_dir();
    fs::create_dir_all(&root).map_err(|e| format!("Falha ao criar pasta plugins: {e}"))?;

    let tmp_dir = root.join(format!("{}__tmp", entry.id));
    let final_dir = root.join(&entry.id);
    if tmp_dir.exists() {
        let _ = fs::remove_dir_all(&tmp_dir);
    }
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("Falha ao criar pasta temporária: {e}"))?;

    let mut used_names = HashSet::new();
    let mut downloaded_js = Vec::new();
    for (idx, raw_ref) in entry.scripts.iter().enumerate() {
        let url = resolve_script_url(raw_ref)?;
        let content = http_get_text(&url)?;
        if content.trim().is_empty() {
            let _ = fs::remove_dir_all(&tmp_dir);
            return Err(format!("Script #{idx} veio vazio do GitHub."));
        }
        let fname = safe_js_filename(raw_ref, idx, &mut used_names);
        if let Err(e) = fs::write(tmp_dir.join(&fname), content.as_bytes()) {
            let _ = fs::remove_dir_all(&tmp_dir);
            return Err(format!("Falha ao salvar {fname}: {e}"));
        }
        downloaded_js.push(fname);
    }

    let mut has_desktop_panel = false;
    if let Some(panel_ref) = &entry.desktop_panel {
        if !panel_ref.trim().is_empty() {
            let url = resolve_script_url(panel_ref)?;
            let panel_html = http_get_text(&url)?;
            if !panel_html.trim().is_empty() {
                fs::write(tmp_dir.join("panel.html"), panel_html.as_bytes()).map_err(|e| {
                    let _ = fs::remove_dir_all(&tmp_dir);
                    format!("Falha ao salvar panel.html: {e}")
                })?;
                has_desktop_panel = true;
            }
        }
    }

    let manifest_raw = build_chromium_manifest_json(entry, &downloaded_js)?;
    if let Err(e) = fs::write(tmp_dir.join("manifest.json"), manifest_raw.as_bytes()) {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(format!("Falha ao gravar manifest.json: {e}"));
    }

    if final_dir.exists() {
        fs::remove_dir_all(&final_dir).map_err(|e| {
            let _ = fs::remove_dir_all(&tmp_dir);
            format!("Falha ao substituir versão anterior: {e}")
        })?;
    }
    fs::rename(&tmp_dir, &final_dir).map_err(|e| {
        let _ = fs::remove_dir_all(&tmp_dir);
        format!("Falha ao mover plugin instalado: {e}")
    })?;

    Ok(InstalledCatalogPlugin {
        id: entry.id.clone(),
        name: entry.name.clone(),
        version: entry.version.clone(),
        game: entry.game.clone(),
        author: entry.author.clone(),
        description: entry.description.clone(),
        matches: entry.matches.clone(),
        run_at: entry.run_at.clone(),
        world: entry.world.clone(),
        enabled: preserve_enabled,
        folder_path: final_dir.to_string_lossy().into_owned(),
        has_desktop_panel,
        installed_at: chrono::Utc::now().timestamp(),
    })
}

pub fn sync_desktop_panel_from_installed(installed: &[InstalledCatalogPlugin]) {
    let _ = ensure_app_dirs();
    let panel_dir = app_data_dir().join("panel");
    if fs::create_dir_all(&panel_dir).is_err() {
        return;
    }

    if let Some(active_plugin) = installed
        .iter()
        .find(|p| p.enabled && p.has_desktop_panel && Path::new(&p.folder_path).join("panel.html").is_file())
    {
        let src_dir = Path::new(&active_plugin.folder_path);
        if let Ok(bytes) = fs::read(src_dir.join("panel.html")) {
            let _ = fs::write(panel_dir.join("panel.html"), bytes);
        }
        let fallback_src = src_dir.join("catalog_fallback.js");
        if fallback_src.is_file() {
            if let Ok(bytes) = fs::read(fallback_src) {
                let _ = fs::write(panel_dir.join("catalog_fallback.js"), bytes);
            }
        }
    } else {
        let _ = fs::write(panel_dir.join("panel.html"), PANEL_EMPTY_HTML);
    }
}

pub fn sync_catalog_plugins_into_config(
    installed: &[InstalledCatalogPlugin],
    configured: &mut Vec<ExtensionConfig>,
) {
    let plugins_dir_norm = plugins_root_dir()
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();

    // Keep user's manual unpacked extensions (outside app_data\plugins),
    // and rebuild catalog entries cleanly from active registry.
    configured.retain(|ext| {
        let norm = ext.path.replace('/', "\\").to_ascii_lowercase();
        !norm.starts_with(&plugins_dir_norm)
    });

    for p in installed {
        if p.enabled && Path::new(&p.folder_path).join("manifest.json").is_file() {
            configured.push(ExtensionConfig {
                path: p.folder_path.clone(),
                enabled: true,
                cached_name: Some(p.name.clone()),
                cached_popup: None,
                cached_options: None,
            });
        }
    }
}

pub fn is_catalog_managed_path(path: &str) -> bool {
    let plugins_dir_norm = plugins_root_dir()
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();
    let norm = path.replace('/', "\\").to_ascii_lowercase();
    norm.starts_with(&plugins_dir_norm)
}

pub fn spawn_refresh_catalog(hwnd: HWND, tx: mpsc::Sender<CatalogEvent>) {
    let hwnd_raw = hwnd.0 as usize;
    std::thread::spawn(move || {
        let result = http_get_text(CATALOG_URL).and_then(|raw| {
            let parsed = parse_catalog_json(&raw)?;
            save_catalog_cache(&raw);
            Ok(parsed)
        });
        let _ = tx.send(CatalogEvent::CatalogLoaded(result));
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd_raw as *mut _)),
                WM_APP_CATALOG_EVENT,
                WPARAM(0),
                LPARAM(0),
            );
        }
    });
}

pub fn spawn_install_or_update(
    hwnd: HWND,
    tx: mpsc::Sender<CatalogEvent>,
    entry: CatalogExtension,
    is_update: bool,
    preserve_enabled: bool,
) {
    let hwnd_raw = hwnd.0 as usize;
    std::thread::spawn(move || {
        let plugin_id = entry.id.clone();
        let result = install_or_update_sync(&entry, preserve_enabled);
        let _ = tx.send(CatalogEvent::PluginInstalled {
            plugin_id,
            is_update,
            result,
        });
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd_raw as *mut _)),
                WM_APP_CATALOG_EVENT,
                WPARAM(0),
                LPARAM(0),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_correctly() {
        assert_eq!(compare_versions("2.2.0", "2.1.3"), std::cmp::Ordering::Greater);
        assert_eq!(compare_versions("v2.1.3", "2.1.3"), std::cmp::Ordering::Equal);
        assert_eq!(compare_versions("2.1.2", "2.1.10"), std::cmp::Ordering::Less);
        assert_eq!(compare_versions("2.2", "2.2.0"), std::cmp::Ordering::Equal);
    }

    #[test]
    fn parses_catalog_and_generates_mv3_manifest() {
        let json = r#"{
            "schemaVersion": 1,
            "extensions": [
                {
                    "id": "blockidle-metrics-craft",
                    "name": "BlockIdle - Métricas & Craft",
                    "version": "2.1.3",
                    "game": "BlockIdle",
                    "author": "Trinity DS",
                    "description": "Painel e métricas",
                    "matches": ["https://blockidle.io/*"],
                    "runAt": "document_start",
                    "world": "MAIN",
                    "scripts": ["blockidle-estado-extensao/v2/catalog_fallback.js", "blockidle-estado-extensao/v2/content.js"],
                    "desktopPanel": "blockidle-estado-extensao/v2/panel.html"
                }
            ]
        }"#;
        let list = parse_catalog_json(json).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(
            list[0].desktop_panel.as_deref(),
            Some("blockidle-estado-extensao/v2/panel.html")
        );

        let manifest_raw = build_chromium_manifest_json(
            &list[0],
            &["catalog_fallback.js".to_string(), "content.js".to_string()],
        )
        .unwrap();
        let val: serde_json::Value = serde_json::from_str(&manifest_raw).unwrap();
        assert_eq!(val["manifest_version"], 3);
        assert_eq!(val["version"], "2.1.3");
        assert_eq!(val["content_scripts"][0]["world"], "MAIN");
        assert_eq!(val["content_scripts"][0]["js"][0], "catalog_fallback.js");
    }
}
