use crate::config::{AccountConfig, LayoutMode, PerformanceProfile, RenderQuality};
use chrono::Local;
use std::collections::VecDeque;
use std::time::Instant;

pub const MAX_TELEMETRY_SAMPLES: usize = 60;
pub const MAX_HISTORY_ENTRIES: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountStatus {
    Offline,
    Starting,
    Online,
    Error(String),
}

impl AccountStatus {
    pub fn label(&self) -> &str {
        match self {
            Self::Offline => "desligada",
            Self::Starting => "iniciando",
            Self::Online => "conectada",
            Self::Error(_) => "erro",
        }
    }

    pub fn is_active(&self) -> bool {
        matches!(self, Self::Starting | Self::Online)
    }
}

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub timestamp: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TelemetrySample {
    pub ram_mb: f32,
    pub cpu_pct: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedExtensionInfo {
    pub id: String,
    pub name: String,
    pub path: String,
    pub popup_page: Option<String>,
    pub options_page: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AccountRuntime {
    pub config: AccountConfig,
    pub status: AccountStatus,
    pub started_at: Option<Instant>,
    pub renderer_pid: Option<u32>,
    pub frame_id: Option<u32>,
    pub ram_ws_mb: f32,
    pub ram_private_mb: f32,
    pub cpu_pct: f32,
    pub samples: VecDeque<TelemetrySample>,
    pub history: VecDeque<HistoryEntry>,
    pub is_detached: bool,
    pub target_fps: u32,
    pub effective_zoom_pct: u32,
    pub effective_render_quality: RenderQuality,
    pub effective_static_secs: u32,
    pub effective_muted: bool,
    pub is_webview_focused: bool,
    pub loaded_extensions: Vec<LoadedExtensionInfo>,
}

impl AccountRuntime {
    pub fn from_config(config: AccountConfig) -> Self {
        Self {
            config,
            status: AccountStatus::Offline,
            started_at: None,
            renderer_pid: None,
            frame_id: None,
            ram_ws_mb: 0.0,
            ram_private_mb: 0.0,
            cpu_pct: 0.0,
            samples: VecDeque::with_capacity(MAX_TELEMETRY_SAMPLES),
            history: VecDeque::with_capacity(MAX_HISTORY_ENTRIES),
            is_detached: false,
            target_fps: 10,
            effective_zoom_pct: 100,
            effective_render_quality: RenderQuality::P360,
            effective_static_secs: 0,
            effective_muted: true,
            is_webview_focused: false,
            loaded_extensions: Vec::new(),
        }
    }

    pub fn push_sample(&mut self, ram_mb: f32, cpu_pct: f32) {
        if self.samples.len() >= MAX_TELEMETRY_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back(TelemetrySample { ram_mb, cpu_pct });
    }

    pub fn push_history(&mut self, message: impl Into<String>) {
        if self.history.len() >= MAX_HISTORY_ENTRIES {
            self.history.pop_front();
        }
        let timestamp = Local::now().format("%H:%M").to_string();
        self.history.push_back(HistoryEntry {
            timestamp,
            message: message.into(),
        });
    }

    pub fn uptime_text(&self) -> String {
        match self.started_at {
            Some(t) if self.status == AccountStatus::Online => {
                let secs = t.elapsed().as_secs();
                if secs < 60 {
                    format!("ligada há {secs}s")
                } else if secs < 3600 {
                    format!("ligada há {} min", secs / 60)
                } else {
                    format!("ligada há {}h {}m", secs / 3600, (secs % 3600) / 60)
                }
            }
            _ => self.status.label().to_string(),
        }
    }

    pub fn initials(&self) -> String {
        let mut chars = self
            .config
            .name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .collect::<String>();
        if chars.len() < 2 {
            chars = self.config.name.chars().take(2).collect::<String>();
        }
        let upper = chars.to_uppercase();
        if upper.is_empty() {
            "AC".to_string()
        } else {
            upper
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct GlobalTelemetry {
    pub app_shell_mb: f32,
    pub gpu_mb: f32,
    pub shared_webview_mb: f32,
    pub total_ram_mb: f32,
    pub total_cpu_pct: f32,
    pub process_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Account,
    Performance,
    Extensions,
}

impl Default for InspectorTab {
    fn default() -> Self {
        Self::Account
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    SelectAccount(String),
    AddAccountDialog,
    EditAccountDialog(String),
    DeleteAccount(String),
    TogglePower(String),
    ReloadAccount(String),
    HomeAccount(String),
    OptimizeAccount(String),
    LightGcAccount(String),
    ToggleAutoOptimize(String),
    ToggleAccountIndividual(String),
    ClearAccountOverrides(String),
    StepAccountFps(String, i32),
    StepAccountZoom(String, i32),
    StepAccountRenderQuality(String, i32),
    CycleAccountStaticFrame(String),
    ToggleAccountMute(String),
    DetachOrReattachAccount(String),
    FocusAccount(String),
    SetLayoutMode(LayoutMode),
    ToggleSidebar,
    ToggleInspector,
    ToggleGamePanel,
    SwitchInspectorTab(InspectorTab),
    RefreshExtensionCatalog,
    InstallCatalogExtension(String),
    ToggleCatalogPlugin(String),
    RemoveCatalogPlugin(String),
    AddExtensionFolder,
    RemoveExtension(String),
    OpenExtensionPage {
        account_id: String,
        url: String,
        title: String,
    },
    ApplyPerformanceProfile(PerformanceProfile),
    SaveCurrentProfile,
    ApplySavedProfile,
    ForceGlobalToAllAccounts,
    ToggleEcoMode,
    ToggleGlobalMute,
    ToggleStaticAfkAll,
    CycleGlobalStaticFrame,
    ToggleGlobalStaticScope,
    StepGlobalActiveFps(i32),
    StepGlobalBackgroundFps(i32),
    StepGlobalTrayFps(i32),
    StepGlobalZoom(i32),
    StepGlobalRenderQuality(i32),
    ToggleUiAutoMode,
    TogglePeriodicGc,
    ToggleStaticSleepHud,
    ToggleEngineLowGpuCache,
    ToggleEngineEcoWebGl,
    ToggleEngineOptimizeV8,
    ToggleEngineDisableAudio,
    ToggleEngineDisableEdgeOoui,
    ToggleEngineDisableGpuMsaa,
    TrimAllWorkingSets,
    ToggleAutoTrimRam,
    GlobalGcAll,
    GlobalReloadAll,
    MinimizeToTray,
}
