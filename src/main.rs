#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod extensions_catalog;
mod monitor;
mod state;
mod tray;
mod ui;
mod webview;

use chrono::Local;
use config::{
    cycle_static_frame_secs, ensure_app_dirs, log_file_path, normalize_url,
    parse_extension_manifest, step_fps, step_zoom, AccountConfig, AppConfig, ExtensionConfig,
    LayoutMode, PerformanceProfile, StaticFrameScope,
};
use extensions_catalog::{
    load_catalog_cache, load_registry, save_registry, spawn_install_or_update,
    spawn_refresh_catalog, sync_catalog_plugins_into_config, sync_desktop_panel_from_installed,
    CatalogEvent, CatalogUiState, WM_APP_CATALOG_EVENT,
};
use std::sync::mpsc;
use monitor::{ProcessMonitor, WebViewProcessSnapshot};
use state::{
    AccountRuntime, AccountStatus, GlobalTelemetry, InspectorTab, TelemetrySample, UiAction,
    MAX_TELEMETRY_SAMPLES,
};
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::Write;
use std::mem::size_of;
use std::time::{Duration, Instant};
use tray::{create_app_icon, TrayCommand, TrayManager, WM_TRAY_ICON};
use ui::dialogs::{pick_extension_folder, show_account_dialog, show_error_box};
use ui::layout::{compute_layout, AppLayout, Rect};
use ui::UiRenderer;
use webview::{AccountInitPolicy, WebViewEvent, WebViewManager, WM_APP_WEBVIEW_EVENT};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT,
    POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{ClientToScreen, InvalidateRect, ScreenToClient};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_MENU,
};
use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, FindWindowW, GetClientRect, GetCursorPos, GetMessageW,
    GetWindowLongPtrW, KillTimer, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassExW,
    SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, ShowWindow, TrackPopupMenu,
    TranslateMessage, CREATESTRUCTW, CW_USEDEFAULT, GWLP_USERDATA, ICON_BIG, ICON_SMALL, IDC_ARROW,
    MF_SEPARATOR, MF_STRING, MINMAXINFO, MSG, SC_MINIMIZE, SW_SHOW, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND,
    WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE,
    WM_NCDESTROY, WM_PAINT, WM_RBUTTONDOWN, WM_SETICON, WM_SIZE, WM_SYSCOMMAND, WM_SYSKEYDOWN,
    WM_TIMER, WNDCLASSEXW, WS_CLIPCHILDREN, WS_EX_APPWINDOW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows_core::{w, BOOL, PCWSTR};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_APP_ACTIVATE_EXISTING: u32 = WM_APP + 20;

const MAIN_CLASS_NAME: PCWSTR = w!("IdleNavMainWindow");
const TIMER_TELEMETRY_ID: usize = 1;
const TELEMETRY_INTERVAL_MS: u32 = 1000;
const AUTO_OPTIMIZE_COOLDOWN: Duration = Duration::from_secs(300);

const CTX_FOCUS: usize = 2001;
const CTX_TOGGLE_POWER: usize = 2002;
const CTX_OPTIMIZE: usize = 2003;
const CTX_LIGHT_GC: usize = 2004;
const CTX_EDIT: usize = 2005;
const CTX_DELETE: usize = 2006;

fn log_info(msg: &str) {
    let _ = ensure_app_dirs();
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file_path())
    {
        let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(file, "[{ts}] {msg}");
    }
}

struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn new() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            should_uninit: hr.0 == 0 || hr.0 == 1,
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

/// Groups the main IdleNav process and all child WebView2 processes inside one Windows Job Object
/// so Task Manager can associate them cleanly and no orphaned WebView2 processes survive exit.
struct JobGuard {
    handle: Option<HANDLE>,
}

impl JobGuard {
    fn new() -> Self {
        unsafe {
            let Ok(job) = CreateJobObjectW(None, PCWSTR::null()) else {
                log_info("CreateJobObjectW falhou; agrupamento via Job Object indisponível");
                return Self { handle: None };
            };

            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if let Err(err) = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) {
                log_info(&format!("SetInformationJobObject falhou: {err}"));
            }

            match AssignProcessToJobObject(job, GetCurrentProcess()) {
                Ok(()) => log_info("Job Object unificado ativo (KILL_ON_JOB_CLOSE)"),
                Err(err) => {
                    log_info(&format!(
                        "AssignProcessToJobObject não pôde assumir job pai: {err}"
                    ));
                    let _ = CloseHandle(job);
                    return Self { handle: None };
                }
            }

            Self { handle: Some(job) }
        }
    }
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        if let Some(job) = self.handle.take() {
            unsafe {
                let _ = CloseHandle(job);
            }
        }
    }
}

/// Ensures only a single IdleNav instance holds the WebView2 `UserDataFolder` lock.
/// If another instance is already running, activates its window instead of colliding.
struct SingleInstanceGuard {
    handle: HANDLE,
}

impl SingleInstanceGuard {
    fn acquire() -> Option<Self> {
        unsafe {
            let Ok(handle) = CreateMutexW(None, true, w!("Local\\IdleNav_SingleInstance_Mutex"))
            else {
                return None;
            };
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                if let Ok(existing) = FindWindowW(MAIN_CLASS_NAME, PCWSTR::null()) {
                    let _ = PostMessageW(Some(existing), WM_APP_ACTIVATE_EXISTING, WPARAM(0), LPARAM(0));
                    let _ = SetForegroundWindow(existing);
                }
                log_info("Outra instância do IdleNav já está ativa — ativando janela existente.");
                return None;
            }
            Some(Self { handle })
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.handle);
        }
    }
}

struct AppState {
    hwnd: HWND,
    config: AppConfig,
    accounts: Vec<AccountRuntime>,
    selected_id: Option<String>,
    focused_webview_id: Option<String>,
    app_window_active: bool,
    engine_restart_needed: bool,
    inspector_tab: InspectorTab,
    ui: UiRenderer,
    tray: TrayManager,
    monitor: ProcessMonitor,
    webview: WebViewManager,
    latest_snapshot: WebViewProcessSnapshot,
    global_telemetry: GlobalTelemetry,
    global_samples: VecDeque<TelemetrySample>,
    current_layout: AppLayout,
    last_gc_tick: Instant,
    last_trim_tick: Instant,
    last_auto_opt_by_acc: HashMap<String, Instant>,
    account_last_estado: HashMap<String, String>,
    latest_live_catalog: Option<String>,
    catalog_state: CatalogUiState,
    catalog_tx: mpsc::Sender<CatalogEvent>,
    catalog_rx: mpsc::Receiver<CatalogEvent>,
    force_exit: bool,
    mouse_tracked: bool,
    startup_accounts_started: bool,
    logged_first_snapshot: bool,
}

impl AppState {
    fn new(hwnd: HWND, mut config: AppConfig, ui: UiRenderer) -> Self {
        let initial_installed = load_registry();
        let initial_catalog = load_catalog_cache();
        sync_catalog_plugins_into_config(&initial_installed, &mut config.extensions);
        sync_desktop_panel_from_installed(&initial_installed);

        let (catalog_tx, catalog_rx) = mpsc::channel();
        let catalog_state = CatalogUiState {
            loading: true,
            busy_id: None,
            catalog: initial_catalog,
            installed: initial_installed,
            status_message: None,
            last_error: None,
        };
        spawn_refresh_catalog(hwnd, catalog_tx.clone());

        let accounts: Vec<AccountRuntime> = config
            .accounts
            .iter()
            .cloned()
            .map(AccountRuntime::from_config)
            .collect();
        let selected_id = accounts.first().map(|a| a.config.id.clone());
        let tray = TrayManager::new(hwnd);
        let monitor = ProcessMonitor::new();
        let browser_args = config.engine.build_browser_args();
        let mut webview = WebViewManager::new(hwnd, config.extensions.clone());
        if let Err(err) = webview.init_environment(&browser_args) {
            log_info(&format!("Erro ao inicializar WebView2: {err}"));
        } else {
            log_info("Inicialização do ambiente WebView2 solicitada (AreBrowserExtensionsEnabled=true)");
        }

        let mut app = Self {
            hwnd,
            config,
            accounts,
            selected_id,
            focused_webview_id: None,
            app_window_active: true,
            engine_restart_needed: false,
            inspector_tab: InspectorTab::Account,
            ui,
            tray,
            monitor,
            webview,
            latest_snapshot: WebViewProcessSnapshot::default(),
            global_telemetry: GlobalTelemetry::default(),
            global_samples: VecDeque::with_capacity(MAX_TELEMETRY_SAMPLES),
            current_layout: AppLayout {
                top_bar_rect: Rect::default(),
                sidebar_rect: Rect::default(),
                center_rect: Rect::default(),
                inspector_rect: Rect::default(),
                game_panel_rect: Rect::default(),
                status_bar_rect: Rect::default(),
                tiles: Vec::new(),
            },
            last_gc_tick: Instant::now(),
            last_trim_tick: Instant::now(),
            last_auto_opt_by_acc: HashMap::new(),
            account_last_estado: HashMap::new(),
            latest_live_catalog: None,
            catalog_state,
            catalog_tx,
            catalog_rx,
            force_exit: false,
            mouse_tracked: false,
            startup_accounts_started: false,
            logged_first_snapshot: false,
        };
        app.recompute_layout();
        app
    }

    fn save_config(&mut self) {
        self.config.accounts = self.accounts.iter().map(|a| a.config.clone()).collect();
        if let Err(err) = self.config.save() {
            log_info(&format!("Falha ao salvar config.json: {err}"));
        }
    }

    fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn visible_attached_account_ids(&self) -> Vec<String> {
        self.accounts
            .iter()
            .filter(|a| a.status.is_active() && !self.webview.is_detached(&a.config.id))
            .map(|a| a.config.id.clone())
            .collect()
    }

    fn recompute_layout(&mut self) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let cw = (rc.right - rc.left).max(1);
        let ch = (rc.bottom - rc.top).max(1);
        let visible_ids = self.visible_attached_account_ids();

        let (eff_sidebar, eff_inspector, eff_game_panel) = if self.config.ui_auto_mode {
            (
                self.config.sidebar_visible && cw >= 880,
                self.config.inspector_visible && cw >= 1020,
                self.config.game_panel_visible && cw >= 1020,
            )
        } else {
            (
                self.config.sidebar_visible,
                self.config.inspector_visible,
                self.config.game_panel_visible,
            )
        };

        self.current_layout = compute_layout(
            cw,
            ch,
            eff_sidebar,
            eff_inspector,
            eff_game_panel,
            self.config.layout_mode,
            &visible_ids,
            self.selected_id.as_deref(),
        );

        let webview_tiles: Vec<(String, Rect, bool)> = self
            .current_layout
            .tiles
            .iter()
            .map(|t| (t.account_id.clone(), t.webview_rect, t.is_top))
            .collect();
        self.webview.apply_layout(&webview_tiles);

        let panel_visible = eff_game_panel && !self.tray.is_in_tray();
        self.webview
            .sync_game_panel(self.current_layout.game_panel_rect, panel_visible);
        self.webview.set_all_accounts_panel_open(panel_visible);
    }

    fn account_name_by_id(&self, account_id: &str) -> String {
        self.accounts
            .iter()
            .find(|a| a.config.id == account_id)
            .map(|a| a.config.name.clone())
            .unwrap_or_else(|| "Conta".to_string())
    }

    fn push_selected_account_to_panel(&self) {
        let Some(acc_id) = self.selected_id.as_deref() else {
            let msg = serde_json::json!({
                "type": "select_account",
                "accountId": serde_json::Value::Null,
                "accountName": "BlockIdle",
                "raw": serde_json::Value::Null,
            });
            self.webview.post_game_panel_message(&msg.to_string());
            return;
        };
        let acc_name = self.account_name_by_id(acc_id);
        let raw = self.account_last_estado.get(acc_id).cloned();
        let msg = serde_json::json!({
            "type": "select_account",
            "accountId": acc_id,
            "accountName": acc_name,
            "raw": raw,
        });
        self.webview.post_game_panel_message(&msg.to_string());
    }

    fn sync_account_perf_policies(&mut self) {
        let in_tray = self.tray.is_in_tray();
        let focus_mode = self.config.layout_mode == LayoutMode::Focus;
        let eco_mode = self.config.eco_mode;
        let eco_webgl = self.config.engine.eco_webgl_context;
        let top_id = self
            .current_layout
            .tiles
            .iter()
            .find(|t| t.is_top)
            .map(|t| t.account_id.clone());

        for acc in &mut self.accounts {
            if !acc.status.is_active() {
                acc.is_webview_focused = false;
                continue;
            }
            let is_top = top_id.as_deref() == Some(acc.config.id.as_str());
            let is_live_focused = self.app_window_active
                && !in_tray
                && (self.focused_webview_id.as_deref() == Some(acc.config.id.as_str())
                    || acc.is_detached);
            let ind = acc.config.custom_perf_enabled;

            let zoom_pct = if ind {
                acc.config
                    .custom_zoom_pct
                    .unwrap_or(self.config.global_zoom_pct)
            } else {
                self.config.global_zoom_pct
            };
            let render_quality = if ind {
                acc.config
                    .custom_render_quality
                    .unwrap_or(self.config.global_render_quality)
            } else {
                self.config.global_render_quality
            };
            let muted = if ind {
                acc.config.custom_muted.unwrap_or(self.config.global_muted)
            } else {
                self.config.global_muted
            };
            let desired_static = if ind {
                acc.config
                    .custom_static_frame_secs
                    .unwrap_or(self.config.global_static_frame_secs)
            } else {
                self.config.global_static_frame_secs
            };

            let static_secs = if in_tray {
                if desired_static > 0 {
                    desired_static
                } else if eco_mode {
                    5
                } else {
                    0
                }
            } else if desired_static == 0 {
                0
            } else if self.config.global_static_scope == StaticFrameScope::AllWindows
                && !(ind && acc.config.custom_static_frame_secs == Some(0))
            {
                desired_static
            } else if is_live_focused {
                0
            } else {
                desired_static
            };

            let mut fps = if in_tray {
                self.config.global_tray_fps
            } else if focus_mode && !acc.is_detached && !is_top {
                self.config.global_background_fps
            } else if ind && acc.config.custom_fps.is_some() {
                acc.config.custom_fps.unwrap_or(self.config.global_active_fps)
            } else if eco_mode {
                if is_live_focused {
                    self.config.global_active_fps
                } else {
                    self.config.global_background_fps
                }
            } else {
                0
            };

            if static_secs > 0 && self.config.static_sleep_hud && !(ind && acc.config.custom_fps.is_some()) {
                fps = 1;
            }

            acc.target_fps = fps;
            acc.effective_zoom_pct = zoom_pct;
            acc.effective_render_quality = render_quality;
            acc.effective_static_secs = static_secs;
            acc.effective_muted = muted;
            acc.is_webview_focused = is_live_focused;

            self.webview.set_account_target_fps(&acc.config.id, fps);
            self.webview.set_account_zoom(&acc.config.id, zoom_pct);
            self.webview.set_account_render_quality(
                &acc.config.id,
                render_quality.target_height(),
                eco_webgl,
            );
            self.webview
                .set_account_preserve_buffer(&acc.config.id, desired_static > 0);
            self.webview
                .set_account_static_interval(&acc.config.id, static_secs.saturating_mul(1000));
            self.webview.set_account_muted(&acc.config.id, muted);
        }
    }

    fn initial_policy_for_account(&self, acc: &AccountConfig) -> AccountInitPolicy {
        let ind = acc.custom_perf_enabled;
        let zoom_pct = if ind {
            acc.custom_zoom_pct.unwrap_or(self.config.global_zoom_pct)
        } else {
            self.config.global_zoom_pct
        };
        let render_quality = if ind {
            acc.custom_render_quality
                .unwrap_or(self.config.global_render_quality)
        } else {
            self.config.global_render_quality
        };
        let muted = if ind {
            acc.custom_muted.unwrap_or(self.config.global_muted)
        } else {
            self.config.global_muted
        };
        let desired_static = if ind {
            acc.custom_static_frame_secs
                .unwrap_or(self.config.global_static_frame_secs)
        } else {
            self.config.global_static_frame_secs
        };
        let fps = if ind && acc.custom_fps.is_some() {
            acc.custom_fps.unwrap_or(self.config.global_active_fps)
        } else if self.config.eco_mode {
            if desired_static > 0 && self.config.static_sleep_hud {
                1
            } else {
                self.config.global_background_fps
            }
        } else {
            0
        };
        AccountInitPolicy {
            target_fps: fps,
            zoom_pct: zoom_pct.clamp(50, 150),
            render_quality_height: render_quality.target_height(),
            eco_webgl: self.config.engine.eco_webgl_context,
            static_interval_ms: desired_static.saturating_mul(1000),
            preserve_buffer: desired_static > 0,
            muted,
            panel_open: self.config.game_panel_visible && !self.tray.is_in_tray(),
        }
    }

    fn tile_rect_for(&self, account_id: &str) -> Rect {
        self.current_layout
            .tiles
            .iter()
            .find(|t| t.account_id == account_id)
            .map(|t| t.webview_rect)
            .filter(|r| !r.is_empty())
            .unwrap_or_else(|| {
                let c = self.current_layout.center_rect;
                Rect::new(c.x, c.y + 28, c.w.max(320), (c.h - 28).max(240))
            })
    }

    fn start_account_by_id(&mut self, account_id: &str) {
        if !self.webview.is_env_ready() {
            if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == account_id) {
                acc.status = AccountStatus::Starting;
                acc.push_history("Aguardando ambiente WebView2...");
            }
            return;
        }

        let Some(idx) = self.accounts.iter().position(|a| a.config.id == account_id) else {
            return;
        };

        let (profile, url, name, init_policy) = {
            let acc = &mut self.accounts[idx];
            acc.status = AccountStatus::Starting;
            acc.started_at = None;
            acc.frame_id = None;
            acc.renderer_pid = None;
            acc.push_history("Iniciando sessão WebView2 isolada");
            (
                acc.config.profile_name.clone(),
                acc.config.url.clone(),
                acc.config.name.clone(),
                self.initial_policy_for_account(&self.accounts[idx].config),
            )
        };

        self.recompute_layout();
        let rect = self.tile_rect_for(account_id);
        if let Err(err) = self
            .webview
            .start_account(account_id, &profile, &url, self.hwnd, rect, init_policy)
        {
            log_info(&format!("Erro ao iniciar conta '{name}': {err}"));
            if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == account_id) {
                acc.status = AccountStatus::Error(err.to_string());
                acc.push_history(format!("Erro ao iniciar: {err}"));
            }
        }
        self.recompute_layout();
        self.sync_account_perf_policies();
        self.invalidate();
    }

    fn stop_account_by_id(&mut self, account_id: &str) {
        self.webview.stop_account(account_id);
        if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == account_id) {
            acc.status = AccountStatus::Offline;
            acc.started_at = None;
            acc.frame_id = None;
            acc.renderer_pid = None;
            acc.ram_ws_mb = 0.0;
            acc.ram_private_mb = 0.0;
            acc.cpu_pct = 0.0;
            acc.is_detached = false;
            acc.push_history("Conta desligada manualmente");
        }
        self.recompute_layout();
        self.invalidate();
    }

    fn optimize_account_by_id(&mut self, account_id: &str, reason: &str) {
        if !self.webview.is_env_ready() {
            return;
        }
        let Some(idx) = self.accounts.iter().position(|a| a.config.id == account_id) else {
            return;
        };
        let prev_ram = self.accounts[idx].ram_ws_mb;
        let profile = self.accounts[idx].config.profile_name.clone();
        let url = self.accounts[idx].config.url.clone();
        let init_policy = self.initial_policy_for_account(&self.accounts[idx].config);

        {
            let acc = &mut self.accounts[idx];
            acc.status = AccountStatus::Starting;
            acc.started_at = None;
            acc.frame_id = None;
            acc.renderer_pid = None;
            acc.is_detached = false;
            acc.push_history(format!("{reason} (estava com {:.0} MB)", prev_ram));
        }

        let rect = self.tile_rect_for(account_id);
        if let Err(err) = self.webview.optimize_account(
            account_id,
            &profile,
            &url,
            self.hwnd,
            rect,
            init_policy,
        ) {
            if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == account_id) {
                acc.status = AccountStatus::Error(err.to_string());
                acc.push_history(format!("Falha ao recriar processo: {err}"));
            }
        }
        self.recompute_layout();
        self.sync_account_perf_policies();
        self.invalidate();
    }

    fn collect_garbage_by_id(&mut self, account_id: &str) {
        if self.webview.collect_garbage(account_id) {
            if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == account_id) {
                acc.push_history("GC leve executado (sem recarregar)");
            }
            self.invalidate();
        }
    }

    fn start_auto_accounts_on_ready(&mut self) {
        if self.startup_accounts_started {
            return;
        }
        self.startup_accounts_started = true;
        let to_start: Vec<String> = self
            .accounts
            .iter()
            .filter(|a| a.config.auto_start || a.status == AccountStatus::Starting)
            .map(|a| a.config.id.clone())
            .collect();
        for id in to_start {
            self.start_account_by_id(&id);
        }
    }

    fn handle_webview_events(&mut self) {
        let events = self.webview.drain_events();
        if events.is_empty() {
            return;
        }

        let mut layout_changed = false;
        for ev in events {
            match ev {
                WebViewEvent::EnvironmentReady => {
                    log_info("WebView2 environment ready");
                    self.start_auto_accounts_on_ready();
                    layout_changed = true;
                }
                WebViewEvent::EnvironmentFailed(err) => {
                    log_info(&format!("WebView2 environment failed: {err}"));
                    show_error_box(self.hwnd, "Erro no WebView2", &err);
                }
                WebViewEvent::AccountReady {
                    account_id,
                    frame_id,
                    browser_pid,
                    history_msg,
                } => {
                    if let Some(pid) = browser_pid {
                        self.latest_snapshot.browser_pid = Some(pid);
                    }
                    if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == account_id) {
                        acc.status = AccountStatus::Online;
                        acc.started_at = Some(Instant::now());
                        acc.frame_id = frame_id;
                        acc.push_history(history_msg);
                    }
                    layout_changed = true;
                }
                WebViewEvent::AccountFailed { account_id, error } => {
                    log_info(&format!("AccountFailed ({account_id}): {error}"));
                    if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == account_id) {
                        acc.status = AccountStatus::Error(error.clone());
                        acc.push_history(format!("Falha ao abrir: {error}"));
                    }
                    layout_changed = true;
                }
                WebViewEvent::AccountProcessFailed { account_id, reason } => {
                    log_info(&format!("ProcessFailed em {account_id}: {reason}"));
                    self.optimize_account_by_id(
                        &account_id,
                        &format!("Auto-recuperação após queda ({reason})"),
                    );
                }
                WebViewEvent::ExtensionLoaded { account_id, ext } => {
                    if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == account_id) {
                        if let Some(existing) =
                            acc.loaded_extensions.iter_mut().find(|e| e.path == ext.path)
                        {
                            *existing = ext.clone();
                        } else {
                            acc.loaded_extensions.push(ext.clone());
                        }
                        acc.push_history(format!("Extensão carregada: {}", ext.name));
                    }
                }
                WebViewEvent::ExtensionLoadError {
                    account_id,
                    path,
                    error,
                } => {
                    log_info(&format!("Erro extensão ({path}): {error}"));
                    if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == account_id) {
                        acc.push_history(format!("Erro extensão: {error}"));
                    }
                }
                WebViewEvent::HistoryNote {
                    account_id,
                    message,
                } => {
                    if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == account_id) {
                        acc.is_detached = self.webview.is_detached(&account_id);
                        acc.push_history(message);
                    }
                    layout_changed = true;
                }
                WebViewEvent::AccountFocused { account_id } => {
                    let changed_sel = self.selected_id.as_deref() != Some(account_id.as_str());
                    if changed_sel {
                        self.selected_id = Some(account_id.clone());
                        if self.config.layout_mode == LayoutMode::Focus {
                            layout_changed = true;
                        }
                    }
                    self.focused_webview_id = Some(account_id);
                    self.inspector_tab = InspectorTab::Account;
                    if changed_sel {
                        self.push_selected_account_to_panel();
                    }
                }
                WebViewEvent::AccountLostFocus { account_id } => {
                    if self.focused_webview_id.as_deref() == Some(account_id.as_str()) {
                        self.focused_webview_id = None;
                    }
                }
                WebViewEvent::AccountWebMessage {
                    account_id,
                    payload,
                } => {
                    if payload.starts_with("{\"type\":\"bi_dps\",") {
                        if self.config.game_panel_visible {
                            let acc_json = serde_json::to_string(&account_id)
                                .unwrap_or_else(|_| "\"\"".to_string());
                            let replacement = format!("{{\"type\":\"dps\",\"accountId\":{acc_json},");
                            let dps_json = payload.replacen("{\"type\":\"bi_dps\",", &replacement, 1);
                            self.webview.post_game_panel_message(&dps_json);
                        }
                    } else if payload.starts_with("{\"type\":\"bi_catalog\"") {
                        let catalog_json =
                            payload.replacen("\"type\":\"bi_catalog\"", "\"type\":\"catalog\"", 1);
                        if self.config.game_panel_visible {
                            self.webview.post_game_panel_message(&catalog_json);
                        }
                        self.latest_live_catalog = Some(catalog_json);
                    } else if payload.starts_with("{\"type\":\"bi_estado\"") {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&payload) {
                            if let Some(raw) = val
                                .get("raw")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string())
                            {
                                self.account_last_estado
                                    .insert(account_id.clone(), raw.clone());
                                if self.config.game_panel_visible {
                                    let acc_name = self.account_name_by_id(&account_id);
                                    let msg = serde_json::json!({
                                        "type": "estado",
                                        "accountId": account_id,
                                        "accountName": acc_name,
                                        "raw": raw,
                                    });
                                    self.webview.post_game_panel_message(&msg.to_string());
                                }
                            }
                        }
                    }
                }
                WebViewEvent::GamePanelReady => {
                    if let Some(cat_msg) = &self.latest_live_catalog {
                        self.webview.post_game_panel_message(cat_msg);
                    }
                    let cached_entries: Vec<(String, String)> = self
                        .account_last_estado
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    for (acc_id, raw) in cached_entries {
                        let acc_name = self.account_name_by_id(&acc_id);
                        let msg = serde_json::json!({
                            "type": "estado",
                            "accountId": acc_id,
                            "accountName": acc_name,
                            "raw": raw,
                        });
                        self.webview.post_game_panel_message(&msg.to_string());
                    }
                    self.push_selected_account_to_panel();
                }
                WebViewEvent::GamePanelCloseRequested => {
                    self.dispatch_action(UiAction::ToggleGamePanel);
                }
                WebViewEvent::ProcessSnapshot(snapshot) => {
                    if !self.logged_first_snapshot && !snapshot.account_frame_ids.is_empty() {
                        self.logged_first_snapshot = true;
                        log_info(&format!(
                            "ProcessSnapshot ativo: {} frame_ids, {} frame_pid_map, {} main_renderers",
                            snapshot.account_frame_ids.len(),
                            snapshot.frame_pid_map.len(),
                            snapshot.main_frame_renderers.len()
                        ));
                    }
                    self.latest_snapshot = snapshot;
                }
            }
        }

        if layout_changed {
            self.recompute_layout();
        }
        self.sync_account_perf_policies();
        self.invalidate();
    }

    fn dispatch_action(&mut self, action: UiAction) {
        match action {
            UiAction::SelectAccount(id) => {
                self.selected_id = Some(id);
                self.inspector_tab = InspectorTab::Account;
                self.ui.reset_inspector_scroll();
                if self.config.layout_mode == LayoutMode::Focus {
                    self.recompute_layout();
                }
                self.sync_account_perf_policies();
                self.push_selected_account_to_panel();
                self.invalidate();
            }
            UiAction::AddAccountDialog => {
                if let Some(res) = show_account_dialog(self.hwnd, None) {
                    let mut cfg = AccountConfig::new(res.name, res.url, res.group);
                    cfg.auto_start = res.auto_start;
                    cfg.auto_optimize_enabled = res.auto_optimize_enabled;
                    cfg.auto_optimize_threshold_mb = res.auto_optimize_threshold_mb;

                    let id = cfg.id.clone();
                    let should_start = cfg.auto_start;
                    let mut rt = AccountRuntime::from_config(cfg);
                    rt.push_history("Conta criada");
                    self.accounts.push(rt);
                    self.selected_id = Some(id.clone());
                    self.save_config();
                    self.push_selected_account_to_panel();

                    if should_start {
                        self.start_account_by_id(&id);
                    } else {
                        self.recompute_layout();
                        self.invalidate();
                    }
                }
            }
            UiAction::EditAccountDialog(id) => {
                let existing = self
                    .accounts
                    .iter()
                    .find(|a| a.config.id == id)
                    .map(|a| a.config.clone());
                if let Some(existing_cfg) = existing {
                    if let Some(res) = show_account_dialog(self.hwnd, Some(&existing_cfg)) {
                        let new_url = normalize_url(&res.url);
                        let mut url_changed = false;
                        if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                            url_changed = acc.config.url != new_url;
                            acc.config.name = if res.name.trim().is_empty() {
                                acc.config.name.clone()
                            } else {
                                res.name.trim().to_string()
                            };
                            acc.config.url = new_url.clone();
                            acc.config.group = if res.group.trim().is_empty() {
                                config::DEFAULT_GROUP.to_string()
                            } else {
                                res.group.trim().to_string()
                            };
                            acc.config.auto_start = res.auto_start;
                            acc.config.auto_optimize_enabled = res.auto_optimize_enabled;
                            acc.config.auto_optimize_threshold_mb = res.auto_optimize_threshold_mb;
                            acc.push_history("Configurações atualizadas");
                        }
                        self.save_config();
                        if url_changed {
                            self.webview.navigate_home(&id, &new_url);
                        }
                        self.invalidate();
                    }
                }
            }
            UiAction::DeleteAccount(id) => {
                self.webview.stop_account(&id);
                self.account_last_estado.remove(&id);
                self.accounts.retain(|a| a.config.id != id);
                if self.selected_id.as_deref() == Some(&id) {
                    self.selected_id = self.accounts.first().map(|a| a.config.id.clone());
                    self.push_selected_account_to_panel();
                }
                self.save_config();
                self.recompute_layout();
                self.invalidate();
            }
            UiAction::TogglePower(id) => {
                let is_active = self
                    .accounts
                    .iter()
                    .find(|a| a.config.id == id)
                    .map(|a| a.status.is_active())
                    .unwrap_or(false);
                if is_active {
                    self.stop_account_by_id(&id);
                } else {
                    self.start_account_by_id(&id);
                }
            }
            UiAction::ReloadAccount(id) => {
                self.webview.reload_account(&id);
                if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                    acc.push_history("Página recarregada");
                }
                self.invalidate();
            }
            UiAction::HomeAccount(id) => {
                let url = self
                    .accounts
                    .iter()
                    .find(|a| a.config.id == id)
                    .map(|a| a.config.url.clone());
                if let Some(u) = url {
                    self.webview.navigate_home(&id, &u);
                    if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                        acc.push_history("Voltou para URL inicial");
                    }
                    self.invalidate();
                }
            }
            UiAction::OptimizeAccount(id) => {
                self.optimize_account_by_id(&id, "Otimização manual");
            }
            UiAction::LightGcAccount(id) => {
                self.collect_garbage_by_id(&id);
            }
            UiAction::ToggleAutoOptimize(id) => {
                if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                    acc.config.auto_optimize_enabled = !acc.config.auto_optimize_enabled;
                    let state_str = if acc.config.auto_optimize_enabled {
                        format!("ligado (> {} MB)", acc.config.auto_optimize_threshold_mb)
                    } else {
                        "desligado".to_string()
                    };
                    acc.push_history(format!("Auto-otimizar: {state_str}"));
                }
                self.save_config();
                self.invalidate();
            }
            UiAction::DetachOrReattachAccount(id) => {
                let name = self
                    .accounts
                    .iter()
                    .find(|a| a.config.id == id)
                    .map(|a| format!("IdleNav — {}", a.config.name))
                    .unwrap_or_else(|| "IdleNav — Conta".to_string());
                if self.webview.is_detached(&id) {
                    let rect = self.tile_rect_for(&id);
                    self.webview.reattach_account(&id, self.hwnd, rect);
                } else {
                    self.webview.detach_account(&id, &name);
                }
                if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                    acc.is_detached = self.webview.is_detached(&id);
                }
                self.recompute_layout();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::FocusAccount(id) => {
                self.selected_id = Some(id);
                self.inspector_tab = InspectorTab::Account;
                self.config.layout_mode = if self.config.layout_mode == LayoutMode::Focus {
                    LayoutMode::Grid
                } else {
                    LayoutMode::Focus
                };
                self.save_config();
                self.recompute_layout();
                self.sync_account_perf_policies();
                self.push_selected_account_to_panel();
                self.invalidate();
            }
            UiAction::SetLayoutMode(mode) => {
                self.config.layout_mode = mode;
                self.save_config();
                self.recompute_layout();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::ToggleSidebar => {
                self.config.sidebar_visible = !self.config.sidebar_visible;
                self.save_config();
                self.recompute_layout();
                self.invalidate();
            }
            UiAction::ToggleInspector => {
                self.config.inspector_visible = !self.config.inspector_visible;
                self.save_config();
                self.recompute_layout();
                self.invalidate();
            }
            UiAction::ToggleGamePanel => {
                self.config.game_panel_visible = !self.config.game_panel_visible;
                self.save_config();
                self.recompute_layout();
                self.invalidate();
            }
            UiAction::SwitchInspectorTab(tab) => {
                self.inspector_tab = tab;
                self.ui.reset_inspector_scroll();
                if tab == InspectorTab::Extensions
                    && self.catalog_state.catalog.is_empty()
                    && !self.catalog_state.loading
                {
                    self.catalog_state.loading = true;
                    self.catalog_state.last_error = None;
                    spawn_refresh_catalog(self.hwnd, self.catalog_tx.clone());
                }
                self.invalidate();
            }
            UiAction::RefreshExtensionCatalog => {
                if !self.catalog_state.loading {
                    self.catalog_state.loading = true;
                    self.catalog_state.last_error = None;
                    self.catalog_state.status_message = None;
                    spawn_refresh_catalog(self.hwnd, self.catalog_tx.clone());
                    self.invalidate();
                }
            }
            UiAction::InstallCatalogExtension(id) => {
                if self.catalog_state.busy_id.is_some() {
                    return;
                }
                if let Some(entry) = self
                    .catalog_state
                    .catalog
                    .iter()
                    .find(|c| c.id == id)
                    .cloned()
                {
                    let existing = self.catalog_state.installed_by_id(&id);
                    let is_update = existing.is_some();
                    let preserve_enabled = existing.map(|p| p.enabled).unwrap_or(true);
                    self.catalog_state.busy_id = Some(id);
                    self.catalog_state.last_error = None;
                    self.catalog_state.status_message = Some(format!(
                        "Baixando {} v{}...",
                        entry.name, entry.version
                    ));
                    spawn_install_or_update(
                        self.hwnd,
                        self.catalog_tx.clone(),
                        entry,
                        is_update,
                        preserve_enabled,
                    );
                    self.invalidate();
                }
            }
            UiAction::ToggleCatalogPlugin(id) => {
                let mut changed_folder: Option<(String, bool, String)> = None;
                for p in &mut self.catalog_state.installed {
                    if p.id == id {
                        p.enabled = !p.enabled;
                        changed_folder = Some((p.folder_path.clone(), p.enabled, p.name.clone()));
                        break;
                    }
                }
                if let Some((folder_path, now_enabled, name)) = changed_folder {
                    let _ = save_registry(&self.catalog_state.installed);
                    sync_catalog_plugins_into_config(
                        &self.catalog_state.installed,
                        &mut self.config.extensions,
                    );
                    self.save_config();
                    self.webview
                        .set_configured_extensions(self.config.extensions.clone());
                    if now_enabled {
                        self.webview.add_extension_to_active_profiles(&ExtensionConfig {
                            path: folder_path,
                            enabled: true,
                            cached_name: Some(name.clone()),
                            cached_popup: None,
                            cached_options: None,
                        });
                        self.catalog_state.status_message = Some(format!("{name} ativada."));
                    } else {
                        for acc in &mut self.accounts {
                            acc.loaded_extensions.retain(|e| e.path != folder_path);
                        }
                        self.webview.remove_extension_from_active_profiles(&folder_path);
                        self.catalog_state.status_message = Some(format!("{name} desativada."));
                    }
                    sync_desktop_panel_from_installed(&self.catalog_state.installed);
                    self.webview.reload_game_panel();
                    self.reload_all_active_accounts();
                    self.invalidate();
                }
            }
            UiAction::RemoveCatalogPlugin(id) => {
                if let Some(pos) = self.catalog_state.installed.iter().position(|p| p.id == id) {
                    let removed = self.catalog_state.installed.remove(pos);
                    for acc in &mut self.accounts {
                        acc.loaded_extensions
                            .retain(|e| e.path != removed.folder_path);
                    }
                    self.webview
                        .remove_extension_from_active_profiles(&removed.folder_path);
                    let _ = std::fs::remove_dir_all(&removed.folder_path);
                    let _ = save_registry(&self.catalog_state.installed);
                    sync_catalog_plugins_into_config(
                        &self.catalog_state.installed,
                        &mut self.config.extensions,
                    );
                    self.save_config();
                    self.webview
                        .set_configured_extensions(self.config.extensions.clone());
                    sync_desktop_panel_from_installed(&self.catalog_state.installed);
                    self.webview.reload_game_panel();
                    self.reload_all_active_accounts();
                    self.catalog_state.last_error = None;
                    self.catalog_state.status_message =
                        Some(format!("{} desinstalada.", removed.name));
                    self.invalidate();
                }
            }
            UiAction::AddExtensionFolder => {
                if let Some(folder) = pick_extension_folder(self.hwnd) {
                    match parse_extension_manifest(&folder) {
                        Ok(manifest) => {
                            let path_str = folder.to_string_lossy().to_string();
                            let ext_cfg = ExtensionConfig {
                                path: path_str.clone(),
                                enabled: true,
                                cached_name: Some(manifest.name.clone()),
                                cached_popup: manifest.popup_page.clone(),
                                cached_options: manifest.options_page.clone(),
                            };
                            if let Some(existing) = self
                                .config
                                .extensions
                                .iter_mut()
                                .find(|e| e.path.eq_ignore_ascii_case(&path_str))
                            {
                                *existing = ext_cfg.clone();
                            } else {
                                self.config.extensions.push(ext_cfg.clone());
                            }
                            self.save_config();
                            self.webview
                                .set_configured_extensions(self.config.extensions.clone());
                            self.webview.add_extension_to_active_profiles(&ext_cfg);
                            self.inspector_tab = InspectorTab::Extensions;
                            self.invalidate();
                        }
                        Err(err) => {
                            show_error_box(self.hwnd, "Extensão inválida", &err);
                        }
                    }
                }
            }
            UiAction::RemoveExtension(ext_key) => {
                let mut target_path = ext_key.clone();
                for acc in &mut self.accounts {
                    if let Some(found) = acc
                        .loaded_extensions
                        .iter()
                        .find(|e| e.id == ext_key || e.path == ext_key)
                    {
                        target_path = found.path.clone();
                    }
                    acc.loaded_extensions
                        .retain(|e| e.id != ext_key && e.path != ext_key);
                }
                self.config
                    .extensions
                    .retain(|e| e.path != ext_key && e.path != target_path);
                self.save_config();
                self.webview.remove_extension_from_active_profiles(&ext_key);
                if target_path != ext_key {
                    self.webview
                        .remove_extension_from_active_profiles(&target_path);
                }
                self.invalidate();
            }
            UiAction::OpenExtensionPage {
                account_id,
                url,
                title,
            } => {
                let profile_name = self
                    .accounts
                    .iter()
                    .find(|a| a.config.id == account_id)
                    .map(|a| a.config.profile_name.clone());
                if let Some(profile) = profile_name {
                    if let Err(err) =
                        self.webview
                            .open_extension_popup(&profile, &url, &title, self.hwnd)
                    {
                        show_error_box(
                            self.hwnd,
                            "Erro ao abrir extensão",
                            &format!("Não foi possível abrir a página da extensão: {err}"),
                        );
                    }
                }
            }
            UiAction::ToggleAccountIndividual(id) => {
                if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                    acc.config.custom_perf_enabled = !acc.config.custom_perf_enabled;
                    let label = if acc.config.custom_perf_enabled {
                        "Config individual: ATIVADA nesta janela"
                    } else {
                        "Config individual: DESATIVADA (seguindo Global)"
                    };
                    acc.push_history(label);
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::ClearAccountOverrides(id) => {
                if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                    acc.config.custom_perf_enabled = false;
                    acc.config.custom_fps = None;
                    acc.config.custom_zoom_pct = None;
                    acc.config.custom_render_quality = None;
                    acc.config.custom_static_frame_secs = None;
                    acc.config.custom_muted = None;
                    acc.push_history("Overrides individuais limpos (seguindo Global)");
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::StepAccountFps(id, delta) => {
                let fallback = self.config.global_active_fps;
                if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                    let base = acc.config.custom_fps.unwrap_or(fallback);
                    acc.config.custom_perf_enabled = true;
                    acc.config.custom_fps = Some(step_fps(base, delta));
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::StepAccountZoom(id, delta) => {
                let fallback = self.config.global_zoom_pct;
                if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                    let base = acc.config.custom_zoom_pct.unwrap_or(fallback);
                    acc.config.custom_perf_enabled = true;
                    acc.config.custom_zoom_pct = Some(step_zoom(base, delta));
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::StepAccountRenderQuality(id, delta) => {
                let fallback = self.config.global_render_quality;
                if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                    let base = acc.config.custom_render_quality.unwrap_or(fallback);
                    acc.config.custom_perf_enabled = true;
                    acc.config.custom_render_quality = Some(base.step(delta));
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::CycleAccountStaticFrame(id) => {
                let fallback = self.config.global_static_frame_secs;
                if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                    let base = acc.config.custom_static_frame_secs.unwrap_or(fallback);
                    acc.config.custom_perf_enabled = true;
                    acc.config.custom_static_frame_secs = Some(cycle_static_frame_secs(base));
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::ToggleAccountMute(id) => {
                let fallback = self.config.global_muted;
                if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                    let base = acc.config.custom_muted.unwrap_or(fallback);
                    acc.config.custom_perf_enabled = true;
                    acc.config.custom_muted = Some(!base);
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::ApplyPerformanceProfile(profile) => {
                let prev_engine = self.config.engine.clone();
                self.config.apply_profile(profile);
                for acc in &mut self.accounts {
                    acc.config.custom_perf_enabled = false;
                }
                if prev_engine.low_gpu_cache != self.config.engine.low_gpu_cache
                    || prev_engine.optimize_v8_memory != self.config.engine.optimize_v8_memory
                    || prev_engine.disable_engine_audio != self.config.engine.disable_engine_audio
                    || prev_engine.disable_edge_ooui_features
                        != self.config.engine.disable_edge_ooui_features
                    || prev_engine.disable_gpu_msaa != self.config.engine.disable_gpu_msaa
                {
                    self.engine_restart_needed = true;
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::SaveCurrentProfile => {
                let acc_cfgs: Vec<AccountConfig> =
                    self.accounts.iter().map(|a| a.config.clone()).collect();
                self.config.save_current_as_profile(&acc_cfgs);
                if let Some(sel_id) = self.selected_id.as_deref() {
                    if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == sel_id) {
                        acc.push_history("Perfil personalizado salvo (Global + Individuais)");
                    }
                }
                self.save_config();
                self.invalidate();
            }
            UiAction::ApplySavedProfile => {
                let prev_engine = self.config.engine.clone();
                let mut acc_cfgs: Vec<AccountConfig> =
                    self.accounts.iter().map(|a| a.config.clone()).collect();
                if self.config.apply_saved_profile(&mut acc_cfgs) {
                    for (acc, updated) in self.accounts.iter_mut().zip(acc_cfgs.into_iter()) {
                        acc.config = updated;
                    }
                    if prev_engine.low_gpu_cache != self.config.engine.low_gpu_cache
                        || prev_engine.optimize_v8_memory != self.config.engine.optimize_v8_memory
                        || prev_engine.disable_engine_audio
                            != self.config.engine.disable_engine_audio
                        || prev_engine.disable_edge_ooui_features
                            != self.config.engine.disable_edge_ooui_features
                        || prev_engine.disable_gpu_msaa != self.config.engine.disable_gpu_msaa
                    {
                        self.engine_restart_needed = true;
                    }
                    self.save_config();
                    self.sync_account_perf_policies();
                    self.invalidate();
                }
            }
            UiAction::ForceGlobalToAllAccounts => {
                for acc in &mut self.accounts {
                    acc.config.custom_perf_enabled = false;
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::ToggleEcoMode => {
                self.config.eco_mode = !self.config.eco_mode;
                self.config.perf_profile = PerformanceProfile::Custom;
                for acc in &mut self.accounts {
                    acc.config.custom_perf_enabled = false;
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::ToggleGlobalMute => {
                self.config.global_muted = !self.config.global_muted;
                for acc in &mut self.accounts {
                    acc.config.custom_muted = None;
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::ToggleStaticAfkAll => {
                if self.config.global_static_scope == StaticFrameScope::AllWindows
                    && self.config.global_static_frame_secs > 0
                {
                    self.config.global_static_scope = StaticFrameScope::BackgroundOnly;
                } else {
                    if self.config.global_static_frame_secs == 0 {
                        self.config.global_static_frame_secs = 5;
                    }
                    self.config.global_static_scope = StaticFrameScope::AllWindows;
                    self.focused_webview_id = None;
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::CycleGlobalStaticFrame => {
                self.config.global_static_frame_secs =
                    cycle_static_frame_secs(self.config.global_static_frame_secs);
                self.config.perf_profile = PerformanceProfile::Custom;
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::ToggleGlobalStaticScope => {
                self.config.global_static_scope = match self.config.global_static_scope {
                    StaticFrameScope::BackgroundOnly => StaticFrameScope::AllWindows,
                    StaticFrameScope::AllWindows => StaticFrameScope::BackgroundOnly,
                };
                if self.config.global_static_scope == StaticFrameScope::AllWindows {
                    self.focused_webview_id = None;
                }
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::StepGlobalActiveFps(delta) => {
                self.config.global_active_fps = step_fps(self.config.global_active_fps, delta);
                self.config.perf_profile = PerformanceProfile::Custom;
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::StepGlobalBackgroundFps(delta) => {
                self.config.global_background_fps =
                    step_fps(self.config.global_background_fps, delta);
                self.config.perf_profile = PerformanceProfile::Custom;
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::StepGlobalTrayFps(delta) => {
                self.config.global_tray_fps = step_fps(self.config.global_tray_fps, delta);
                self.config.perf_profile = PerformanceProfile::Custom;
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::StepGlobalZoom(delta) => {
                self.config.global_zoom_pct = step_zoom(self.config.global_zoom_pct, delta);
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::StepGlobalRenderQuality(delta) => {
                self.config.global_render_quality = if delta == 0 {
                    self.config.global_render_quality.cycle_next()
                } else {
                    self.config.global_render_quality.step(delta)
                };
                self.config.perf_profile = PerformanceProfile::Custom;
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::ToggleUiAutoMode => {
                self.config.ui_auto_mode = !self.config.ui_auto_mode;
                self.save_config();
                self.recompute_layout();
                self.invalidate();
            }
            UiAction::TogglePeriodicGc => {
                self.config.periodic_gc_enabled = !self.config.periodic_gc_enabled;
                self.save_config();
                self.invalidate();
            }
            UiAction::ToggleStaticSleepHud => {
                self.config.static_sleep_hud = !self.config.static_sleep_hud;
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::ToggleEngineLowGpuCache => {
                self.config.engine.low_gpu_cache = !self.config.engine.low_gpu_cache;
                self.engine_restart_needed = true;
                self.save_config();
                self.invalidate();
            }
            UiAction::ToggleEngineEcoWebGl => {
                self.config.engine.eco_webgl_context = !self.config.engine.eco_webgl_context;
                self.save_config();
                self.sync_account_perf_policies();
                self.invalidate();
            }
            UiAction::ToggleEngineOptimizeV8 => {
                self.config.engine.optimize_v8_memory = !self.config.engine.optimize_v8_memory;
                self.engine_restart_needed = true;
                self.save_config();
                self.invalidate();
            }
            UiAction::ToggleEngineDisableAudio => {
                self.config.engine.disable_engine_audio = !self.config.engine.disable_engine_audio;
                self.engine_restart_needed = true;
                self.save_config();
                self.invalidate();
            }
            UiAction::ToggleEngineDisableEdgeOoui => {
                self.config.engine.disable_edge_ooui_features =
                    !self.config.engine.disable_edge_ooui_features;
                self.engine_restart_needed = true;
                self.save_config();
                self.invalidate();
            }
            UiAction::ToggleEngineDisableGpuMsaa => {
                self.config.engine.disable_gpu_msaa = !self.config.engine.disable_gpu_msaa;
                self.engine_restart_needed = true;
                self.save_config();
                self.invalidate();
            }
            UiAction::ToggleAutoTrimRam => {
                self.config.auto_trim_ram_enabled = !self.config.auto_trim_ram_enabled;
                self.save_config();
                self.invalidate();
            }
            UiAction::TrimAllWorkingSets => {
                let ids: Vec<String> = self
                    .accounts
                    .iter()
                    .filter(|a| a.status == AccountStatus::Online)
                    .map(|a| a.config.id.clone())
                    .collect();
                for id in ids {
                    self.webview.collect_garbage(&id);
                }
                let trimmed = self.monitor.trim_working_sets(&self.latest_snapshot);
                log_info(&format!(
                    "Trim RAM (GC + EmptyWorkingSet) executado em {trimmed} processos"
                ));
                for acc in &mut self.accounts {
                    if acc.status == AccountStatus::Online {
                        acc.push_history("GC + Trim RAM executado");
                    }
                }
                self.invalidate();
            }
            UiAction::GlobalGcAll => {
                let ids: Vec<String> = self
                    .accounts
                    .iter()
                    .filter(|a| a.status == AccountStatus::Online)
                    .map(|a| a.config.id.clone())
                    .collect();
                for id in ids {
                    self.collect_garbage_by_id(&id);
                }
            }
            UiAction::GlobalReloadAll => {
                self.reload_all_active_accounts();
                self.invalidate();
            }
            UiAction::MinimizeToTray => {
                self.tray.hide_to_tray();
                self.recompute_layout();
                self.sync_account_perf_policies();
            }
        }
    }

    fn reload_all_active_accounts(&mut self) {
        let ids: Vec<String> = self
            .accounts
            .iter()
            .filter(|a| a.status == AccountStatus::Online)
            .map(|a| a.config.id.clone())
            .collect();
        for id in ids {
            self.webview.reload_account(&id);
            if let Some(acc) = self.accounts.iter_mut().find(|a| a.config.id == id) {
                acc.push_history("Recarga global disparada");
            }
        }
    }

    fn handle_catalog_events(&mut self) {
        while let Ok(ev) = self.catalog_rx.try_recv() {
            match ev {
                CatalogEvent::CatalogLoaded(res) => {
                    self.catalog_state.loading = false;
                    match res {
                        Ok(list) => {
                            self.catalog_state.catalog = list;
                            self.catalog_state.last_error = None;
                        }
                        Err(err) => {
                            self.catalog_state.last_error = Some(err);
                        }
                    }
                }
                CatalogEvent::PluginInstalled {
                    plugin_id,
                    is_update,
                    result,
                } => {
                    self.catalog_state.busy_id = None;
                    match result {
                        Ok(plugin) => {
                            for acc in &mut self.accounts {
                                acc.loaded_extensions
                                    .retain(|e| e.path != plugin.folder_path);
                            }
                            self.webview
                                .remove_extension_from_active_profiles(&plugin.folder_path);
                            self.catalog_state
                                .installed
                                .retain(|p| p.id != plugin_id);
                            let folder = plugin.folder_path.clone();
                            let enabled = plugin.enabled;
                            let name = plugin.name.clone();
                            let version = plugin.version.clone();
                            self.catalog_state.installed.push(plugin);
                            self.catalog_state
                                .installed
                                .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                            let _ = save_registry(&self.catalog_state.installed);
                            sync_catalog_plugins_into_config(
                                &self.catalog_state.installed,
                                &mut self.config.extensions,
                            );
                            self.save_config();
                            self.webview
                                .set_configured_extensions(self.config.extensions.clone());
                            if enabled {
                                self.webview.add_extension_to_active_profiles(&ExtensionConfig {
                                    path: folder,
                                    enabled: true,
                                    cached_name: Some(name.clone()),
                                    cached_popup: None,
                                    cached_options: None,
                                });
                            }
                            sync_desktop_panel_from_installed(&self.catalog_state.installed);
                            self.webview.reload_game_panel();
                            self.reload_all_active_accounts();
                            self.catalog_state.last_error = None;
                            self.catalog_state.status_message = Some(if is_update {
                                format!("{name} atualizada para v{version}!")
                            } else {
                                format!("{name} v{version} instalada!")
                            });
                        }
                        Err(err) => {
                            self.catalog_state.status_message = None;
                            self.catalog_state.last_error = Some(err);
                        }
                    }
                }
            }
        }
        self.invalidate();
    }

    fn on_timer(&mut self) {
        self.webview.request_process_snapshot();
        self.global_telemetry = self
            .monitor
            .update(&mut self.accounts, &self.latest_snapshot);
        if self.global_samples.len() >= MAX_TELEMETRY_SAMPLES {
            self.global_samples.pop_front();
        }
        self.global_samples.push_back(TelemetrySample {
            ram_mb: self.global_telemetry.total_ram_mb,
            cpu_pct: self.global_telemetry.total_cpu_pct,
        });
        self.sync_account_perf_policies();

        let active_count = self.accounts.iter().filter(|a| a.status.is_active()).count();
        self.tray
            .update_tooltip(active_count, self.global_telemetry.total_ram_mb);

        // Optional lightweight V8 GC (does NOT reload the page).
        if self.config.periodic_gc_enabled
            && self.last_gc_tick.elapsed()
                >= Duration::from_secs(self.config.periodic_gc_interval_secs)
        {
            self.last_gc_tick = Instant::now();
            let active_ids: Vec<String> = self
                .accounts
                .iter()
                .filter(|a| a.status == AccountStatus::Online)
                .map(|a| a.config.id.clone())
                .collect();
            for id in active_ids {
                self.webview.collect_garbage(&id);
            }
        }

        // Optional Windows Working Set trim every 5 min (never reloads pages).
        if self.config.auto_trim_ram_enabled && self.last_trim_tick.elapsed() >= Duration::from_secs(300) {
            self.last_trim_tick = Instant::now();
            let _ = self.monitor.trim_working_sets(&self.latest_snapshot);
        }

        // Optional per-account auto-optimize (strictly OFF by default).
        let now = Instant::now();
        let to_auto_opt: Vec<(String, u32)> = self
            .accounts
            .iter()
            .filter_map(|acc| {
                if acc.status == AccountStatus::Online
                    && acc.config.auto_optimize_enabled
                    && acc.ram_ws_mb >= acc.config.auto_optimize_threshold_mb as f32
                {
                    let cooled_down = self
                        .last_auto_opt_by_acc
                        .get(&acc.config.id)
                        .map_or(true, |t| now.duration_since(*t) >= AUTO_OPTIMIZE_COOLDOWN);
                    if cooled_down {
                        return Some((acc.config.id.clone(), acc.config.auto_optimize_threshold_mb));
                    }
                }
                None
            })
            .collect();

        for (id, threshold_mb) in to_auto_opt {
            self.last_auto_opt_by_acc.insert(id.clone(), now);
            self.optimize_account_by_id(
                &id,
                &format!("Auto-otimização (> {threshold_mb} MB)"),
            );
        }

        if !self.tray.is_in_tray() {
            self.invalidate();
        }
    }

    fn show_account_context_menu(&mut self, account_id: &str, client_x: i32, client_y: i32) {
        let Some(acc) = self.accounts.iter().find(|a| a.config.id == account_id) else {
            return;
        };
        let is_active = acc.status.is_active();
        let Ok(hmenu) = (unsafe { CreatePopupMenu() }) else {
            return;
        };

        unsafe {
            let _ = AppendMenuW(hmenu, MF_STRING, CTX_FOCUS, w!("Alternar Foco / Grade"));
            let _ = AppendMenuW(
                hmenu,
                MF_STRING,
                CTX_TOGGLE_POWER,
                if is_active { w!("Desligar") } else { w!("Ligar") },
            );
            if is_active {
                let _ = AppendMenuW(hmenu, MF_STRING, CTX_OPTIMIZE, w!("Otimizar (recriar)"));
                let _ = AppendMenuW(hmenu, MF_STRING, CTX_LIGHT_GC, w!("GC Leve (sem reload)"));
            }
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(hmenu, MF_STRING, CTX_EDIT, w!("Editar conta"));
            let _ = AppendMenuW(hmenu, MF_STRING, CTX_DELETE, w!("Excluir conta"));

            let mut pt = POINT {
                x: client_x,
                y: client_y,
            };
            let _ = ClientToScreen(self.hwnd, &mut pt);
            let cmd = TrackPopupMenu(
                hmenu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                None,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(hmenu);

            let id = account_id.to_string();
            match cmd.0 as usize {
                CTX_FOCUS => self.dispatch_action(UiAction::FocusAccount(id)),
                CTX_TOGGLE_POWER => self.dispatch_action(UiAction::TogglePower(id)),
                CTX_OPTIMIZE => self.dispatch_action(UiAction::OptimizeAccount(id)),
                CTX_LIGHT_GC => self.dispatch_action(UiAction::LightGcAccount(id)),
                CTX_EDIT => self.dispatch_action(UiAction::EditAccountDialog(id)),
                CTX_DELETE => self.dispatch_action(UiAction::DeleteAccount(id)),
                _ => {}
            }
        }
    }

    fn handle_shortcut(&mut self, vk: u32) -> bool {
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let alt = unsafe { GetKeyState(VK_MENU.0 as i32) } < 0;

        if alt && (b'1'..=b'9').contains(&(vk as u8)) {
            let idx = (vk as u8 - b'1') as usize;
            if let Some(acc) = self.accounts.get(idx) {
                let id = acc.config.id.clone();
                self.selected_id = Some(id);
                self.inspector_tab = InspectorTab::Account;
                self.config.layout_mode = LayoutMode::Focus;
                self.save_config();
                self.recompute_layout();
                self.sync_account_perf_policies();
                self.push_selected_account_to_panel();
                self.invalidate();
                return true;
            }
        }

        if ctrl {
            match vk as u8 {
                b'G' => {
                    let next = if self.config.layout_mode == LayoutMode::Focus {
                        LayoutMode::Grid
                    } else {
                        LayoutMode::Focus
                    };
                    self.dispatch_action(UiAction::SetLayoutMode(next));
                    return true;
                }
                b'B' => {
                    self.dispatch_action(UiAction::ToggleSidebar);
                    return true;
                }
                b'I' => {
                    self.dispatch_action(UiAction::ToggleInspector);
                    return true;
                }
                b'M' => {
                    self.dispatch_action(UiAction::ToggleGamePanel);
                    return true;
                }
                b'N' => {
                    self.dispatch_action(UiAction::AddAccountDialog);
                    return true;
                }
                b'Q' => {
                    self.force_exit = true;
                    unsafe {
                        let _ = DestroyWindow(self.hwnd);
                    }
                    return true;
                }
                _ => {}
            }
        }

        false
    }
}

fn lparam_point(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam.0 & 0xFFFF) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            mmi.ptMinTrackSize.x = 860;
            mmi.ptMinTrackSize.y = 560;
            LRESULT(0)
        }
        WM_SIZE => {
            state.recompute_layout();
            state.invalidate();
            LRESULT(0)
        }
        WM_PAINT => {
            state.ui.paint(
                hwnd,
                &state.accounts,
                state.selected_id.as_deref(),
                &state.current_layout,
                &state.config,
                state.inspector_tab,
                &state.catalog_state,
                &state.global_telemetry,
                &state.global_samples,
                state.engine_restart_needed,
            );
            LRESULT(0)
        }
        WM_ACTIVATE => {
            let active = (wparam.0 & 0xFFFF) as u32 != WA_INACTIVE;
            state.app_window_active = active;
            if !active {
                state.focused_webview_id = None;
            }
            state.sync_account_perf_policies();
            state.invalidate();
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16 as i16) as i32;
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = ScreenToClient(hwnd, &mut pt);
            if state.current_layout.inspector_rect.contains(pt.x, pt.y)
                && state.ui.scroll_inspector(-delta / 3)
            {
                state.invalidate();
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !state.mouse_tracked {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                state.mouse_tracked = true;
            }
            let (x, y) = lparam_point(lparam);
            if state.ui.set_hover(x, y) {
                state.invalidate();
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            state.mouse_tracked = false;
            if state.ui.set_hover(-1, -1) {
                state.invalidate();
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            if state.focused_webview_id.take().is_some() {
                state.sync_account_perf_policies();
                state.invalidate();
            }
            let (x, y) = lparam_point(lparam);
            if let Some(action) = state.ui.hit_test(x, y) {
                state.dispatch_action(action);
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let (x, y) = lparam_point(lparam);
            if let Some(UiAction::SelectAccount(id)) = state.ui.hit_test(x, y) {
                state.selected_id = Some(id.clone());
                state.push_selected_account_to_panel();
                state.invalidate();
                state.show_account_context_menu(&id, x, y);
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if state.handle_shortcut(wparam.0 as u32) {
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_SYSCOMMAND => {
            if (wparam.0 & 0xFFF0) as u32 == SC_MINIMIZE && state.config.minimize_to_tray {
                state.tray.hide_to_tray();
                state.recompute_layout();
                state.sync_account_perf_policies();
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_CLOSE => {
            if state.config.minimize_to_tray_on_close && !state.force_exit {
                state.tray.hide_to_tray();
                state.recompute_layout();
                state.sync_account_perf_policies();
            } else {
                state.webview.close_all();
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            match state.tray.handle_tray_message(lparam) {
                TrayCommand::Restore => {
                    state.recompute_layout();
                    state.sync_account_perf_policies();
                    state.invalidate();
                }
                TrayCommand::OptimizeGcAll => {
                    let ids: Vec<String> = state
                        .accounts
                        .iter()
                        .filter(|a| a.status == AccountStatus::Online)
                        .map(|a| a.config.id.clone())
                        .collect();
                    for id in ids {
                        state.collect_garbage_by_id(&id);
                    }
                }
                TrayCommand::Exit => {
                    state.force_exit = true;
                    state.webview.close_all();
                    let _ = DestroyWindow(hwnd);
                }
                TrayCommand::None => {}
            }
            LRESULT(0)
        }
        WM_APP_WEBVIEW_EVENT => {
            state.handle_webview_events();
            LRESULT(0)
        }
        WM_APP_CATALOG_EVENT => {
            state.handle_catalog_events();
            LRESULT(0)
        }
        WM_APP_ACTIVATE_EXISTING => {
            state.tray.restore_from_tray();
            state.sync_account_perf_policies();
            state.invalidate();
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_TELEMETRY_ID {
                state.on_timer();
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(Some(hwnd), TIMER_TELEMETRY_ID);
            state.webview.close_all();
            state.save_config();
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let boxed_ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut AppState;
            if !boxed_ptr.is_null() {
                drop(Box::from_raw(boxed_ptr));
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    let Some(_single_instance) = SingleInstanceGuard::acquire() else {
        return;
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = SetCurrentProcessExplicitAppUserModelID(w!("IdleNav.Desktop.App"));
    }
    let _com = ComGuard::new();
    let _job = JobGuard::new();

    log_info("IdleNav iniciando...");
    let config = AppConfig::load();
    let ui = match UiRenderer::new() {
        Ok(u) => u,
        Err(err) => {
            log_info(&format!("Falha ao iniciar Direct2D/DirectWrite: {err}"));
            show_error_box(
                HWND::default(),
                "Erro de Inicialização",
                &format!("Não foi possível inicializar Direct2D/DirectWrite: {err}"),
            );
            return;
        }
    };

    let hinstance = unsafe { GetModuleHandleW(PCWSTR::null()) }
        .map(HINSTANCE::from)
        .unwrap_or_default();
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() };
    let small_icon = create_app_icon(16);
    let big_icon = create_app_icon(32);

    let cls = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(main_wnd_proc),
        hInstance: hinstance,
        hIcon: big_icon.unwrap_or_default(),
        hIconSm: small_icon.unwrap_or_default(),
        hCursor: cursor,
        lpszClassName: MAIN_CLASS_NAME,
        ..Default::default()
    };

    unsafe {
        RegisterClassExW(&cls);
    }

    let hwnd = match unsafe {
        CreateWindowExW(
            WS_EX_APPWINDOW,
            MAIN_CLASS_NAME,
            w!("IdleNav — Multi-Account Browser"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1360,
            820,
            None,
            None,
            Some(hinstance),
            None,
        )
    } {
        Ok(h) => h,
        Err(err) => {
            log_info(&format!("Falha ao criar janela principal: {err}"));
            return;
        }
    };

    let dark_mode = BOOL::from(true);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_mode as *const BOOL) as *const c_void,
            size_of::<BOOL>() as u32,
        );
        if let Some(icon) = small_icon {
            let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(icon.0 as isize)));
        }
        if let Some(icon) = big_icon {
            let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(icon.0 as isize)));
        }
    }

    let app_state = Box::new(AppState::new(hwnd, config, ui));
    let state_ptr = Box::into_raw(app_state);

    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetTimer(Some(hwnd), TIMER_TELEMETRY_ID, TELEMETRY_INTERVAL_MS, None);
        let _ = InvalidateRect(Some(hwnd), None, false);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if let Some(icon) = small_icon {
            let _ = DestroyIcon(icon);
        }
        if let Some(icon) = big_icon {
            let _ = DestroyIcon(icon);
        }
    }

    log_info("IdleNav encerrado.");
}
