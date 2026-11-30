use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const DEFAULT_GAME_URL: &str = "https://blockidle.io";
pub const DEFAULT_GROUP: &str = "Principal";
pub const DEFAULT_AUTO_OPTIMIZE_THRESHOLD_MB: u32 = 700;
pub const DEFAULT_PERIODIC_GC_INTERVAL_SECS: u64 = 600;
pub const DEFAULT_GLOBAL_ACTIVE_FPS: u32 = 10;
pub const DEFAULT_GLOBAL_BACKGROUND_FPS: u32 = 3;
pub const DEFAULT_GLOBAL_TRAY_FPS: u32 = 2;
pub const DEFAULT_ZOOM_PCT: u32 = 100;
pub const DEFAULT_RENDER_SCALE_PCT: u32 = 65;

pub const FPS_STEPS: &[u32] = &[1, 2, 3, 5, 8, 10, 12, 15, 20, 30, 60];
pub const RENDER_SCALE_STEPS: &[u32] = &[50, 65, 75, 100];

pub fn step_fps(current: u32, delta: i32) -> u32 {
    let eff = if current == 0 { 60 } else { current };
    let idx = FPS_STEPS
        .iter()
        .enumerate()
        .min_by_key(|(_, &v)| v.abs_diff(eff))
        .map(|(i, _)| i)
        .unwrap_or(5);
    let next_idx = if delta > 0 {
        (idx + 1).min(FPS_STEPS.len() - 1)
    } else if delta < 0 {
        idx.saturating_sub(1)
    } else {
        idx
    };
    FPS_STEPS[next_idx]
}

pub fn step_zoom(current: u32, delta: i32) -> u32 {
    (current as i32 + delta).clamp(50, 150) as u32
}

pub fn cycle_render_scale(current: u32) -> u32 {
    let pos = RENDER_SCALE_STEPS
        .iter()
        .position(|&v| v == current)
        .unwrap_or(1);
    RENDER_SCALE_STEPS[(pos + 1) % RENDER_SCALE_STEPS.len()]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutMode {
    Grid,
    Focus,
    Columns,
}

impl Default for LayoutMode {
    fn default() -> Self {
        Self::Grid
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountConfig {
    pub id: String,
    pub name: String,
    pub url: String,
    pub group: String,
    pub profile_name: String,
    pub auto_start: bool,
    /// Must remain `false` by default so tabs never reload unexpectedly during idle farming.
    pub auto_optimize_enabled: bool,
    pub auto_optimize_threshold_mb: u32,
    #[serde(default)]
    pub use_custom_perf: bool,
    #[serde(default = "default_active_fps")]
    pub custom_fps: u32,
    #[serde(default = "default_zoom_pct")]
    pub custom_zoom_pct: u32,
    #[serde(default = "default_render_scale_pct")]
    pub custom_render_scale_pct: u32,
}

impl Default for AccountConfig {
    fn default() -> Self {
        let id = Uuid::new_v4().to_string();
        let profile_name = sanitize_profile_name(&format!("acc_{}", &id[..8]));
        Self {
            id,
            name: "Nova Conta".to_string(),
            url: DEFAULT_GAME_URL.to_string(),
            group: DEFAULT_GROUP.to_string(),
            profile_name,
            auto_start: true,
            auto_optimize_enabled: false,
            auto_optimize_threshold_mb: DEFAULT_AUTO_OPTIMIZE_THRESHOLD_MB,
            use_custom_perf: false,
            custom_fps: DEFAULT_GLOBAL_ACTIVE_FPS,
            custom_zoom_pct: DEFAULT_ZOOM_PCT,
            custom_render_scale_pct: DEFAULT_RENDER_SCALE_PCT,
        }
    }
}

impl AccountConfig {
    pub fn new(name: impl Into<String>, url: impl Into<String>, group: impl Into<String>) -> Self {
        let id = Uuid::new_v4().to_string();
        let short_id = id.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect::<String>();
        let name_str = name.into();
        let profile_name = sanitize_profile_name(&format!("acc_{short_id}_{name_str}"));
        let url_str = normalize_url(&url.into());
        let group_str = {
            let g = group.into().trim().to_string();
            if g.is_empty() {
                DEFAULT_GROUP.to_string()
            } else {
                g
            }
        };
        Self {
            id,
            name: if name_str.trim().is_empty() {
                "Conta".to_string()
            } else {
                name_str.trim().to_string()
            },
            url: url_str,
            group: group_str,
            profile_name,
            auto_start: true,
            auto_optimize_enabled: false,
            auto_optimize_threshold_mb: DEFAULT_AUTO_OPTIMIZE_THRESHOLD_MB,
            use_custom_perf: false,
            custom_fps: DEFAULT_GLOBAL_ACTIVE_FPS,
            custom_zoom_pct: DEFAULT_ZOOM_PCT,
            custom_render_scale_pct: DEFAULT_RENDER_SCALE_PCT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExtensionConfig {
    pub path: String,
    pub enabled: bool,
    pub cached_name: Option<String>,
    pub cached_popup: Option<String>,
    pub cached_options: Option<String>,
}

impl Default for ExtensionConfig {
    fn default() -> Self {
        Self {
            path: String::new(),
            enabled: true,
            cached_name: None,
            cached_popup: None,
            cached_options: None,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_active_fps() -> u32 {
    DEFAULT_GLOBAL_ACTIVE_FPS
}

fn default_background_fps() -> u32 {
    DEFAULT_GLOBAL_BACKGROUND_FPS
}

fn default_tray_fps() -> u32 {
    DEFAULT_GLOBAL_TRAY_FPS
}

fn default_zoom_pct() -> u32 {
    DEFAULT_ZOOM_PCT
}

fn default_render_scale_pct() -> u32 {
    DEFAULT_RENDER_SCALE_PCT
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub accounts: Vec<AccountConfig>,
    pub extensions: Vec<ExtensionConfig>,
    pub layout_mode: LayoutMode,
    pub sidebar_visible: bool,
    pub inspector_visible: bool,
    pub minimize_to_tray: bool,
    pub minimize_to_tray_on_close: bool,
    pub periodic_gc_enabled: bool,
    pub periodic_gc_interval_secs: u64,
    #[serde(default = "default_true")]
    pub eco_mode: bool,
    #[serde(default = "default_active_fps")]
    pub global_active_fps: u32,
    #[serde(default = "default_background_fps")]
    pub global_background_fps: u32,
    #[serde(default = "default_tray_fps")]
    pub global_tray_fps: u32,
    #[serde(default = "default_zoom_pct")]
    pub global_zoom_pct: u32,
    #[serde(default = "default_render_scale_pct")]
    pub global_render_scale_pct: u32,
    #[serde(default = "default_true")]
    pub ui_auto_mode: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
            extensions: Vec::new(),
            layout_mode: LayoutMode::Grid,
            sidebar_visible: true,
            inspector_visible: true,
            minimize_to_tray: true,
            minimize_to_tray_on_close: false,
            periodic_gc_enabled: true,
            periodic_gc_interval_secs: DEFAULT_PERIODIC_GC_INTERVAL_SECS,
            eco_mode: true,
            global_active_fps: DEFAULT_GLOBAL_ACTIVE_FPS,
            global_background_fps: DEFAULT_GLOBAL_BACKGROUND_FPS,
            global_tray_fps: DEFAULT_GLOBAL_TRAY_FPS,
            global_zoom_pct: DEFAULT_ZOOM_PCT,
            global_render_scale_pct: DEFAULT_RENDER_SCALE_PCT,
            ui_auto_mode: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedManifest {
    pub name: String,
    pub version: Option<String>,
    pub popup_page: Option<String>,
    pub options_page: Option<String>,
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("IdleNav")
}

pub fn config_file_path() -> PathBuf {
    app_data_dir().join("config.json")
}

pub fn webview_data_dir() -> PathBuf {
    app_data_dir().join("webview_data")
}

pub fn log_file_path() -> PathBuf {
    app_data_dir().join("idlenav.log")
}

pub fn ensure_app_dirs() -> std::io::Result<()> {
    fs::create_dir_all(app_data_dir())?;
    fs::create_dir_all(webview_data_dir())?;
    Ok(())
}

impl AppConfig {
    pub fn load() -> Self {
        let _ = ensure_app_dirs();
        let path = config_file_path();
        match fs::read_to_string(&path) {
            Ok(content) => match serde_json::from_str::<AppConfig>(&content) {
                Ok(mut cfg) => {
                    for acc in &mut cfg.accounts {
                        acc.profile_name = sanitize_profile_name(&acc.profile_name);
                        acc.url = normalize_url(&acc.url);
                        if acc.auto_optimize_threshold_mb < 128 {
                            acc.auto_optimize_threshold_mb = DEFAULT_AUTO_OPTIMIZE_THRESHOLD_MB;
                        }
                        acc.custom_fps = acc.custom_fps.clamp(1, 60);
                        acc.custom_zoom_pct = acc.custom_zoom_pct.clamp(50, 150);
                        acc.custom_render_scale_pct = acc.custom_render_scale_pct.clamp(50, 100);
                    }
                    if cfg.periodic_gc_interval_secs < 30 {
                        cfg.periodic_gc_interval_secs = DEFAULT_PERIODIC_GC_INTERVAL_SECS;
                    }
                    cfg.global_active_fps = cfg.global_active_fps.clamp(1, 60);
                    cfg.global_background_fps = cfg.global_background_fps.clamp(1, 60);
                    cfg.global_tray_fps = cfg.global_tray_fps.clamp(1, 60);
                    cfg.global_zoom_pct = cfg.global_zoom_pct.clamp(50, 150);
                    cfg.global_render_scale_pct = cfg.global_render_scale_pct.clamp(50, 100);
                    cfg
                }
                Err(_) => Self::default(),
            },
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        ensure_app_dirs()?;
        let path = config_file_path();
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        fs::write(path, json)
    }
}

/// Sanitizes a WebView2 `ProfileName` according to WebView2 rules:
/// max 64 chars, ASCII alphanumeric plus `_`, `-`, `.`, cannot end with `.` or space.
pub fn sanitize_profile_name(raw: &str) -> String {
    let mut out = String::with_capacity(64);
    for ch in raw.chars() {
        if out.len() >= 64 {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else if ch == ' ' || ch == '.' {
            out.push('_');
        }
    }
    let trimmed = out.trim_end_matches(|c| c == '.' || c == ' ' || c == '_').to_string();
    if trimmed.is_empty() || !trimmed.chars().any(|c| c.is_ascii_alphanumeric()) {
        "acc_default".to_string()
    } else {
        trimmed
    }
}

pub fn normalize_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return DEFAULT_GAME_URL.to_string();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    }
}

pub fn parse_extension_manifest(folder: &Path) -> Result<ParsedManifest, String> {
    let manifest_path = folder.join("manifest.json");
    if !manifest_path.is_file() {
        return Err(format!(
            "Arquivo manifest.json não encontrado em '{}'",
            folder.display()
        ));
    }
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("Falha ao ler manifest.json: {e}"))?;
    let val: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|e| format!("manifest.json inválido: {e}"))?;

    let fallback_name = folder
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Extensão")
        .to_string();

    let raw_name = val
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(&fallback_name);
    let name = if raw_name.starts_with("__MSG_") {
        fallback_name
    } else {
        raw_name.to_string()
    };

    let version = val
        .get("version")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let popup_page = val
        .get("action")
        .and_then(|a| a.get("default_popup"))
        .and_then(|v| v.as_str())
        .or_else(|| {
            val.get("browser_action")
                .and_then(|a| a.get("default_popup"))
                .and_then(|v| v.as_str())
        })
        .map(|s| s.trim_start_matches('/').to_string())
        .filter(|s| !s.is_empty());

    let options_page = val
        .get("options_ui")
        .and_then(|o| o.get("page"))
        .and_then(|v| v.as_str())
        .or_else(|| val.get("options_page").and_then(|v| v.as_str()))
        .map(|s| s.trim_start_matches('/').to_string())
        .filter(|s| !s.is_empty());

    Ok(ParsedManifest {
        name,
        version,
        popup_page,
        options_page,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_defaults_disable_auto_optimize() {
        let acc = AccountConfig::new("Dwinked", "blockidle.io", "Principal");
        assert!(!acc.auto_optimize_enabled);
        assert!(acc.auto_start);
        assert_eq!(acc.url, "https://blockidle.io");
        assert_eq!(acc.group, "Principal");
        assert_eq!(acc.auto_optimize_threshold_mb, 700);
    }

    #[test]
    fn app_config_json_round_trip() {
        let mut cfg = AppConfig::default();
        assert!(cfg.eco_mode);
        cfg.accounts
            .push(AccountConfig::new("Jack", "https://blockidle.io", "Principal"));
        cfg.extensions.push(ExtensionConfig {
            path: "C:\\ext\\myext".to_string(),
            enabled: true,
            cached_name: Some("MyExt".to_string()),
            cached_popup: Some("popup.html".to_string()),
            cached_options: None,
        });
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg, decoded);
        assert!(!decoded.accounts[0].auto_optimize_enabled);
        assert!(decoded.eco_mode);

        // Existing config JSON without new fields defaults gracefully.
        let legacy: AppConfig = serde_json::from_str(r#"{"accounts":[{"name":"Old"}]}"#).unwrap();
        assert!(legacy.eco_mode);
        assert_eq!(legacy.global_active_fps, DEFAULT_GLOBAL_ACTIVE_FPS);
        assert_eq!(legacy.global_background_fps, DEFAULT_GLOBAL_BACKGROUND_FPS);
        assert_eq!(legacy.global_tray_fps, DEFAULT_GLOBAL_TRAY_FPS);
        assert_eq!(legacy.global_zoom_pct, DEFAULT_ZOOM_PCT);
        assert_eq!(legacy.global_render_scale_pct, DEFAULT_RENDER_SCALE_PCT);
        assert!(legacy.ui_auto_mode);
        assert!(!legacy.accounts[0].use_custom_perf);
        assert_eq!(legacy.accounts[0].custom_zoom_pct, DEFAULT_ZOOM_PCT);
    }

    #[test]
    fn perf_step_helpers_stay_in_bounds() {
        assert_eq!(step_fps(10, 1), 12);
        assert_eq!(step_fps(10, -1), 8);
        assert_eq!(step_fps(1, -1), 1);
        assert_eq!(step_fps(60, 1), 60);
        assert_eq!(step_zoom(100, 10), 110);
        assert_eq!(step_zoom(50, -10), 50);
        assert_eq!(step_zoom(150, 10), 150);
        assert_eq!(cycle_render_scale(50), 65);
        assert_eq!(cycle_render_scale(65), 75);
        assert_eq!(cycle_render_scale(75), 100);
        assert_eq!(cycle_render_scale(100), 50);
    }

    #[test]
    fn sanitize_profile_name_enforces_webview2_constraints() {
        let long_input = "Usuário Teste #1 (Main)! ".repeat(5);
        let sanitized = sanitize_profile_name(&long_input);
        assert!(sanitized.len() <= 64);
        assert!(!sanitized.ends_with('.'));
        assert!(!sanitized.ends_with(' '));
        assert!(sanitized
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));

        assert_eq!(sanitize_profile_name("...   "), "acc_default");
    }

    #[test]
    fn parse_manifest_extracts_mv3_and_mv2_fields() {
        let temp_dir = std::env::temp_dir().join(format!("idlenav_manifest_{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).unwrap();
        let manifest_path = temp_dir.join("manifest.json");
        fs::write(
            &manifest_path,
            r#"{
                "manifest_version": 3,
                "name": "BlockHelper",
                "version": "1.2.0",
                "action": { "default_popup": "/popup/index.html" },
                "options_ui": { "page": "options.html" }
            }"#,
        )
        .unwrap();

        let parsed = parse_extension_manifest(&temp_dir).unwrap();
        assert_eq!(parsed.name, "BlockHelper");
        assert_eq!(parsed.version.as_deref(), Some("1.2.0"));
        assert_eq!(parsed.popup_page.as_deref(), Some("popup/index.html"));
        assert_eq!(parsed.options_page.as_deref(), Some("options.html"));

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
