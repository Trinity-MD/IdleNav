use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const DEFAULT_GAME_URL: &str = "https://blockidle.io";
pub const DEFAULT_GROUP: &str = "Principal";
pub const DEFAULT_AUTO_OPTIMIZE_THRESHOLD_MB: u32 = 700;
pub const DEFAULT_PERIODIC_GC_INTERVAL_SECS: u64 = 600;
pub const DEFAULT_GLOBAL_ACTIVE_FPS: u32 = 10;
pub const DEFAULT_GLOBAL_BACKGROUND_FPS: u32 = 2;
pub const DEFAULT_GLOBAL_TRAY_FPS: u32 = 1;
pub const DEFAULT_ZOOM_PCT: u32 = 100;
pub const DEFAULT_STATIC_FRAME_SECS: u32 = 5;

pub const FPS_STEPS: &[u32] = &[1, 2, 3, 5, 8, 10, 12, 15, 20, 30, 60];
pub const STATIC_FRAME_STEPS: &[u32] = &[0, 2, 5, 10, 30];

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

pub fn cycle_static_frame_secs(current: u32) -> u32 {
    let pos = STATIC_FRAME_STEPS
        .iter()
        .position(|&v| v == current)
        .unwrap_or(0);
    STATIC_FRAME_STEPS[(pos + 1) % STATIC_FRAME_STEPS.len()]
}

pub fn format_static_frame(secs: u32) -> String {
    if secs == 0 {
        "OFF".to_string()
    } else {
        format!("{secs}s")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerformanceProfile {
    UltraEco,
    IdleFarm,
    Balanced,
    Fluid,
    Custom,
}

impl Default for PerformanceProfile {
    fn default() -> Self {
        Self::IdleFarm
    }
}

impl PerformanceProfile {
    pub fn label(self) -> &'static str {
        match self {
            Self::UltraEco => "Ultra Eco",
            Self::IdleFarm => "Idle Farm",
            Self::Balanced => "Equilibrado",
            Self::Fluid => "Fluido",
            Self::Custom => "Personalizado",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderQuality {
    Native,
    P1080,
    P720,
    P480,
    P360,
    P240,
    P144,
}

impl Default for RenderQuality {
    fn default() -> Self {
        Self::P360
    }
}

impl RenderQuality {
    const ORDER: [Self; 7] = [
        Self::P144,
        Self::P240,
        Self::P360,
        Self::P480,
        Self::P720,
        Self::P1080,
        Self::Native,
    ];

    pub fn target_height(self) -> u32 {
        match self {
            Self::Native => 0,
            Self::P1080 => 1080,
            Self::P720 => 720,
            Self::P480 => 480,
            Self::P360 => 360,
            Self::P240 => 240,
            Self::P144 => 144,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Native => "Nativo",
            Self::P1080 => "1080p",
            Self::P720 => "720p",
            Self::P480 => "480p",
            Self::P360 => "360p",
            Self::P240 => "240p",
            Self::P144 => "144p",
        }
    }

    pub fn step(self, delta: i32) -> Self {
        let idx = Self::ORDER.iter().position(|&q| q == self).unwrap_or(2);
        let next = if delta > 0 {
            (idx + 1).min(Self::ORDER.len() - 1)
        } else if delta < 0 {
            idx.saturating_sub(1)
        } else {
            idx
        };
        Self::ORDER[next]
    }

    pub fn cycle_next(self) -> Self {
        let idx = Self::ORDER.iter().position(|&q| q == self).unwrap_or(2);
        Self::ORDER[(idx + 1) % Self::ORDER.len()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StaticFrameScope {
    BackgroundOnly,
    AllWindows,
}

impl Default for StaticFrameScope {
    fn default() -> Self {
        Self::BackgroundOnly
    }
}

impl StaticFrameScope {
    pub fn label(self) -> &'static str {
        match self {
            Self::BackgroundOnly => "Só fundo",
            Self::AllWindows => "Todas (AFK)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineConfig {
    pub low_gpu_cache: bool,
    pub eco_webgl_context: bool,
    pub optimize_v8_memory: bool,
    pub disable_engine_audio: bool,
    #[serde(default = "default_true")]
    pub disable_edge_ooui_features: bool,
    #[serde(default = "default_true")]
    pub disable_gpu_msaa: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            low_gpu_cache: true,
            eco_webgl_context: true,
            optimize_v8_memory: true,
            disable_engine_audio: false,
            disable_edge_ooui_features: true,
            disable_gpu_msaa: true,
        }
    }
}

impl EngineConfig {
    pub fn build_browser_args(&self) -> String {
        let mut features =
            "CalculateNativeWinOcclusion,BackForwardCache,Translate,MediaRouter".to_string();
        if self.disable_edge_ooui_features {
            features.push_str(",msWebOOUI,msPdfOOUI,msSmartScreenProtection");
        }
        let features_flag = format!("--disable-features={features}");
        let mut args = vec![
            "--disable-background-timer-throttling".to_string(),
            "--disable-renderer-backgrounding".to_string(),
            "--disable-backgrounding-occluded-windows".to_string(),
            features_flag,
            "--autoplay-policy=no-user-gesture-required".to_string(),
        ];
        if self.low_gpu_cache {
            args.push("--disk-cache-size=33554432".to_string());
            args.push("--media-cache-size=16777216".to_string());
            args.push("--gpu-program-cache-size-kb=16384".to_string());
        }
        if self.optimize_v8_memory {
            args.push("--js-flags=\"--optimize-for-size\"".to_string());
        }
        if self.disable_engine_audio {
            args.push("--mute-audio".to_string());
        }
        if self.disable_gpu_msaa {
            args.push("--gpu-rasterization-msaa-sample-count=0".to_string());
            args.push("--disable-canvas-aa".to_string());
            args.push("--disable-2d-canvas-clip-aa".to_string());
        }
        args.join(" ")
    }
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
    pub custom_perf_enabled: bool,
    #[serde(default)]
    pub custom_fps: Option<u32>,
    #[serde(default)]
    pub custom_zoom_pct: Option<u32>,
    #[serde(default)]
    pub custom_render_quality: Option<RenderQuality>,
    #[serde(default)]
    pub custom_static_frame_secs: Option<u32>,
    #[serde(default)]
    pub custom_muted: Option<bool>,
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
            custom_perf_enabled: false,
            custom_fps: None,
            custom_zoom_pct: None,
            custom_render_quality: None,
            custom_static_frame_secs: None,
            custom_muted: None,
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
            custom_perf_enabled: false,
            custom_fps: None,
            custom_zoom_pct: None,
            custom_render_quality: None,
            custom_static_frame_secs: None,
            custom_muted: None,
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

fn default_static_frame_secs() -> u32 {
    DEFAULT_STATIC_FRAME_SECS
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedAccountPerf {
    pub account_id: String,
    pub custom_perf_enabled: bool,
    pub custom_fps: Option<u32>,
    pub custom_zoom_pct: Option<u32>,
    pub custom_render_quality: Option<RenderQuality>,
    pub custom_static_frame_secs: Option<u32>,
    pub custom_muted: Option<bool>,
}

impl Default for SavedAccountPerf {
    fn default() -> Self {
        Self {
            account_id: String::new(),
            custom_perf_enabled: false,
            custom_fps: None,
            custom_zoom_pct: None,
            custom_render_quality: None,
            custom_static_frame_secs: None,
            custom_muted: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedPerfProfile {
    pub name: String,
    pub eco_mode: bool,
    pub global_active_fps: u32,
    pub global_background_fps: u32,
    pub global_tray_fps: u32,
    pub global_zoom_pct: u32,
    pub global_render_quality: RenderQuality,
    pub global_static_frame_secs: u32,
    pub global_static_scope: StaticFrameScope,
    pub global_muted: bool,
    pub static_sleep_hud: bool,
    pub auto_trim_ram_enabled: bool,
    pub engine: EngineConfig,
    pub accounts: Vec<SavedAccountPerf>,
}

impl Default for SavedPerfProfile {
    fn default() -> Self {
        Self {
            name: "Meu Perfil".to_string(),
            eco_mode: true,
            global_active_fps: DEFAULT_GLOBAL_ACTIVE_FPS,
            global_background_fps: DEFAULT_GLOBAL_BACKGROUND_FPS,
            global_tray_fps: DEFAULT_GLOBAL_TRAY_FPS,
            global_zoom_pct: DEFAULT_ZOOM_PCT,
            global_render_quality: RenderQuality::P360,
            global_static_frame_secs: DEFAULT_STATIC_FRAME_SECS,
            global_static_scope: StaticFrameScope::BackgroundOnly,
            global_muted: true,
            static_sleep_hud: true,
            auto_trim_ram_enabled: false,
            engine: EngineConfig::default(),
            accounts: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub accounts: Vec<AccountConfig>,
    pub extensions: Vec<ExtensionConfig>,
    pub layout_mode: LayoutMode,
    pub sidebar_visible: bool,
    pub inspector_visible: bool,
    #[serde(default = "default_true")]
    pub game_panel_visible: bool,
    pub minimize_to_tray: bool,
    pub minimize_to_tray_on_close: bool,
    pub periodic_gc_enabled: bool,
    pub periodic_gc_interval_secs: u64,
    #[serde(default)]
    pub perf_profile: PerformanceProfile,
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
    #[serde(default)]
    pub global_render_quality: RenderQuality,
    #[serde(default = "default_static_frame_secs")]
    pub global_static_frame_secs: u32,
    #[serde(default)]
    pub global_static_scope: StaticFrameScope,
    #[serde(default = "default_true")]
    pub global_muted: bool,
    #[serde(default = "default_true")]
    pub static_sleep_hud: bool,
    #[serde(default)]
    pub auto_trim_ram_enabled: bool,
    #[serde(default = "default_true")]
    pub ui_auto_mode: bool,
    #[serde(default)]
    pub engine: EngineConfig,
    #[serde(default)]
    pub saved_profile: Option<SavedPerfProfile>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
            extensions: Vec::new(),
            layout_mode: LayoutMode::Grid,
            sidebar_visible: true,
            inspector_visible: true,
            game_panel_visible: true,
            minimize_to_tray: true,
            minimize_to_tray_on_close: false,
            periodic_gc_enabled: true,
            periodic_gc_interval_secs: DEFAULT_PERIODIC_GC_INTERVAL_SECS,
            perf_profile: PerformanceProfile::IdleFarm,
            eco_mode: true,
            global_active_fps: DEFAULT_GLOBAL_ACTIVE_FPS,
            global_background_fps: DEFAULT_GLOBAL_BACKGROUND_FPS,
            global_tray_fps: DEFAULT_GLOBAL_TRAY_FPS,
            global_zoom_pct: DEFAULT_ZOOM_PCT,
            global_render_quality: RenderQuality::P360,
            global_static_frame_secs: DEFAULT_STATIC_FRAME_SECS,
            global_static_scope: StaticFrameScope::BackgroundOnly,
            global_muted: true,
            static_sleep_hud: true,
            auto_trim_ram_enabled: false,
            ui_auto_mode: true,
            engine: EngineConfig::default(),
            saved_profile: None,
        }
    }
}

impl AppConfig {
    pub fn save_current_as_profile(&mut self, accounts: &[AccountConfig]) {
        let acc_snapshots = accounts
            .iter()
            .map(|a| SavedAccountPerf {
                account_id: a.id.clone(),
                custom_perf_enabled: a.custom_perf_enabled,
                custom_fps: a.custom_fps,
                custom_zoom_pct: a.custom_zoom_pct,
                custom_render_quality: a.custom_render_quality,
                custom_static_frame_secs: a.custom_static_frame_secs,
                custom_muted: a.custom_muted,
            })
            .collect();
        self.saved_profile = Some(SavedPerfProfile {
            name: "Meu Perfil".to_string(),
            eco_mode: self.eco_mode,
            global_active_fps: self.global_active_fps,
            global_background_fps: self.global_background_fps,
            global_tray_fps: self.global_tray_fps,
            global_zoom_pct: self.global_zoom_pct,
            global_render_quality: self.global_render_quality,
            global_static_frame_secs: self.global_static_frame_secs,
            global_static_scope: self.global_static_scope,
            global_muted: self.global_muted,
            static_sleep_hud: self.static_sleep_hud,
            auto_trim_ram_enabled: self.auto_trim_ram_enabled,
            engine: self.engine.clone(),
            accounts: acc_snapshots,
        });
        self.perf_profile = PerformanceProfile::Custom;
    }

    pub fn apply_saved_profile(&mut self, accounts: &mut [AccountConfig]) -> bool {
        let Some(saved) = self.saved_profile.clone() else {
            return false;
        };
        self.perf_profile = PerformanceProfile::Custom;
        self.eco_mode = saved.eco_mode;
        self.global_active_fps = saved.global_active_fps.clamp(1, 60);
        self.global_background_fps = saved.global_background_fps.clamp(1, 60);
        self.global_tray_fps = saved.global_tray_fps.clamp(1, 60);
        self.global_zoom_pct = saved.global_zoom_pct.clamp(50, 150);
        self.global_render_quality = saved.global_render_quality;
        self.global_static_frame_secs = saved.global_static_frame_secs.clamp(0, 60);
        self.global_static_scope = saved.global_static_scope;
        self.global_muted = saved.global_muted;
        self.static_sleep_hud = saved.static_sleep_hud;
        self.auto_trim_ram_enabled = saved.auto_trim_ram_enabled;
        self.engine = saved.engine;

        for acc in accounts.iter_mut() {
            if let Some(snap) = saved.accounts.iter().find(|s| s.account_id == acc.id) {
                acc.custom_perf_enabled = snap.custom_perf_enabled;
                acc.custom_fps = snap.custom_fps.map(|v| v.clamp(1, 60));
                acc.custom_zoom_pct = snap.custom_zoom_pct.map(|v| v.clamp(50, 150));
                acc.custom_render_quality = snap.custom_render_quality;
                acc.custom_static_frame_secs =
                    snap.custom_static_frame_secs.map(|v| v.clamp(0, 60));
                acc.custom_muted = snap.custom_muted;
            } else {
                acc.custom_perf_enabled = false;
            }
        }
        true
    }

    pub fn saved_profile_summary(&self) -> Option<String> {
        let s = self.saved_profile.as_ref()?;
        let ind_cnt = s.accounts.iter().filter(|a| a.custom_perf_enabled).count();
        let fps_txt = if s.eco_mode {
            format!("{}/{}", s.global_active_fps, s.global_background_fps)
        } else {
            "Livre".to_string()
        };
        let stat_txt = if s.global_static_frame_secs > 0 {
            format!(" · Est {}s", s.global_static_frame_secs)
        } else {
            String::new()
        };
        let ind_txt = if ind_cnt > 0 {
            format!(" · {ind_cnt} Ind")
        } else {
            String::new()
        };
        Some(format!(
            "3D {} · FPS {fps_txt} · Zoom {}%{stat_txt}{ind_txt}",
            s.global_render_quality.label(),
            s.global_zoom_pct
        ))
    }

    pub fn apply_profile(&mut self, profile: PerformanceProfile) {
        self.perf_profile = profile;
        match profile {
            PerformanceProfile::UltraEco => {
                self.eco_mode = true;
                self.global_active_fps = 5;
                self.global_background_fps = 1;
                self.global_tray_fps = 1;
                self.global_render_quality = RenderQuality::P144;
                self.global_static_frame_secs = 5;
                self.global_static_scope = StaticFrameScope::BackgroundOnly;
                self.global_muted = true;
                self.static_sleep_hud = true;
                self.auto_trim_ram_enabled = true;
                self.engine.low_gpu_cache = true;
                self.engine.eco_webgl_context = true;
                self.engine.optimize_v8_memory = true;
                self.engine.disable_edge_ooui_features = true;
                self.engine.disable_gpu_msaa = true;
            }
            PerformanceProfile::IdleFarm => {
                self.eco_mode = true;
                self.global_active_fps = 10;
                self.global_background_fps = 2;
                self.global_tray_fps = 1;
                self.global_render_quality = RenderQuality::P360;
                self.global_static_frame_secs = 5;
                self.global_static_scope = StaticFrameScope::BackgroundOnly;
                self.global_muted = true;
                self.static_sleep_hud = true;
                self.auto_trim_ram_enabled = false;
                self.engine.low_gpu_cache = true;
                self.engine.eco_webgl_context = true;
                self.engine.optimize_v8_memory = true;
                self.engine.disable_edge_ooui_features = true;
                self.engine.disable_gpu_msaa = true;
            }
            PerformanceProfile::Balanced => {
                self.eco_mode = true;
                self.global_active_fps = 20;
                self.global_background_fps = 5;
                self.global_tray_fps = 2;
                self.global_render_quality = RenderQuality::P480;
                self.global_static_frame_secs = 0;
                self.global_static_scope = StaticFrameScope::BackgroundOnly;
                self.global_muted = false;
                self.static_sleep_hud = false;
                self.auto_trim_ram_enabled = false;
                self.engine.eco_webgl_context = true;
                self.engine.disable_gpu_msaa = true;
            }
            PerformanceProfile::Fluid => {
                self.eco_mode = false;
                self.global_active_fps = 60;
                self.global_background_fps = 15;
                self.global_tray_fps = 3;
                self.global_render_quality = RenderQuality::Native;
                self.global_static_frame_secs = 0;
                self.global_static_scope = StaticFrameScope::BackgroundOnly;
                self.global_muted = false;
                self.static_sleep_hud = false;
                self.auto_trim_ram_enabled = false;
                self.engine.eco_webgl_context = false;
                self.engine.disable_gpu_msaa = false;
            }
            PerformanceProfile::Custom => {}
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
        let mut cfg = match fs::read_to_string(&path) {
            Ok(content) => match serde_json::from_str::<AppConfig>(&content) {
                Ok(mut cfg) => {
                    for acc in &mut cfg.accounts {
                        acc.profile_name = sanitize_profile_name(&acc.profile_name);
                        acc.url = normalize_url(&acc.url);
                        if acc.auto_optimize_threshold_mb < 128 {
                            acc.auto_optimize_threshold_mb = DEFAULT_AUTO_OPTIMIZE_THRESHOLD_MB;
                        }
                        if let Some(fps) = acc.custom_fps.as_mut() {
                            *fps = (*fps).clamp(1, 60);
                        }
                        if let Some(zoom) = acc.custom_zoom_pct.as_mut() {
                            *zoom = (*zoom).clamp(50, 150);
                        }
                        if let Some(secs) = acc.custom_static_frame_secs.as_mut() {
                            *secs = (*secs).clamp(0, 60);
                        }
                    }
                    if cfg.periodic_gc_interval_secs < 30 {
                        cfg.periodic_gc_interval_secs = DEFAULT_PERIODIC_GC_INTERVAL_SECS;
                    }
                    cfg.global_active_fps = cfg.global_active_fps.clamp(1, 60);
                    cfg.global_background_fps = cfg.global_background_fps.clamp(1, 60);
                    cfg.global_tray_fps = cfg.global_tray_fps.clamp(1, 60);
                    cfg.global_zoom_pct = cfg.global_zoom_pct.clamp(50, 150);
                    cfg.global_static_frame_secs = cfg.global_static_frame_secs.clamp(0, 60);
                    cfg
                }
                Err(_) => Self::default(),
            },
            Err(_) => Self::default(),
        };
        cfg.extensions.retain(|e| Path::new(&e.path).exists());
        cfg
    }

    #[allow(dead_code)]
    pub fn ensure_bundled_extensions(&mut self) -> bool {
        let candidates = discover_bundled_extensions();
        self.register_bundled_extensions_from(&candidates)
    }

    #[allow(dead_code)]
    pub fn register_bundled_extensions_from(&mut self, candidates: &[PathBuf]) -> bool {
        let mut added = false;
        for cand in candidates {
            let Ok(parsed) = parse_extension_manifest(cand) else {
                continue;
            };
            let cand_norm = normalize_ext_path(cand);
            let parsed_name_lower = parsed.name.trim().to_ascii_lowercase();
            let is_blockidle_cand = parsed_name_lower.contains("blockidle");

            let already_present = self.extensions.iter().any(|existing| {
                if normalize_ext_path(Path::new(&existing.path)) == cand_norm {
                    return true;
                }
                let existing_name = existing
                    .cached_name
                    .as_deref()
                    .map(|s| s.trim().to_ascii_lowercase())
                    .or_else(|| {
                        parse_extension_manifest(Path::new(&existing.path))
                            .ok()
                            .map(|m| m.name.trim().to_ascii_lowercase())
                    });
                match existing_name {
                    Some(name) => {
                        name == parsed_name_lower
                            || (is_blockidle_cand && name.contains("blockidle"))
                    }
                    None => false,
                }
            });

            if already_present {
                continue;
            }

            self.extensions.push(ExtensionConfig {
                path: cand.to_string_lossy().into_owned(),
                enabled: true,
                cached_name: Some(parsed.name),
                cached_popup: parsed.popup_page,
                cached_options: parsed.options_page,
            });
            added = true;
        }
        added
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

fn normalize_ext_path(path: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    resolved
        .to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// Discovers bundled extensions packaged alongside `idlenav.exe` (or in the repo during `cargo run`).
#[allow(dead_code)]
pub fn discover_bundled_extensions() -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    else {
        return found;
    };

    let mut search_candidates = vec![
        exe_dir.join("extensions").join("blockidle-estado-extensao"),
        exe_dir
            .join("extensions")
            .join("blockidle-estado-extensao")
            .join("v2"),
    ];

    for ancestor in exe_dir.ancestors().skip(1).take(3) {
        search_candidates.push(
            ancestor
                .join("extensions")
                .join("blockidle-estado-extensao")
                .join("v2"),
        );
    }

    for cand in search_candidates {
        if cand.join("manifest.json").is_file() {
            found.push(cand);
            break;
        }
    }
    found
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
        let acc = AccountConfig::new("Account1", "blockidle.io", "Principal");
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
            .push(AccountConfig::new("Account2", "https://blockidle.io", "Principal"));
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
        assert_eq!(legacy.perf_profile, PerformanceProfile::IdleFarm);
        assert_eq!(legacy.global_active_fps, DEFAULT_GLOBAL_ACTIVE_FPS);
        assert_eq!(legacy.global_background_fps, DEFAULT_GLOBAL_BACKGROUND_FPS);
        assert_eq!(legacy.global_tray_fps, DEFAULT_GLOBAL_TRAY_FPS);
        assert_eq!(legacy.global_zoom_pct, DEFAULT_ZOOM_PCT);
        assert_eq!(legacy.global_render_quality, RenderQuality::P360);
        assert_eq!(legacy.global_static_frame_secs, DEFAULT_STATIC_FRAME_SECS);
        assert!(legacy.global_muted);
        assert!(legacy.static_sleep_hud);
        assert!(!legacy.auto_trim_ram_enabled);
        assert!(legacy.ui_auto_mode);
        assert!(legacy.engine.disable_edge_ooui_features);
        assert!(legacy.engine.disable_gpu_msaa);
        assert!(!legacy.accounts[0].custom_perf_enabled);
        assert_eq!(legacy.accounts[0].custom_zoom_pct, None);

        let args_default = legacy.engine.build_browser_args();
        assert!(args_default.contains("msWebOOUI,msPdfOOUI,msSmartScreenProtection"));
        assert!(args_default.contains("--gpu-rasterization-msaa-sample-count=0"));
        assert!(args_default.contains("--disable-canvas-aa"));

        let mut engine_no_ooui = EngineConfig::default();
        engine_no_ooui.disable_edge_ooui_features = false;
        engine_no_ooui.disable_gpu_msaa = false;
        let args_plain = engine_no_ooui.build_browser_args();
        assert!(!args_plain.contains("msWebOOUI"));
        assert!(!args_plain.contains("--gpu-rasterization-msaa-sample-count=0"));
    }

    #[test]
    fn saved_profile_captures_and_restores_global_and_individual_settings() {
        let mut cfg = AppConfig::default();
        let mut acc1 = AccountConfig::new("Account1", "https://blockidle.io/play", "G1");
        let mut acc2 = AccountConfig::new("Account3", "https://blockidle.io/play", "G1");

        cfg.global_render_quality = RenderQuality::P144;
        cfg.global_active_fps = 12;
        cfg.global_background_fps = 2;
        cfg.global_zoom_pct = 80;
        cfg.global_muted = true;
        acc2.custom_perf_enabled = true;
        acc2.custom_fps = Some(30);
        acc2.custom_render_quality = Some(RenderQuality::P720);
        acc2.custom_zoom_pct = Some(60);

        let initial_accounts = vec![acc1.clone(), acc2.clone()];
        cfg.save_current_as_profile(&initial_accounts);
        assert_eq!(cfg.perf_profile, PerformanceProfile::Custom);
        assert!(cfg.saved_profile_summary().unwrap().contains("144p"));
        assert!(cfg.saved_profile_summary().unwrap().contains("1 Ind"));

        // Switch to another preset and wipe overrides
        cfg.apply_profile(PerformanceProfile::Fluid);
        acc2.custom_perf_enabled = false;
        acc2.custom_fps = Some(60);
        acc1.custom_perf_enabled = true;
        let mut modified_accounts = vec![acc1, acc2];

        // Serialize + deserialize round-trip, then restore saved profile
        let json = serde_json::to_string(&cfg).unwrap();
        let mut reloaded: AppConfig = serde_json::from_str(&json).unwrap();
        assert!(reloaded.apply_saved_profile(&mut modified_accounts));
        assert_eq!(reloaded.perf_profile, PerformanceProfile::Custom);
        assert_eq!(reloaded.global_render_quality, RenderQuality::P144);
        assert_eq!(reloaded.global_active_fps, 12);
        assert_eq!(reloaded.global_zoom_pct, 80);
        assert!(!modified_accounts[0].custom_perf_enabled);
        assert!(modified_accounts[1].custom_perf_enabled);
        assert_eq!(modified_accounts[1].custom_fps, Some(30));
        assert_eq!(modified_accounts[1].custom_render_quality, Some(RenderQuality::P720));
        assert_eq!(modified_accounts[1].custom_zoom_pct, Some(60));
    }

    #[test]
    fn perf_profile_presets_and_quality_steps() {
        assert_eq!(step_fps(10, 1), 12);
        assert_eq!(step_fps(10, -1), 8);
        assert_eq!(step_fps(1, -1), 1);
        assert_eq!(step_fps(60, 1), 60);
        assert_eq!(step_zoom(100, 10), 110);
        assert_eq!(step_zoom(50, -10), 50);
        assert_eq!(step_zoom(150, 10), 150);
        assert_eq!(RenderQuality::P144.step(1), RenderQuality::P240);
        assert_eq!(RenderQuality::P144.step(-1), RenderQuality::P144);
        assert_eq!(RenderQuality::Native.cycle_next(), RenderQuality::P144);
        assert_eq!(cycle_static_frame_secs(0), 2);
        assert_eq!(cycle_static_frame_secs(5), 10);
        assert_eq!(cycle_static_frame_secs(30), 0);

        let mut cfg = AppConfig::default();
        cfg.apply_profile(PerformanceProfile::UltraEco);
        assert_eq!(cfg.global_render_quality, RenderQuality::P144);
        assert_eq!(cfg.global_active_fps, 5);
        assert_eq!(cfg.global_background_fps, 1);
        assert!(cfg.global_muted);

        cfg.apply_profile(PerformanceProfile::Fluid);
        assert!(!cfg.eco_mode);
        assert_eq!(cfg.global_render_quality, RenderQuality::Native);
        assert_eq!(cfg.global_static_frame_secs, 0);
        assert!(!cfg.global_muted);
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

    #[test]
    fn register_bundled_extensions_avoids_duplicates_and_respects_existing() {
        let temp_dir = std::env::temp_dir().join(format!("idlenav_bundled_{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).unwrap();
        let manifest_path = temp_dir.join("manifest.json");
        fs::write(
            &manifest_path,
            r#"{
                "manifest_version": 3,
                "name": "BlockIdle - Métricas & Craft",
                "version": "2.1.3"
            }"#,
        )
        .unwrap();

        let mut cfg = AppConfig::default();
        assert!(cfg.register_bundled_extensions_from(&[temp_dir.clone()]));
        assert_eq!(cfg.extensions.len(), 1);
        assert!(cfg.extensions[0].enabled);

        // Calling again with the same candidate must not add a duplicate.
        assert!(!cfg.register_bundled_extensions_from(&[temp_dir.clone()]));
        assert_eq!(cfg.extensions.len(), 1);

        // If another BlockIdle extension path is already configured manually, skip bundled one.
        let mut manual_cfg = AppConfig::default();
        manual_cfg.extensions.push(ExtensionConfig {
            path: "C:\\Custom\\blockidle-ext".to_string(),
            enabled: false,
            cached_name: Some("BlockIdle - Copiar Estado".to_string()),
            cached_popup: None,
            cached_options: None,
        });
        assert!(!manual_cfg.register_bundled_extensions_from(&[temp_dir.clone()]));
        assert_eq!(manual_cfg.extensions.len(), 1);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
