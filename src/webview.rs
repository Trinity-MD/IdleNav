use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};

use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2, ICoreWebView2Controller,
    ICoreWebView2Controller2, ICoreWebView2Environment, ICoreWebView2Environment10,
    ICoreWebView2Environment13, ICoreWebView2Environment8, ICoreWebView2EnvironmentOptions,
    ICoreWebView2FrameInfo2, ICoreWebView2Profile7, ICoreWebView2_13, ICoreWebView2_20,
    ICoreWebView2_3, ICoreWebView2_8, COREWEBVIEW2_COLOR, COREWEBVIEW2_FRAME_KIND,
    COREWEBVIEW2_FRAME_KIND_MAIN_FRAME, COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
    COREWEBVIEW2_PROCESS_FAILED_KIND,
    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
    COREWEBVIEW2_PROCESS_FAILED_KIND_UTILITY_PROCESS_EXITED, COREWEBVIEW2_PROCESS_KIND,
    COREWEBVIEW2_PROCESS_KIND_BROWSER, COREWEBVIEW2_PROCESS_KIND_GPU,
    COREWEBVIEW2_PROCESS_KIND_RENDERER, COREWEBVIEW2_PROCESS_KIND_UTILITY,
};
use webview2_com::{
    take_pwstr, AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    BrowserExtensionRemoveCompletedHandler, CallDevToolsProtocolMethodCompletedHandler,
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, ExecuteScriptCompletedHandler,
    FocusChangedEventHandler, GetProcessExtendedInfosCompletedHandler,
    NavigationCompletedEventHandler, ProcessFailedEventHandler,
    ProfileAddBrowserExtensionCompletedHandler, ProfileGetBrowserExtensionsCompletedHandler,
    WebMessageReceivedEventHandler,
};
use windows::Win32::Foundation::{COLORREF, E_FAIL, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::CreateSolidBrush;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect,
    GetWindowLongPtrW, GetWindowRect, IsWindow, LoadCursorW, PostMessageW, RegisterClassExW,
    SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindow, CREATESTRUCTW, CW_USEDEFAULT,
    GWLP_USERDATA, HWND_BOTTOM, HWND_TOP, IDC_ARROW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOW, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_NCCREATE, WM_NCDESTROY, WM_SIZE, WNDCLASSEXW,
    WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows_core::{Interface, PCWSTR, PWSTR};

use crate::config::{
    app_data_dir, ensure_app_dirs, parse_extension_manifest, webview_data_dir, ExtensionConfig,
};
use crate::extensions_catalog::PANEL_EMPTY_HTML;
use crate::monitor::{WebViewProcInfo, WebViewProcKind, WebViewProcessSnapshot};
use crate::state::LoadedExtensionInfo;
use crate::ui::layout::Rect;

pub const WM_APP_WEBVIEW_EVENT: u32 = WM_APP + 102;

const CONTAINER_CLASS_NAME: &str = "IdleNavWebViewContainer";
const POPOUT_CLASS_NAME: &str = "IdleNavPopoutWindow";
const EXT_POPUP_CLASS_NAME: &str = "IdleNavExtPopupWindow";

/// Dark background (#0D0F14) in Win32 COLORREF (0x00BBGGRR) and WebView2 ARGB.
const DARK_BG_COLORREF: COLORREF = COLORREF(0x0014_0F0D);
const DARK_BG_WEBVIEW: COREWEBVIEW2_COLOR = COREWEBVIEW2_COLOR {
    A: 255,
    R: 0x0D,
    G: 0x0F,
    B: 0x14,
};

const KEEP_ALIVE_SCRIPT: &str = include_str!("keep_alive.js");

static REGISTER_CLASSES_ONCE: Once = Once::new();

#[derive(Debug, Clone)]
pub enum WebViewEvent {
    EnvironmentReady,
    EnvironmentFailed(String),
    AccountReady {
        account_id: String,
        frame_id: Option<u32>,
        browser_pid: Option<u32>,
        history_msg: String,
    },
    AccountFailed {
        account_id: String,
        error: String,
    },
    AccountProcessFailed {
        account_id: String,
        reason: String,
    },
    ExtensionLoaded {
        account_id: String,
        ext: LoadedExtensionInfo,
    },
    ExtensionLoadError {
        account_id: String,
        path: String,
        error: String,
    },
    HistoryNote {
        account_id: String,
        message: String,
    },
    AccountFocused {
        account_id: String,
    },
    AccountLostFocus {
        account_id: String,
    },
    AccountWebMessage {
        account_id: String,
        payload: String,
    },
    GamePanelReady,
    GamePanelCloseRequested,
    ProcessSnapshot(WebViewProcessSnapshot),
}

#[derive(Clone)]
struct EventSink {
    queue: Arc<Mutex<VecDeque<WebViewEvent>>>,
    main_hwnd_raw: isize,
}

impl EventSink {
    fn new(main_hwnd: HWND) -> Self {
        Self {
            queue: Arc::new(Mutex::new(VecDeque::new())),
            main_hwnd_raw: main_hwnd.0 as isize,
        }
    }

    fn emit(&self, event: WebViewEvent) {
        if let Ok(mut q) = self.queue.lock() {
            q.push_back(event);
        }
        let hwnd = HWND(self.main_hwnd_raw as *mut c_void);
        if !hwnd.0.is_null() {
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_APP_WEBVIEW_EVENT, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn drain(&self) -> Vec<WebViewEvent> {
        match self.queue.lock() {
            Ok(mut q) => q.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AccountInitPolicy {
    pub target_fps: u32,
    pub zoom_pct: u32,
    pub render_quality_height: u32,
    pub eco_webgl: bool,
    pub static_interval_ms: u32,
    pub preserve_buffer: bool,
    pub muted: bool,
    pub panel_open: bool,
}

impl Default for AccountInitPolicy {
    fn default() -> Self {
        Self {
            target_fps: 10,
            zoom_pct: 100,
            render_quality_height: 360,
            eco_webgl: true,
            static_interval_ms: 0,
            preserve_buffer: false,
            muted: true,
            panel_open: false,
        }
    }
}

struct AccountRuntimeEntry {
    generation: u64,
    container_hwnd: HWND,
    controller: Rc<RefCell<Option<ICoreWebView2Controller>>>,
    webview: Option<ICoreWebView2>,
    process_failed_token: Option<i64>,
    nav_completed_token: Option<i64>,
    got_focus_token: Option<i64>,
    lost_focus_token: Option<i64>,
    web_message_token: Option<i64>,
    target_fps: Rc<Cell<u32>>,
    zoom_pct: Rc<Cell<u32>>,
    render_quality_height: Rc<Cell<u32>>,
    eco_webgl: Rc<Cell<bool>>,
    static_interval_ms: Rc<Cell<u32>>,
    preserve_buffer: Rc<Cell<bool>>,
    muted: Rc<Cell<bool>>,
    panel_open: Rc<Cell<bool>>,
    popout_hwnd: Rc<Cell<isize>>,
    detached: Arc<AtomicBool>,
}

struct PopoutWindowData {
    account_id: String,
    main_hwnd: HWND,
    container_hwnd: HWND,
    controller: Rc<RefCell<Option<ICoreWebView2Controller>>>,
    detached: Arc<AtomicBool>,
    popout_hwnd_cell: Rc<Cell<isize>>,
    events: EventSink,
}

struct ExtensionPopupData {
    controller: Rc<RefCell<Option<ICoreWebView2Controller>>>,
}

/// Manages the shared WebView2 environment, per-account isolated profiles,
/// always-active keep-alive injection, extensions, popouts, and process telemetry.
///
/// Must be owned and called exclusively on the STA UI thread.
pub struct WebViewManager {
    main_hwnd: HWND,
    events: EventSink,
    env: Rc<RefCell<Option<ICoreWebView2Environment>>>,
    accounts: Rc<RefCell<HashMap<String, AccountRuntimeEntry>>>,
    configured_extensions: Rc<RefCell<Vec<ExtensionConfig>>>,
    ext_path_to_id: Rc<RefCell<HashMap<String, String>>>,
    extension_popups: Rc<RefCell<Vec<isize>>>,
    panel_container_hwnd: Option<HWND>,
    panel_controller: Rc<RefCell<Option<ICoreWebView2Controller>>>,
    panel_webview: Rc<RefCell<Option<ICoreWebView2>>>,
    panel_ready: Rc<Cell<bool>>,
    panel_creating: Rc<Cell<bool>>,
    panel_rect: Rc<Cell<Rect>>,
    panel_visible: Rc<Cell<bool>>,
    next_generation: u64,
}

impl WebViewManager {
    pub fn new(main_hwnd: HWND, extensions: Vec<ExtensionConfig>) -> Self {
        ensure_window_classes();
        Self {
            main_hwnd,
            events: EventSink::new(main_hwnd),
            env: Rc::new(RefCell::new(None)),
            accounts: Rc::new(RefCell::new(HashMap::new())),
            configured_extensions: Rc::new(RefCell::new(extensions)),
            ext_path_to_id: Rc::new(RefCell::new(HashMap::new())),
            extension_popups: Rc::new(RefCell::new(Vec::new())),
            panel_container_hwnd: None,
            panel_controller: Rc::new(RefCell::new(None)),
            panel_webview: Rc::new(RefCell::new(None)),
            panel_ready: Rc::new(Cell::new(false)),
            panel_creating: Rc::new(Cell::new(false)),
            panel_rect: Rc::new(Cell::new(Rect::default())),
            panel_visible: Rc::new(Cell::new(false)),
            next_generation: 1,
        }
    }

    /// Creates the single shared `ICoreWebView2Environment` asynchronously with
    /// background-throttling disabled, optional engine caps, and browser extensions enabled.
    pub fn init_environment(&mut self, browser_args: &str) -> windows_core::Result<()> {
        let _ = ensure_app_dirs();
        let data_dir = webview_data_dir();
        let data_dir_w = to_wide(&data_dir.to_string_lossy());

        let opts = CoreWebView2EnvironmentOptions::default();
        unsafe {
            opts.set_additional_browser_arguments(browser_args.to_string());
            opts.set_are_browser_extensions_enabled(true);
        }
        let env_opts: ICoreWebView2EnvironmentOptions = opts.into();

        let env_slot = Rc::clone(&self.env);
        let events = self.events.clone();
        let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |res, env_opt| {
                match res {
                    Ok(()) => {
                        if let Some(env) = env_opt {
                            *env_slot.borrow_mut() = Some(env);
                            events.emit(WebViewEvent::EnvironmentReady);
                        } else {
                            events.emit(WebViewEvent::EnvironmentFailed(
                                "WebView2 Runtime retornou ambiente nulo.".to_string(),
                            ));
                        }
                    }
                    Err(err) => {
                        events.emit(WebViewEvent::EnvironmentFailed(format!(
                            "Falha ao iniciar WebView2 Runtime: {err}"
                        )));
                    }
                }
                Ok(())
            },
        ));

        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(data_dir_w.as_ptr()),
                &env_opts,
                &handler,
            )
        }
    }

    pub fn is_env_ready(&self) -> bool {
        self.env.borrow().is_some()
    }

    pub fn drain_events(&self) -> Vec<WebViewEvent> {
        self.events.drain()
    }

    pub fn set_configured_extensions(&mut self, extensions: Vec<ExtensionConfig>) {
        *self.configured_extensions.borrow_mut() = extensions;
    }

    /// Starts an isolated WebView2 controller/profile for `account_id` inside `parent_hwnd`.
    pub fn start_account(
        &mut self,
        account_id: &str,
        profile_name: &str,
        url: &str,
        parent_hwnd: HWND,
        rect: Rect,
        init: AccountInitPolicy,
    ) -> windows_core::Result<()> {
        self.stop_account(account_id);

        let env = self
            .env
            .borrow()
            .clone()
            .ok_or_else(|| windows_core::Error::new(E_FAIL, "WebView2 environment not ready"))?;

        let container_hwnd = create_container_window(parent_hwnd, rect)?;

        let generation = self.next_generation;
        self.next_generation = self.next_generation.wrapping_add(1).max(1);

        let controller_cell = Rc::new(RefCell::new(None));
        let target_fps_cell = Rc::new(Cell::new(init.target_fps));
        let zoom_pct_cell = Rc::new(Cell::new(init.zoom_pct.clamp(50, 150)));
        let quality_height_cell = Rc::new(Cell::new(init.render_quality_height));
        let eco_webgl_cell = Rc::new(Cell::new(init.eco_webgl));
        let static_ms_cell = Rc::new(Cell::new(init.static_interval_ms));
        let preserve_buf_cell = Rc::new(Cell::new(init.preserve_buffer));
        let muted_cell = Rc::new(Cell::new(init.muted));
        let panel_open_cell = Rc::new(Cell::new(init.panel_open));
        {
            let mut map = self.accounts.borrow_mut();
            map.insert(
                account_id.to_string(),
                AccountRuntimeEntry {
                    generation,
                    container_hwnd,
                    controller: Rc::clone(&controller_cell),
                    webview: None,
                    process_failed_token: None,
                    nav_completed_token: None,
                    got_focus_token: None,
                    lost_focus_token: None,
                    web_message_token: None,
                    target_fps: Rc::clone(&target_fps_cell),
                    zoom_pct: Rc::clone(&zoom_pct_cell),
                    render_quality_height: Rc::clone(&quality_height_cell),
                    eco_webgl: Rc::clone(&eco_webgl_cell),
                    static_interval_ms: Rc::clone(&static_ms_cell),
                    preserve_buffer: Rc::clone(&preserve_buf_cell),
                    muted: Rc::clone(&muted_cell),
                    panel_open: Rc::clone(&panel_open_cell),
                    popout_hwnd: Rc::new(Cell::new(0)),
                    detached: Arc::new(AtomicBool::new(false)),
                },
            );
        }

        let env10: ICoreWebView2Environment10 = env.cast()?;
        let ctrl_opts = unsafe { env10.CreateCoreWebView2ControllerOptions()? };
        let profile_w = to_wide(profile_name);
        unsafe {
            ctrl_opts.SetProfileName(PCWSTR(profile_w.as_ptr()))?;
        }

        let account_id_owned = account_id.to_string();
        let profile_owned = profile_name.to_string();
        let url_owned = url.to_string();
        let accounts_ref = Rc::clone(&self.accounts);
        let extensions_ref = Rc::clone(&self.configured_extensions);
        let ext_map_ref = Rc::clone(&self.ext_path_to_id);
        let events = self.events.clone();

        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |res, ctrl_opt| {
                on_account_controller_created(
                    res,
                    ctrl_opt,
                    &account_id_owned,
                    generation,
                    &profile_owned,
                    &url_owned,
                    container_hwnd,
                    &accounts_ref,
                    &extensions_ref,
                    &ext_map_ref,
                    &events,
                );
                Ok(())
            },
        ));

        let create_res = unsafe {
            env10.CreateCoreWebView2ControllerWithOptions(container_hwnd, &ctrl_opts, &handler)
        };
        if let Err(err) = create_res {
            self.stop_account(account_id);
            return Err(err);
        }

        Ok(())
    }

    pub fn stop_account(&mut self, account_id: &str) {
        let entry_opt = self.accounts.borrow_mut().remove(account_id);
        if let Some(entry) = entry_opt {
            cleanup_account_entry(entry, self.main_hwnd);
        }
    }

    pub fn reload_account(&self, account_id: &str) {
        let webview = self
            .accounts
            .borrow()
            .get(account_id)
            .and_then(|e| e.webview.clone());
        if let Some(wv) = webview {
            unsafe {
                let _ = wv.Reload();
            }
        }
    }

    pub fn navigate_home(&self, account_id: &str, url: &str) {
        let webview = self
            .accounts
            .borrow()
            .get(account_id)
            .and_then(|e| e.webview.clone());
        if let Some(wv) = webview {
            let url_w = to_wide(url);
            unsafe {
                let _ = wv.Navigate(PCWSTR(url_w.as_ptr()));
            }
        }
    }

    /// Manually destroys and recreates the account's WebView2 controller/renderer
    /// with the same isolated profile and target URL to reclaim memory.
    pub fn optimize_account(
        &mut self,
        account_id: &str,
        profile_name: &str,
        url: &str,
        parent_hwnd: HWND,
        rect: Rect,
        init: AccountInitPolicy,
    ) -> windows_core::Result<()> {
        self.stop_account(account_id);
        self.events.emit(WebViewEvent::HistoryNote {
            account_id: account_id.to_string(),
            message: "Otimização manual: processo WebView2 reiniciado".to_string(),
        });
        self.start_account(account_id, profile_name, url, parent_hwnd, rect, init)
    }

    /// Triggers V8 heap garbage collection via CDP without reloading the page.
    pub fn collect_garbage(&self, account_id: &str) -> bool {
        let webview = self
            .accounts
            .borrow()
            .get(account_id)
            .and_then(|e| e.webview.clone());
        let Some(wv) = webview else {
            return false;
        };

        let method_w = to_wide("HeapProfiler.collectGarbage");
        let params_w = to_wide("{}");
        let handler =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_res, _json| Ok(())));
        unsafe {
            wv.CallDevToolsProtocolMethod(
                PCWSTR(method_w.as_ptr()),
                PCWSTR(params_w.as_ptr()),
                &handler,
            )
            .is_ok()
        }
    }

    /// Updates the in-page `requestAnimationFrame` target FPS for an active account.
    /// `0` means native 60 FPS VSync; `> 0` paces `rAF` to that FPS to cut GPU/CPU usage.
    pub fn set_account_target_fps(&self, account_id: &str, fps: u32) {
        let (fps_cell, wv_opt) = {
            let map = self.accounts.borrow();
            let Some(entry) = map.get(account_id) else {
                return;
            };
            (Rc::clone(&entry.target_fps), entry.webview.clone())
        };

        if fps_cell.get() == fps {
            return;
        }
        fps_cell.set(fps);

        if let Some(wv) = wv_opt {
            apply_target_fps_script(&wv, fps);
        }
    }

    /// Updates the WebView2 controller zoom factor (`50..=150` %).
    pub fn set_account_zoom(&self, account_id: &str, zoom_pct: u32) {
        let clamped = zoom_pct.clamp(50, 150);
        let (zoom_cell, ctrl_cell) = {
            let map = self.accounts.borrow();
            let Some(entry) = map.get(account_id) else {
                return;
            };
            (Rc::clone(&entry.zoom_pct), Rc::clone(&entry.controller))
        };

        if zoom_cell.get() == clamped {
            return;
        }
        zoom_cell.set(clamped);

        let ctrl_opt = ctrl_cell.borrow().clone();
        if let Some(ctrl) = ctrl_opt {
            unsafe {
                let _ = ctrl.SetZoomFactor(clamped as f64 / 100.0);
            }
        }
    }

    /// Updates the in-page WebGL backing target resolution height (`0` = Native, `144..=1080`)
    /// and low-power / no-MSAA flag.
    pub fn set_account_render_quality(
        &self,
        account_id: &str,
        height_px: u32,
        eco_webgl: bool,
    ) {
        let (q_cell, eco_cell, wv_opt) = {
            let map = self.accounts.borrow();
            let Some(entry) = map.get(account_id) else {
                return;
            };
            (
                Rc::clone(&entry.render_quality_height),
                Rc::clone(&entry.eco_webgl),
                entry.webview.clone(),
            )
        };

        if q_cell.get() == height_px && eco_cell.get() == eco_webgl {
            return;
        }
        q_cell.set(height_px);
        eco_cell.set(eco_webgl);

        if let Some(wv) = wv_opt {
            apply_render_quality_script(&wv, height_px, eco_webgl);
        }
    }

    /// Updates the WebGL Static Frame draw-skip interval (`0` = disabled, `>0` = ms between 3D draws).
    pub fn set_account_static_interval(&self, account_id: &str, interval_ms: u32) {
        let (static_cell, wv_opt) = {
            let map = self.accounts.borrow();
            let Some(entry) = map.get(account_id) else {
                return;
            };
            (Rc::clone(&entry.static_interval_ms), entry.webview.clone())
        };

        if static_cell.get() == interval_ms {
            return;
        }
        static_cell.set(interval_ms);

        if let Some(wv) = wv_opt {
            apply_static_interval_script(&wv, interval_ms);
        }
    }

    /// Records whether `preserveDrawingBuffer: true` should be injected for new WebGL contexts.
    pub fn set_account_preserve_buffer(&self, account_id: &str, preserve: bool) {
        let map = self.accounts.borrow();
        if let Some(entry) = map.get(account_id) {
            entry.preserve_buffer.set(preserve);
        }
    }

    /// Mutes or unmutes an active account natively via `ICoreWebView2_8::SetIsMuted`
    /// plus in-page WebAudio suspension.
    pub fn set_account_muted(&self, account_id: &str, muted: bool) {
        let (muted_cell, wv_opt) = {
            let map = self.accounts.borrow();
            let Some(entry) = map.get(account_id) else {
                return;
            };
            (Rc::clone(&entry.muted), entry.webview.clone())
        };

        if muted_cell.get() == muted {
            return;
        }
        muted_cell.set(muted);

        if let Some(wv) = wv_opt {
            apply_native_mute(&wv, muted);
            apply_muted_script(&wv, muted);
        }
    }

    pub fn set_all_accounts_panel_open(&self, open: bool) {
        let targets: Vec<ICoreWebView2> = {
            let map = self.accounts.borrow();
            map.values()
                .filter_map(|entry| {
                    if entry.panel_open.get() == open {
                        return None;
                    }
                    entry.panel_open.set(open);
                    entry.webview.clone()
                })
                .collect()
        };
        for wv in targets {
            apply_panel_open_script(&wv, open);
        }
    }

    /// Repositions and z-orders attached active account containers inside `main_hwnd`.
    /// Never calls `SetIsVisible(false)` so backgrounded tiles never get throttled by Chromium.
    pub fn apply_layout(&self, tiles: &[(String, Rect, bool)]) {
        let entries: Vec<(HWND, Rc<RefCell<Option<ICoreWebView2Controller>>>, Rect, bool)> = {
            let map = self.accounts.borrow();
            tiles
                .iter()
                .filter_map(|(id, rect, is_top)| {
                    let entry = map.get(id)?;
                    if entry.detached.load(Ordering::Acquire) {
                        return None;
                    }
                    Some((entry.container_hwnd, Rc::clone(&entry.controller), *rect, *is_top))
                })
                .collect()
        };

        for (container_hwnd, ctrl_cell, rect, is_top) in entries {
            let w = rect.w.max(1);
            let h = rect.h.max(1);
            let insert_after = if is_top { HWND_TOP } else { HWND_BOTTOM };
            unsafe {
                let _ = SetWindowPos(
                    container_hwnd,
                    Some(insert_after),
                    rect.x,
                    rect.y,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            if let Some(ctrl) = ctrl_cell.borrow().as_ref() {
                unsafe {
                    let _ = ctrl.SetBounds(RECT {
                        left: 0,
                        top: 0,
                        right: w,
                        bottom: h,
                    });
                    let _ = ctrl.NotifyParentWindowPositionChanged();
                }
            }
        }
    }

    pub fn detach_account(&mut self, account_id: &str, title: &str) -> bool {
        let snapshot = {
            let map = self.accounts.borrow();
            let Some(entry) = map.get(account_id) else {
                return false;
            };
            (
                entry.container_hwnd,
                Rc::clone(&entry.controller),
                Arc::clone(&entry.detached),
                Rc::clone(&entry.popout_hwnd),
            )
        };
        let (container_hwnd, ctrl_cell, detached, popout_cell) = snapshot;

        if detached.load(Ordering::Acquire) {
            let existing = HWND(popout_cell.get() as *mut c_void);
            if !existing.0.is_null() && unsafe { IsWindow(Some(existing)).as_bool() } {
                unsafe {
                    let _ = ShowWindow(existing, SW_SHOW);
                }
                return true;
            }
            detached.store(false, Ordering::Release);
            popout_cell.set(0);
        }

        let data = Box::new(PopoutWindowData {
            account_id: account_id.to_string(),
            main_hwnd: self.main_hwnd,
            container_hwnd,
            controller: Rc::clone(&ctrl_cell),
            detached: Arc::clone(&detached),
            popout_hwnd_cell: Rc::clone(&popout_cell),
            events: self.events.clone(),
        });
        let data_ptr = Box::into_raw(data);

        let class_w = to_wide(POPOUT_CLASS_NAME);
        let title_w = to_wide(title);
        let hinstance = current_hinstance();
        let popout_res = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class_w.as_ptr()),
                PCWSTR(title_w.as_ptr()),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                1024,
                720,
                Some(self.main_hwnd),
                None,
                Some(hinstance),
                Some(data_ptr as *const c_void),
            )
        };

        let Ok(popout_hwnd) = popout_res else {
            unsafe {
                drop(Box::from_raw(data_ptr));
            }
            return false;
        };

        detached.store(true, Ordering::Release);
        popout_cell.set(popout_hwnd.0 as isize);

        unsafe {
            let _ = SetParent(container_hwnd, Some(popout_hwnd));
        }

        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(popout_hwnd, &mut rc);
        }
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);
        unsafe {
            let _ = SetWindowPos(
                container_hwnd,
                Some(HWND_TOP),
                0,
                0,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        if let Some(ctrl) = ctrl_cell.borrow().as_ref() {
            unsafe {
                let _ = ctrl.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                });
                let _ = ctrl.NotifyParentWindowPositionChanged();
            }
        }

        self.events.emit(WebViewEvent::HistoryNote {
            account_id: account_id.to_string(),
            message: "Conta destacada em janela própria".to_string(),
        });
        true
    }

    pub fn reattach_account(&mut self, account_id: &str, main_hwnd: HWND, rect: Rect) -> bool {
        let snapshot = {
            let map = self.accounts.borrow();
            let Some(entry) = map.get(account_id) else {
                return false;
            };
            (
                entry.container_hwnd,
                Rc::clone(&entry.controller),
                Arc::clone(&entry.detached),
                Rc::clone(&entry.popout_hwnd),
            )
        };
        let (container_hwnd, ctrl_cell, detached, popout_cell) = snapshot;

        let was_detached = detached.swap(false, Ordering::AcqRel);
        let pop_raw = popout_cell.replace(0);

        // Reparent before destroying the popout window so Windows never destroys container_hwnd.
        if unsafe { IsWindow(Some(container_hwnd)).as_bool() } {
            unsafe {
                let _ = SetParent(container_hwnd, Some(main_hwnd));
            }
            let w = rect.w.max(1);
            let h = rect.h.max(1);
            unsafe {
                let _ = SetWindowPos(
                    container_hwnd,
                    Some(HWND_TOP),
                    rect.x,
                    rect.y,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            if let Some(ctrl) = ctrl_cell.borrow().as_ref() {
                unsafe {
                    let _ = ctrl.SetBounds(RECT {
                        left: 0,
                        top: 0,
                        right: w,
                        bottom: h,
                    });
                    let _ = ctrl.NotifyParentWindowPositionChanged();
                }
            }
        }

        if pop_raw != 0 {
            let pop_hwnd = HWND(pop_raw as *mut c_void);
            if unsafe { IsWindow(Some(pop_hwnd)).as_bool() } {
                unsafe {
                    let _ = DestroyWindow(pop_hwnd);
                }
            }
        }

        if was_detached {
            self.events.emit(WebViewEvent::HistoryNote {
                account_id: account_id.to_string(),
                message: "Conta reacoplada à grade principal".to_string(),
            });
        }
        was_detached
    }

    pub fn is_detached(&self, account_id: &str) -> bool {
        self.accounts
            .borrow()
            .get(account_id)
            .map(|e| e.detached.load(Ordering::Acquire))
            .unwrap_or(false)
    }

    /// Opens an owned 420x560 floating popup window hosting a WebView2 controller
    /// bound to `profile_name` (sharing extension storage/cookies with the account) and navigates to `url`.
    pub fn open_extension_popup(
        &mut self,
        profile_name: &str,
        url: &str,
        title: &str,
        owner_hwnd: HWND,
    ) -> windows_core::Result<()> {
        let env = self
            .env
            .borrow()
            .clone()
            .ok_or_else(|| windows_core::Error::new(E_FAIL, "WebView2 environment not ready"))?;
        let env10: ICoreWebView2Environment10 = env.cast()?;

        let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
        let mut desired = RECT {
            left: 0,
            top: 0,
            right: 420,
            bottom: 560,
        };
        unsafe {
            let _ = AdjustWindowRectEx(&mut desired, style, false, WINDOW_EX_STYLE(0));
        }
        let win_w = (desired.right - desired.left).max(420);
        let win_h = (desired.bottom - desired.top).max(560);

        let (x, y) = center_over_owner(owner_hwnd, win_w, win_h);

        let ctrl_cell: Rc<RefCell<Option<ICoreWebView2Controller>>> = Rc::new(RefCell::new(None));
        let data = Box::new(ExtensionPopupData {
            controller: Rc::clone(&ctrl_cell),
        });
        let data_ptr = Box::into_raw(data);

        let class_w = to_wide(EXT_POPUP_CLASS_NAME);
        let title_w = to_wide(title);
        let hinstance = current_hinstance();
        let popup_res = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class_w.as_ptr()),
                PCWSTR(title_w.as_ptr()),
                style,
                x,
                y,
                win_w,
                win_h,
                Some(owner_hwnd),
                None,
                Some(hinstance),
                Some(data_ptr as *const c_void),
            )
        };

        let popup_hwnd = match popup_res {
            Ok(hwnd) => hwnd,
            Err(err) => {
                unsafe {
                    drop(Box::from_raw(data_ptr));
                }
                return Err(err);
            }
        };

        {
            let mut popups = self.extension_popups.borrow_mut();
            popups.retain(|raw| {
                let h = HWND(*raw as *mut c_void);
                !h.0.is_null() && unsafe { IsWindow(Some(h)).as_bool() }
            });
            popups.push(popup_hwnd.0 as isize);
        }

        let ctrl_opts = unsafe { env10.CreateCoreWebView2ControllerOptions()? };
        let profile_w = to_wide(profile_name);
        unsafe {
            ctrl_opts.SetProfileName(PCWSTR(profile_w.as_ptr()))?;
        }

        let url_owned = url.to_string();
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |res, ctrl_opt| {
                if res.is_err() {
                    return Ok(());
                }
                let Some(ctrl) = ctrl_opt else {
                    return Ok(());
                };
                if !unsafe { IsWindow(Some(popup_hwnd)).as_bool() } {
                    unsafe {
                        let _ = ctrl.Close();
                    }
                    return Ok(());
                }

                unsafe {
                    let _ = ctrl.SetIsVisible(true);
                }
                if let Ok(ctrl2) = ctrl.cast::<ICoreWebView2Controller2>() {
                    unsafe {
                        let _ = ctrl2.SetDefaultBackgroundColor(DARK_BG_WEBVIEW);
                    }
                }
                let mut rc = RECT::default();
                unsafe {
                    let _ = GetClientRect(popup_hwnd, &mut rc);
                    let _ = ctrl.SetBounds(RECT {
                        left: 0,
                        top: 0,
                        right: (rc.right - rc.left).max(1),
                        bottom: (rc.bottom - rc.top).max(1),
                    });
                }

                *ctrl_cell.borrow_mut() = Some(ctrl.clone());
                if let Ok(wv) = unsafe { ctrl.CoreWebView2() } {
                    let url_w = to_wide(&url_owned);
                    unsafe {
                        let _ = wv.Navigate(PCWSTR(url_w.as_ptr()));
                    }
                }
                Ok(())
            },
        ));

        let create_res =
            unsafe { env10.CreateCoreWebView2ControllerWithOptions(popup_hwnd, &ctrl_opts, &handler) };
        if let Err(err) = create_res {
            unsafe {
                let _ = DestroyWindow(popup_hwnd);
            }
            return Err(err);
        }

        Ok(())
    }

    pub fn add_extension_to_active_profiles(&mut self, ext: &ExtensionConfig) {
        {
            let mut list = self.configured_extensions.borrow_mut();
            if let Some(existing) = list.iter_mut().find(|e| e.path == ext.path) {
                *existing = ext.clone();
            } else {
                list.push(ext.clone());
            }
        }
        if !ext.enabled || ext.path.trim().is_empty() {
            return;
        }

        let active: Vec<(String, u64, ICoreWebView2)> = {
            let map = self.accounts.borrow();
            map.iter()
                .filter_map(|(id, entry)| {
                    entry
                        .webview
                        .as_ref()
                        .map(|wv| (id.clone(), entry.generation, wv.clone()))
                })
                .collect()
        };

        for (account_id, generation, wv) in active {
            add_single_extension_to_webview(
                &account_id,
                generation,
                &wv,
                ext,
                &self.accounts,
                &self.ext_path_to_id,
                &self.events,
            );
        }
    }

    pub fn remove_extension_from_active_profiles(&mut self, ext_id: &str) {
        let resolved_id = self
            .ext_path_to_id
            .borrow()
            .get(ext_id)
            .cloned()
            .unwrap_or_else(|| ext_id.to_string());

        {
            let mut list = self.configured_extensions.borrow_mut();
            list.retain(|e| e.path != ext_id);
        }

        let active: Vec<ICoreWebView2> = {
            let map = self.accounts.borrow();
            map.values().filter_map(|e| e.webview.clone()).collect()
        };

        for wv in active {
            let Ok(wv13) = wv.cast::<ICoreWebView2_13>() else {
                continue;
            };
            let Ok(profile) = (unsafe { wv13.Profile() }) else {
                continue;
            };
            let Ok(profile7) = profile.cast::<ICoreWebView2Profile7>() else {
                continue;
            };

            let target_a = ext_id.to_string();
            let target_b = resolved_id.clone();
            let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(
                move |res, list_opt| {
                    if res.is_err() {
                        return Ok(());
                    }
                    let Some(list) = list_opt else {
                        return Ok(());
                    };
                    let mut count = 0u32;
                    if unsafe { list.Count(&mut count) }.is_err() {
                        return Ok(());
                    }
                    for i in 0..count {
                        let Ok(item) = (unsafe { list.GetValueAtIndex(i) }) else {
                            continue;
                        };
                        let mut id_pwstr = PWSTR::null();
                        if unsafe { item.Id(&mut id_pwstr) }.is_err() {
                            continue;
                        }
                        let id = take_pwstr(id_pwstr);
                        if id == target_a || id == target_b {
                            let rem_handler =
                                BrowserExtensionRemoveCompletedHandler::create(Box::new(|_res| {
                                    Ok(())
                                }));
                            unsafe {
                                let _ = item.Remove(&rem_handler);
                            }
                        }
                    }
                    Ok(())
                },
            ));
            unsafe {
                let _ = profile7.GetBrowserExtensions(&handler);
            }
        }
    }

    /// Queries WebView2 process and frame mappings asynchronously via `Environment13`
    /// (`GetProcessExtendedInfos`), falling back to `Environment8::GetProcessInfos` if unavailable.
    pub fn request_process_snapshot(&self) {
        let Some(env) = self.env.borrow().clone() else {
            return;
        };

        let mut account_frame_ids = HashMap::new();
        let mut account_sources = HashMap::new();
        {
            let map = self.accounts.borrow();
            for (account_id, entry) in map.iter() {
                let Some(wv) = entry.webview.as_ref() else {
                    continue;
                };
                if let Ok(wv20) = wv.cast::<ICoreWebView2_20>() {
                    let mut fid = 0u32;
                    if unsafe { wv20.FrameId(&mut fid) }.is_ok() && fid != 0 {
                        account_frame_ids.insert(account_id.clone(), fid);
                    }
                }
                let mut src_pwstr = PWSTR::null();
                if unsafe { wv.Source(&mut src_pwstr) }.is_ok() {
                    let src = take_pwstr(src_pwstr);
                    if !src.is_empty() {
                        account_sources.insert(account_id.clone(), src);
                    }
                }
            }
        }

        if let Ok(env13) = env.cast::<ICoreWebView2Environment13>() {
            let events = self.events.clone();
            let env_fallback = env.clone();
            let frame_ids_cb = account_frame_ids.clone();
            let sources_cb = account_sources.clone();
            let handler = GetProcessExtendedInfosCompletedHandler::create(Box::new(
                move |res, col_opt| {
                    if res.is_ok() {
                        if let Some(col) = col_opt {
                            if let Some(snapshot) =
                                build_extended_snapshot(&col, frame_ids_cb.clone(), sources_cb.clone())
                            {
                                events.emit(WebViewEvent::ProcessSnapshot(snapshot));
                                return Ok(());
                            }
                        }
                    }
                    if let Some(snapshot) =
                        build_basic_snapshot(&env_fallback, frame_ids_cb, sources_cb)
                    {
                        events.emit(WebViewEvent::ProcessSnapshot(snapshot));
                    }
                    Ok(())
                },
            ));
            if unsafe { env13.GetProcessExtendedInfos(&handler) }.is_ok() {
                return;
            }
        }

        if let Some(snapshot) = build_basic_snapshot(&env, account_frame_ids, account_sources) {
            self.events.emit(WebViewEvent::ProcessSnapshot(snapshot));
        }
    }

    pub fn reload_game_panel(&self) {
        let wv_opt = self.panel_webview.borrow().clone();
        if let Some(wv) = wv_opt {
            unsafe {
                let _ = wv.Reload();
            }
        }
    }

    pub fn post_game_panel_message(&self, json_payload: &str) {
        if !self.panel_ready.get() {
            return;
        }
        let wv_opt = self.panel_webview.borrow().clone();
        if let Some(wv) = wv_opt {
            let msg_w = to_wide(json_payload);
            unsafe {
                let _ = wv.PostWebMessageAsJson(PCWSTR(msg_w.as_ptr()));
            }
        }
    }

    pub fn sync_game_panel(&mut self, rect: Rect, visible: bool) {
        self.panel_rect.set(rect);
        self.panel_visible.set(visible);

        if let Some(hwnd) = self.panel_container_hwnd {
            if unsafe { IsWindow(Some(hwnd)).as_bool() } {
                if visible && !rect.is_empty() {
                    let w = rect.w.max(1);
                    let h = rect.h.max(1);
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            Some(HWND_TOP),
                            rect.x,
                            rect.y,
                            w,
                            h,
                            SWP_NOACTIVATE | SWP_SHOWWINDOW,
                        );
                    }
                    if let Some(ctrl) = self.panel_controller.borrow().as_ref() {
                        unsafe {
                            let _ = ctrl.SetBounds(RECT {
                                left: 0,
                                top: 0,
                                right: w,
                                bottom: h,
                            });
                            let _ = ctrl.NotifyParentWindowPositionChanged();
                            let _ = ctrl.SetIsVisible(true);
                        }
                    }
                } else {
                    if let Some(ctrl) = self.panel_controller.borrow().as_ref() {
                        unsafe {
                            let _ = ctrl.SetIsVisible(false);
                        }
                    }
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                }
            }
            return;
        }

        if !visible || rect.is_empty() || self.panel_creating.get() {
            return;
        }
        let Some(env) = self.env.borrow().clone() else {
            return;
        };
        let Ok(env10) = env.cast::<ICoreWebView2Environment10>() else {
            return;
        };

        let _ = ensure_app_dirs();
        let panel_dir = app_data_dir().join("panel");
        if std::fs::create_dir_all(&panel_dir).is_err() {
            return;
        }
        let panel_html_path = panel_dir.join("panel.html");
        if !panel_html_path.is_file() && std::fs::write(&panel_html_path, PANEL_EMPTY_HTML).is_err() {
            return;
        }

        let class_w = to_wide(CONTAINER_CLASS_NAME);
        let hinstance = current_hinstance();
        let Ok(panel_hwnd) = (unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class_w.as_ptr()),
                PCWSTR::null(),
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | WS_VISIBLE,
                rect.x,
                rect.y,
                rect.w.max(1),
                rect.h.max(1),
                Some(self.main_hwnd),
                None,
                Some(hinstance),
                None,
            )
        }) else {
            return;
        };

        let Ok(ctrl_opts) = (unsafe { env10.CreateCoreWebView2ControllerOptions() }) else {
            unsafe {
                let _ = DestroyWindow(panel_hwnd);
            }
            return;
        };
        let profile_w = to_wide("idlenav_panel");
        if unsafe { ctrl_opts.SetProfileName(PCWSTR(profile_w.as_ptr())) }.is_err() {
            unsafe {
                let _ = DestroyWindow(panel_hwnd);
            }
            return;
        }

        self.panel_container_hwnd = Some(panel_hwnd);
        self.panel_creating.set(true);

        let panel_ctrl_cell = Rc::clone(&self.panel_controller);
        let panel_wv_cell = Rc::clone(&self.panel_webview);
        let panel_ready_cell = Rc::clone(&self.panel_ready);
        let panel_creating_cell = Rc::clone(&self.panel_creating);
        let panel_rect_cell = Rc::clone(&self.panel_rect);
        let panel_vis_cell = Rc::clone(&self.panel_visible);
        let events = self.events.clone();
        let panel_dir_str = panel_dir.to_string_lossy().to_string();

        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |res, ctrl_opt| {
                panel_creating_cell.set(false);
                if res.is_err() {
                    return Ok(());
                }
                let Some(ctrl) = ctrl_opt else {
                    return Ok(());
                };
                if !unsafe { IsWindow(Some(panel_hwnd)).as_bool() } {
                    unsafe {
                        let _ = ctrl.Close();
                    }
                    return Ok(());
                }

                if let Ok(ctrl2) = ctrl.cast::<ICoreWebView2Controller2>() {
                    unsafe {
                        let _ = ctrl2.SetDefaultBackgroundColor(DARK_BG_WEBVIEW);
                    }
                }

                let cur_rect = panel_rect_cell.get();
                let cur_vis = panel_vis_cell.get() && !cur_rect.is_empty();
                unsafe {
                    let _ = ctrl.SetBounds(RECT {
                        left: 0,
                        top: 0,
                        right: cur_rect.w.max(1),
                        bottom: cur_rect.h.max(1),
                    });
                    let _ = ctrl.SetIsVisible(cur_vis);
                    let _ = ShowWindow(panel_hwnd, if cur_vis { SW_SHOW } else { SW_HIDE });
                }

                let Ok(wv) = (unsafe { ctrl.CoreWebView2() }) else {
                    unsafe {
                        let _ = ctrl.Close();
                    }
                    return Ok(());
                };
                if let Ok(settings) = unsafe { wv.Settings() } {
                    unsafe {
                        let _ = settings.SetIsStatusBarEnabled(false);
                    }
                }

                if let Ok(wv3) = wv.cast::<ICoreWebView2_3>() {
                    let host_w = to_wide("idlenav.local");
                    let dir_w = to_wide(&panel_dir_str);
                    unsafe {
                        let _ = wv3.SetVirtualHostNameToFolderMapping(
                            PCWSTR(host_w.as_ptr()),
                            PCWSTR(dir_w.as_ptr()),
                            COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
                        );
                    }
                }

                let mut msg_token = 0i64;
                let msg_events = events.clone();
                let msg_handler = WebMessageReceivedEventHandler::create(Box::new(
                    move |_wv_opt, args_opt| {
                        if let Some(args) = args_opt {
                            let mut pw = PWSTR::null();
                            if unsafe { args.TryGetWebMessageAsString(&mut pw) }.is_ok() {
                                let txt = take_pwstr(pw);
                                if txt.contains("bi_panel_close") {
                                    msg_events.emit(WebViewEvent::GamePanelCloseRequested);
                                }
                            }
                        }
                        Ok(())
                    },
                ));
                let _ = unsafe { wv.add_WebMessageReceived(&msg_handler, &mut msg_token) };

                let mut nav_token = 0i64;
                let nav_ready = Rc::clone(&panel_ready_cell);
                let nav_events = events.clone();
                let nav_handler = NavigationCompletedEventHandler::create(Box::new(
                    move |_wv_opt, _args| {
                        nav_ready.set(true);
                        nav_events.emit(WebViewEvent::GamePanelReady);
                        Ok(())
                    },
                ));
                let _ = unsafe { wv.add_NavigationCompleted(&nav_handler, &mut nav_token) };

                *panel_ctrl_cell.borrow_mut() = Some(ctrl);
                *panel_wv_cell.borrow_mut() = Some(wv.clone());

                let url_w = to_wide("https://idlenav.local/panel.html");
                unsafe {
                    let _ = wv.Navigate(PCWSTR(url_w.as_ptr()));
                }
                Ok(())
            },
        ));

        if unsafe { env10.CreateCoreWebView2ControllerWithOptions(panel_hwnd, &ctrl_opts, &handler) }
            .is_err()
        {
            self.panel_creating.set(false);
            self.panel_container_hwnd = None;
            unsafe {
                let _ = DestroyWindow(panel_hwnd);
            }
        }
    }

    pub fn close_all(&mut self) {
        if let Some(ctrl) = self.panel_controller.borrow_mut().take() {
            unsafe {
                let _ = ctrl.Close();
            }
        }
        *self.panel_webview.borrow_mut() = None;
        self.panel_ready.set(false);
        self.panel_creating.set(false);
        if let Some(hwnd) = self.panel_container_hwnd.take() {
            if !hwnd.0.is_null() && unsafe { IsWindow(Some(hwnd)).as_bool() } {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
        }

        let entries: Vec<AccountRuntimeEntry> = {
            let mut map = self.accounts.borrow_mut();
            map.drain().map(|(_, v)| v).collect()
        };
        for entry in entries {
            cleanup_account_entry(entry, self.main_hwnd);
        }

        let popups: Vec<isize> = self.extension_popups.borrow_mut().drain(..).collect();
        for raw in popups {
            let hwnd = HWND(raw as *mut c_void);
            if !hwnd.0.is_null() && unsafe { IsWindow(Some(hwnd)).as_bool() } {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
        }
    }
}

impl Drop for WebViewManager {
    fn drop(&mut self) {
        self.close_all();
    }
}

#[allow(clippy::too_many_arguments)]
fn on_account_controller_created(
    res: windows_core::Result<()>,
    ctrl_opt: Option<ICoreWebView2Controller>,
    account_id: &str,
    generation: u64,
    profile_name: &str,
    url: &str,
    container_hwnd: HWND,
    accounts: &Rc<RefCell<HashMap<String, AccountRuntimeEntry>>>,
    configured_extensions: &Rc<RefCell<Vec<ExtensionConfig>>>,
    ext_path_to_id: &Rc<RefCell<HashMap<String, String>>>,
    events: &EventSink,
) {
    let still_current = accounts
        .borrow()
        .get(account_id)
        .is_some_and(|e| e.generation == generation);

    if !still_current || !unsafe { IsWindow(Some(container_hwnd)).as_bool() } {
        if let Some(ctrl) = ctrl_opt {
            unsafe {
                let _ = ctrl.Close();
            }
        }
        return;
    }

    let ctrl = match (res, ctrl_opt) {
        (Ok(()), Some(c)) => c,
        (Err(err), _) => {
            if let Some(entry) = accounts.borrow_mut().remove(account_id) {
                if unsafe { IsWindow(Some(entry.container_hwnd)).as_bool() } {
                    unsafe {
                        let _ = DestroyWindow(entry.container_hwnd);
                    }
                }
            }
            events.emit(WebViewEvent::AccountFailed {
                account_id: account_id.to_string(),
                error: format!("Falha ao criar WebView2 Controller: {err}"),
            });
            return;
        }
        (Ok(()), None) => {
            if let Some(entry) = accounts.borrow_mut().remove(account_id) {
                if unsafe { IsWindow(Some(entry.container_hwnd)).as_bool() } {
                    unsafe {
                        let _ = DestroyWindow(entry.container_hwnd);
                    }
                }
            }
            events.emit(WebViewEvent::AccountFailed {
                account_id: account_id.to_string(),
                error: "WebView2 Controller retornou nulo.".to_string(),
            });
            return;
        }
    };

    // Always keep active accounts visible to prevent Chromium occlusion/background throttling.
    unsafe {
        let _ = ctrl.SetIsVisible(true);
    }
    if let Ok(ctrl2) = ctrl.cast::<ICoreWebView2Controller2>() {
        unsafe {
            let _ = ctrl2.SetDefaultBackgroundColor(DARK_BG_WEBVIEW);
        }
    }

    let mut rc = RECT::default();
    unsafe {
        let _ = GetClientRect(container_hwnd, &mut rc);
        let _ = ctrl.SetBounds(RECT {
            left: 0,
            top: 0,
            right: (rc.right - rc.left).max(1),
            bottom: (rc.bottom - rc.top).max(1),
        });
    }

    let webview = match unsafe { ctrl.CoreWebView2() } {
        Ok(wv) => wv,
        Err(err) => {
            unsafe {
                let _ = ctrl.Close();
            }
            if let Some(entry) = accounts.borrow_mut().remove(account_id) {
                if unsafe { IsWindow(Some(entry.container_hwnd)).as_bool() } {
                    unsafe {
                        let _ = DestroyWindow(entry.container_hwnd);
                    }
                }
            }
            events.emit(WebViewEvent::AccountFailed {
                account_id: account_id.to_string(),
                error: format!("Falha ao obter CoreWebView2: {err}"),
            });
            return;
        }
    };

    if let Ok(settings) = unsafe { webview.Settings() } {
        unsafe {
            let _ = settings.SetIsStatusBarEnabled(false);
        }
    }

    let mut pf_token = 0i64;
    let pf_account_id = account_id.to_string();
    let pf_accounts = Rc::clone(accounts);
    let pf_events = events.clone();
    let pf_handler = ProcessFailedEventHandler::create(Box::new(move |_wv, args_opt| {
        let is_current = pf_accounts
            .borrow()
            .get(&pf_account_id)
            .is_some_and(|e| e.generation == generation);
        if !is_current {
            return Ok(());
        }
        let reason = args_opt
            .and_then(|args| {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                unsafe { args.ProcessFailedKind(&mut kind).ok().map(|_| kind) }
            })
            .map(describe_process_failed_kind)
            .unwrap_or_else(|| "Falha no processo WebView2".to_string());

        pf_events.emit(WebViewEvent::AccountProcessFailed {
            account_id: pf_account_id.clone(),
            reason,
        });
        Ok(())
    }));
    let pf_ok = unsafe { webview.add_ProcessFailed(&pf_handler, &mut pf_token) }.is_ok();

    let mut nav_token = 0i64;
    let nav_done_id = account_id.to_string();
    let nav_done_accounts = Rc::clone(accounts);
    let nav_done_handler = NavigationCompletedEventHandler::create(Box::new(move |wv_opt, _args| {
        let policy = nav_done_accounts
            .borrow()
            .get(&nav_done_id)
            .filter(|e| e.generation == generation)
            .map(|e| {
                (
                    e.controller.borrow().clone(),
                    e.target_fps.get(),
                    e.zoom_pct.get().clamp(50, 150),
                    e.render_quality_height.get(),
                    e.eco_webgl.get(),
                    e.static_interval_ms.get(),
                    e.muted.get(),
                    e.panel_open.get(),
                )
            });
        if let (
            Some((ctrl_opt, fps, zoom_pct, quality_h, eco_webgl, static_ms, muted, panel_open)),
            Some(wv),
        ) = (policy, wv_opt)
        {
            if let Some(c) = ctrl_opt {
                unsafe {
                    let _ = c.SetZoomFactor(zoom_pct as f64 / 100.0);
                }
            }
            apply_native_mute(&wv, muted);
            apply_target_fps_script(&wv, fps);
            apply_render_quality_script(&wv, quality_h, eco_webgl);
            apply_static_interval_script(&wv, static_ms);
            apply_muted_script(&wv, muted);
            apply_panel_open_script(&wv, panel_open);
        }
        Ok(())
    }));
    let nav_ok = unsafe { webview.add_NavigationCompleted(&nav_done_handler, &mut nav_token) }.is_ok();

    let mut focus_token = 0i64;
    let focus_acc_id = account_id.to_string();
    let focus_accounts = Rc::clone(accounts);
    let focus_events = events.clone();
    let focus_handler = FocusChangedEventHandler::create(Box::new(move |_ctrl_opt, _args| {
        let is_current = focus_accounts
            .borrow()
            .get(&focus_acc_id)
            .is_some_and(|e| e.generation == generation);
        if is_current {
            focus_events.emit(WebViewEvent::AccountFocused {
                account_id: focus_acc_id.clone(),
            });
        }
        Ok(())
    }));
    let focus_ok = unsafe { ctrl.add_GotFocus(&focus_handler, &mut focus_token) }.is_ok();

    let mut lost_token = 0i64;
    let lost_acc_id = account_id.to_string();
    let lost_accounts = Rc::clone(accounts);
    let lost_events = events.clone();
    let lost_handler = FocusChangedEventHandler::create(Box::new(move |_ctrl_opt, _args| {
        let is_current = lost_accounts
            .borrow()
            .get(&lost_acc_id)
            .is_some_and(|e| e.generation == generation);
        if is_current {
            lost_events.emit(WebViewEvent::AccountLostFocus {
                account_id: lost_acc_id.clone(),
            });
        }
        Ok(())
    }));
    let lost_ok = unsafe { ctrl.add_LostFocus(&lost_handler, &mut lost_token) }.is_ok();

    let mut msg_token = 0i64;
    let msg_acc_id = account_id.to_string();
    let msg_accounts = Rc::clone(accounts);
    let msg_events = events.clone();
    let msg_handler = WebMessageReceivedEventHandler::create(Box::new(move |_wv_opt, args_opt| {
        let is_current = msg_accounts
            .borrow()
            .get(&msg_acc_id)
            .is_some_and(|e| e.generation == generation);
        if !is_current {
            return Ok(());
        }
        if let Some(args) = args_opt {
            let mut pw = PWSTR::null();
            if unsafe { args.TryGetWebMessageAsString(&mut pw) }.is_ok() {
                let payload = take_pwstr(pw);
                if payload.starts_with("{\"type\":\"bi_") {
                    msg_events.emit(WebViewEvent::AccountWebMessage {
                        account_id: msg_acc_id.clone(),
                        payload,
                    });
                }
            }
        }
        Ok(())
    }));
    let msg_ok = unsafe { webview.add_WebMessageReceived(&msg_handler, &mut msg_token) }.is_ok();

    let frame_id = webview.cast::<ICoreWebView2_20>().ok().and_then(|wv20| {
        let mut fid = 0u32;
        unsafe { wv20.FrameId(&mut fid).ok().map(|_| fid) }
    });
    let browser_pid = {
        let mut pid = 0u32;
        unsafe {
            webview
                .BrowserProcessId(&mut pid)
                .ok()
                .filter(|_| pid != 0)
                .map(|_| pid)
        }
    };

    // Store controller and webview before dropping the borrow and calling COM async methods.
    let (
        initial_fps,
        initial_quality,
        initial_eco,
        initial_static_ms,
        initial_preserve_buf,
        initial_muted,
        initial_panel_open,
    ) = {
        let mut map = accounts.borrow_mut();
        let Some(entry) = map.get_mut(account_id) else {
            unsafe {
                let _ = ctrl.Close();
            }
            return;
        };
        if entry.generation != generation {
            unsafe {
                let _ = ctrl.Close();
            }
            return;
        }
        let zoom_pct = entry.zoom_pct.get().clamp(50, 150);
        let muted = entry.muted.get();
        unsafe {
            let _ = ctrl.SetZoomFactor(zoom_pct as f64 / 100.0);
        }
        apply_native_mute(&webview, muted);
        *entry.controller.borrow_mut() = Some(ctrl);
        entry.webview = Some(webview.clone());
        entry.process_failed_token = if pf_ok { Some(pf_token) } else { None };
        entry.nav_completed_token = if nav_ok { Some(nav_token) } else { None };
        entry.got_focus_token = if focus_ok { Some(focus_token) } else { None };
        entry.lost_focus_token = if lost_ok { Some(lost_token) } else { None };
        entry.web_message_token = if msg_ok { Some(msg_token) } else { None };
        (
            entry.target_fps.get(),
            entry.render_quality_height.get(),
            entry.eco_webgl.get(),
            entry.static_interval_ms.get(),
            entry.preserve_buffer.get(),
            muted,
            entry.panel_open.get(),
        )
    };

    // Inject keep_alive.js BEFORE Navigate so visibility/rAF/WebGL/Audio hooks are active on document creation.
    let bootstrap_script = format!(
        "window.__idlenavInitialFps = {initial_fps};\n\
         window.__idlenavInitialQualityHeight = {initial_quality};\n\
         window.__idlenavInitialEco = {initial_eco};\n\
         window.__idlenavInitialStaticMs = {initial_static_ms};\n\
         window.__idlenavPreserveBuffer = {initial_preserve_buf};\n\
         window.__idlenavInitialMuted = {initial_muted};\n\
         window.__idlenavInitialPanelOpen = {initial_panel_open};\n\
         {KEEP_ALIVE_SCRIPT}"
    );
    let js_w = to_wide(&bootstrap_script);
    let nav_wv = webview.clone();
    let nav_url = url.to_string();
    let nav_account_id = account_id.to_string();
    let nav_accounts = Rc::clone(accounts);
    let nav_events = events.clone();

    let script_handler = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
        move |script_res, _id| {
            let is_current = nav_accounts
                .borrow()
                .get(&nav_account_id)
                .is_some_and(|e| e.generation == generation);
            if !is_current {
                return Ok(());
            }
            if let Err(err) = script_res {
                nav_events.emit(WebViewEvent::HistoryNote {
                    account_id: nav_account_id.clone(),
                    message: format!("Aviso ao registrar script keep-alive: {err}"),
                });
            }
            let url_w = to_wide(&nav_url);
            if let Err(err) = unsafe { nav_wv.Navigate(PCWSTR(url_w.as_ptr())) } {
                nav_events.emit(WebViewEvent::AccountFailed {
                    account_id: nav_account_id.clone(),
                    error: format!("Falha ao navegar para '{nav_url}': {err}"),
                });
            }
            Ok(())
        },
    ));

    if let Err(err) = unsafe {
        webview.AddScriptToExecuteOnDocumentCreated(PCWSTR(js_w.as_ptr()), &script_handler)
    } {
        events.emit(WebViewEvent::HistoryNote {
            account_id: account_id.to_string(),
            message: format!("Aviso ao agendar keep-alive: {err}"),
        });
        let url_w = to_wide(url);
        if let Err(nav_err) = unsafe { webview.Navigate(PCWSTR(url_w.as_ptr())) } {
            events.emit(WebViewEvent::AccountFailed {
                account_id: account_id.to_string(),
                error: format!("Falha ao navegar para '{url}': {nav_err}"),
            });
        }
    }

    let exts = configured_extensions.borrow().clone();
    for ext in exts.iter().filter(|e| e.enabled && !e.path.trim().is_empty()) {
        add_single_extension_to_webview(
            account_id,
            generation,
            &webview,
            ext,
            accounts,
            ext_path_to_id,
            events,
        );
    }

    events.emit(WebViewEvent::AccountReady {
        account_id: account_id.to_string(),
        frame_id,
        browser_pid,
        history_msg: format!("Conectada (perfil {profile_name}) — keep-alive ativo"),
    });
}

fn add_single_extension_to_webview(
    account_id: &str,
    generation: u64,
    webview: &ICoreWebView2,
    ext: &ExtensionConfig,
    accounts: &Rc<RefCell<HashMap<String, AccountRuntimeEntry>>>,
    ext_path_to_id: &Rc<RefCell<HashMap<String, String>>>,
    events: &EventSink,
) {
    let Ok(wv13) = webview.cast::<ICoreWebView2_13>() else {
        events.emit(WebViewEvent::ExtensionLoadError {
            account_id: account_id.to_string(),
            path: ext.path.clone(),
            error: "ICoreWebView2_13 indisponível no runtime atual.".to_string(),
        });
        return;
    };
    let Ok(profile) = (unsafe { wv13.Profile() }) else {
        events.emit(WebViewEvent::ExtensionLoadError {
            account_id: account_id.to_string(),
            path: ext.path.clone(),
            error: "Falha ao obter perfil do WebView2.".to_string(),
        });
        return;
    };
    let Ok(profile7) = profile.cast::<ICoreWebView2Profile7>() else {
        events.emit(WebViewEvent::ExtensionLoadError {
            account_id: account_id.to_string(),
            path: ext.path.clone(),
            error: "ICoreWebView2Profile7 (extensões) indisponível.".to_string(),
        });
        return;
    };

    let (parsed_name, parsed_popup, parsed_options) =
        match parse_extension_manifest(Path::new(&ext.path)) {
            Ok(m) => (Some(m.name), m.popup_page, m.options_page),
            Err(_) => (None, None, None),
        };
    let fallback_name = ext.cached_name.clone().or(parsed_name);
    let popup_page = ext.cached_popup.clone().or(parsed_popup);
    let options_page = ext.cached_options.clone().or(parsed_options);

    let path_w = to_wide(&ext.path);
    let acc_id = account_id.to_string();
    let ext_path = ext.path.clone();
    let accounts_ref = Rc::clone(accounts);
    let ext_map_ref = Rc::clone(ext_path_to_id);
    let events_ref = events.clone();

    let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(
        move |res, ext_opt| {
            let is_current = accounts_ref
                .borrow()
                .get(&acc_id)
                .is_some_and(|e| e.generation == generation);
            if !is_current {
                return Ok(());
            }

            match (res, ext_opt) {
                (Ok(()), Some(loaded)) => {
                    let mut id_pwstr = PWSTR::null();
                    let mut name_pwstr = PWSTR::null();
                    let id = if unsafe { loaded.Id(&mut id_pwstr) }.is_ok() {
                        take_pwstr(id_pwstr)
                    } else {
                        String::new()
                    };
                    let raw_name = if unsafe { loaded.Name(&mut name_pwstr) }.is_ok() {
                        take_pwstr(name_pwstr)
                    } else {
                        String::new()
                    };
                    let display_name = if !raw_name.trim().is_empty() {
                        raw_name
                    } else {
                        fallback_name.clone().unwrap_or_else(|| "Extensão".to_string())
                    };

                    if !id.is_empty() {
                        ext_map_ref
                            .borrow_mut()
                            .insert(ext_path.clone(), id.clone());
                    }

                    events_ref.emit(WebViewEvent::ExtensionLoaded {
                        account_id: acc_id,
                        ext: LoadedExtensionInfo {
                            id,
                            name: display_name,
                            path: ext_path,
                            popup_page,
                            options_page,
                        },
                    });
                }
                (Err(err), _) => {
                    events_ref.emit(WebViewEvent::ExtensionLoadError {
                        account_id: acc_id,
                        path: ext_path,
                        error: format!("Falha ao carregar extensão: {err}"),
                    });
                }
                (Ok(()), None) => {
                    events_ref.emit(WebViewEvent::ExtensionLoadError {
                        account_id: acc_id,
                        path: ext_path,
                        error: "WebView2 retornou extensão nula.".to_string(),
                    });
                }
            }
            Ok(())
        },
    ));

    if let Err(err) = unsafe { profile7.AddBrowserExtension(PCWSTR(path_w.as_ptr()), &handler) } {
        events.emit(WebViewEvent::ExtensionLoadError {
            account_id: account_id.to_string(),
            path: ext.path.clone(),
            error: format!("Falha ao registrar extensão: {err}"),
        });
    }
}

fn apply_target_fps_script(webview: &ICoreWebView2, fps: u32) {
    let script = format!("window.__idlenavSetTargetFps && window.__idlenavSetTargetFps({fps});");
    let script_w = to_wide(&script);
    let handler = ExecuteScriptCompletedHandler::create(Box::new(|_res, _json| Ok(())));
    unsafe {
        let _ = webview.ExecuteScript(PCWSTR(script_w.as_ptr()), &handler);
    }
}

fn apply_render_quality_script(webview: &ICoreWebView2, height_px: u32, eco_webgl: bool) {
    let script = format!(
        "window.__idlenavSetRenderQuality && window.__idlenavSetRenderQuality({height_px}, {eco_webgl});"
    );
    let script_w = to_wide(&script);
    let handler = ExecuteScriptCompletedHandler::create(Box::new(|_res, _json| Ok(())));
    unsafe {
        let _ = webview.ExecuteScript(PCWSTR(script_w.as_ptr()), &handler);
    }
}

fn apply_static_interval_script(webview: &ICoreWebView2, interval_ms: u32) {
    let script =
        format!("window.__idlenavSetStaticInterval && window.__idlenavSetStaticInterval({interval_ms});");
    let script_w = to_wide(&script);
    let handler = ExecuteScriptCompletedHandler::create(Box::new(|_res, _json| Ok(())));
    unsafe {
        let _ = webview.ExecuteScript(PCWSTR(script_w.as_ptr()), &handler);
    }
}

fn apply_muted_script(webview: &ICoreWebView2, muted: bool) {
    let script = format!("window.__idlenavSetMuted && window.__idlenavSetMuted({muted});");
    let script_w = to_wide(&script);
    let handler = ExecuteScriptCompletedHandler::create(Box::new(|_res, _json| Ok(())));
    unsafe {
        let _ = webview.ExecuteScript(PCWSTR(script_w.as_ptr()), &handler);
    }
}

fn apply_panel_open_script(webview: &ICoreWebView2, open: bool) {
    let script = format!("window.__idlenavSetPanelOpen && window.__idlenavSetPanelOpen({open});");
    let script_w = to_wide(&script);
    let handler = ExecuteScriptCompletedHandler::create(Box::new(|_res, _json| Ok(())));
    unsafe {
        let _ = webview.ExecuteScript(PCWSTR(script_w.as_ptr()), &handler);
    }
}

fn apply_native_mute(webview: &ICoreWebView2, muted: bool) {
    if let Ok(wv8) = webview.cast::<ICoreWebView2_8>() {
        unsafe {
            let _ = wv8.SetIsMuted(muted);
        }
    }
}

fn cleanup_account_entry(entry: AccountRuntimeEntry, main_hwnd: HWND) {
    entry.detached.store(false, Ordering::Release);

    if let (Some(wv), Some(token)) = (entry.webview.as_ref(), entry.process_failed_token) {
        unsafe {
            let _ = wv.remove_ProcessFailed(token);
        }
    }
    if let (Some(wv), Some(token)) = (entry.webview.as_ref(), entry.nav_completed_token) {
        unsafe {
            let _ = wv.remove_NavigationCompleted(token);
        }
    }
    if let (Some(wv), Some(token)) = (entry.webview.as_ref(), entry.web_message_token) {
        unsafe {
            let _ = wv.remove_WebMessageReceived(token);
        }
    }

    let ctrl_opt = entry.controller.borrow_mut().take();
    if let Some(ctrl) = ctrl_opt {
        if let Some(token) = entry.got_focus_token {
            unsafe {
                let _ = ctrl.remove_GotFocus(token);
            }
        }
        if let Some(token) = entry.lost_focus_token {
            unsafe {
                let _ = ctrl.remove_LostFocus(token);
            }
        }
        unsafe {
            let _ = ctrl.Close();
        }
    }

    // Reparent container back to main_hwnd before destroying the popout so DestroyWindow
    // never cascades unpredictably, then destroy both cleanly.
    let pop_raw = entry.popout_hwnd.replace(0);
    if pop_raw != 0 {
        let pop_hwnd = HWND(pop_raw as *mut c_void);
        if unsafe { IsWindow(Some(entry.container_hwnd)).as_bool() }
            && unsafe { IsWindow(Some(main_hwnd)).as_bool() }
        {
            unsafe {
                let _ = SetParent(entry.container_hwnd, Some(main_hwnd));
            }
        }
        if unsafe { IsWindow(Some(pop_hwnd)).as_bool() } {
            unsafe {
                let _ = DestroyWindow(pop_hwnd);
            }
        }
    }

    if unsafe { IsWindow(Some(entry.container_hwnd)).as_bool() } {
        unsafe {
            let _ = DestroyWindow(entry.container_hwnd);
        }
    }
}

fn build_extended_snapshot(
    col: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ProcessExtendedInfoCollection,
    account_frame_ids: HashMap<String, u32>,
    account_sources: HashMap<String, String>,
) -> Option<WebViewProcessSnapshot> {
    let mut count = 0u32;
    unsafe { col.Count(&mut count).ok()? };

    let mut browser_pid = None;
    let mut processes = Vec::with_capacity(count as usize);
    let mut frame_pid_map = HashMap::new();
    let mut main_frame_renderers: Vec<(u32, String)> = Vec::new();

    for i in 0..count {
        let Ok(ext_info) = (unsafe { col.GetValueAtIndex(i) }) else {
            continue;
        };
        let Ok(proc_info) = (unsafe { ext_info.ProcessInfo() }) else {
            continue;
        };
        let mut raw_pid = 0i32;
        let mut raw_kind = COREWEBVIEW2_PROCESS_KIND::default();
        if unsafe { proc_info.ProcessId(&mut raw_pid) }.is_err()
            || unsafe { proc_info.Kind(&mut raw_kind) }.is_err()
            || raw_pid <= 0
        {
            continue;
        }
        let pid = raw_pid as u32;
        let kind = map_process_kind(raw_kind);
        if kind == WebViewProcKind::Browser && browser_pid.is_none() {
            browser_pid = Some(pid);
        }
        processes.push(WebViewProcInfo { pid, kind });

        if let Ok(frames) = unsafe { ext_info.AssociatedFrameInfos() } {
            if let Ok(iter) = unsafe { frames.GetIterator() } {
                let mut has = windows_core::BOOL::from(false);
                if unsafe { iter.HasCurrent(&mut has) }.is_ok() {
                    while has.as_bool() {
                        if let Ok(frame) = unsafe { iter.GetCurrent() } {
                            let mut src_pwstr = PWSTR::null();
                            let src = if unsafe { frame.Source(&mut src_pwstr) }.is_ok() {
                                take_pwstr(src_pwstr)
                            } else {
                                String::new()
                            };

                            if let Ok(frame2) = frame.cast::<ICoreWebView2FrameInfo2>() {
                                let mut fid = 0u32;
                                let mut fkind = COREWEBVIEW2_FRAME_KIND::default();
                                let got_fid =
                                    unsafe { frame2.FrameId(&mut fid) }.is_ok() && fid != 0;
                                let _ = unsafe { frame2.FrameKind(&mut fkind) };

                                if got_fid
                                    && (kind == WebViewProcKind::Renderer
                                        || !frame_pid_map.contains_key(&fid))
                                {
                                    frame_pid_map.insert(fid, pid);
                                }

                                if kind == WebViewProcKind::Renderer
                                    && !src.starts_with("chrome-extension://")
                                    && (fkind == COREWEBVIEW2_FRAME_KIND_MAIN_FRAME
                                        || !main_frame_renderers.iter().any(|(p, _)| *p == pid))
                                {
                                    if fkind == COREWEBVIEW2_FRAME_KIND_MAIN_FRAME {
                                        main_frame_renderers.retain(|(p, _)| *p != pid);
                                    }
                                    main_frame_renderers.push((pid, src));
                                }
                            }
                        }
                        let mut next = windows_core::BOOL::from(false);
                        if unsafe { iter.MoveNext(&mut next) }.is_err() {
                            break;
                        }
                        has = next;
                    }
                }
            }
        }
    }

    Some(WebViewProcessSnapshot {
        browser_pid,
        processes,
        frame_pid_map,
        account_frame_ids,
        account_sources,
        main_frame_renderers,
    })
}

fn build_basic_snapshot(
    env: &ICoreWebView2Environment,
    account_frame_ids: HashMap<String, u32>,
    account_sources: HashMap<String, String>,
) -> Option<WebViewProcessSnapshot> {
    let env8 = env.cast::<ICoreWebView2Environment8>().ok()?;
    let col = unsafe { env8.GetProcessInfos().ok()? };
    let mut count = 0u32;
    unsafe { col.Count(&mut count).ok()? };

    let mut browser_pid = None;
    let mut processes = Vec::with_capacity(count as usize);

    for i in 0..count {
        let Ok(proc_info) = (unsafe { col.GetValueAtIndex(i) }) else {
            continue;
        };
        let mut raw_pid = 0i32;
        let mut raw_kind = COREWEBVIEW2_PROCESS_KIND::default();
        if unsafe { proc_info.ProcessId(&mut raw_pid) }.is_err()
            || unsafe { proc_info.Kind(&mut raw_kind) }.is_err()
            || raw_pid <= 0
        {
            continue;
        }
        let pid = raw_pid as u32;
        let kind = map_process_kind(raw_kind);
        if kind == WebViewProcKind::Browser && browser_pid.is_none() {
            browser_pid = Some(pid);
        }
        processes.push(WebViewProcInfo { pid, kind });
    }

    Some(WebViewProcessSnapshot {
        browser_pid,
        processes,
        frame_pid_map: HashMap::new(),
        account_frame_ids,
        account_sources,
        main_frame_renderers: Vec::new(),
    })
}

fn map_process_kind(kind: COREWEBVIEW2_PROCESS_KIND) -> WebViewProcKind {
    match kind {
        k if k == COREWEBVIEW2_PROCESS_KIND_BROWSER => WebViewProcKind::Browser,
        k if k == COREWEBVIEW2_PROCESS_KIND_RENDERER => WebViewProcKind::Renderer,
        k if k == COREWEBVIEW2_PROCESS_KIND_GPU => WebViewProcKind::Gpu,
        k if k == COREWEBVIEW2_PROCESS_KIND_UTILITY => WebViewProcKind::Utility,
        _ => WebViewProcKind::Other,
    }
}

fn describe_process_failed_kind(kind: COREWEBVIEW2_PROCESS_FAILED_KIND) -> String {
    match kind {
        k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
            "Processo principal do navegador encerrado".to_string()
        }
        k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
            "Processo de renderização encerrado".to_string()
        }
        k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
            "Renderizador sem resposta".to_string()
        }
        k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED => {
            "Subframe encerrado".to_string()
        }
        k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_UTILITY_PROCESS_EXITED => {
            "Processo utilitário encerrado".to_string()
        }
        k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED => {
            "Processo GPU encerrado".to_string()
        }
        _ => format!("Falha de processo WebView2 (código {})", kind.0),
    }
}

fn create_container_window(parent_hwnd: HWND, rect: Rect) -> windows_core::Result<HWND> {
    let class_w = to_wide(CONTAINER_CLASS_NAME);
    let title_w = to_wide("");
    let hinstance = current_hinstance();
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
            rect.x,
            rect.y,
            rect.w.max(1),
            rect.h.max(1),
            Some(parent_hwnd),
            None,
            Some(hinstance),
            None,
        )
    }
}

fn center_over_owner(owner: HWND, width: i32, height: i32) -> (i32, i32) {
    let mut rc = RECT::default();
    if !owner.0.is_null() && unsafe { GetWindowRect(owner, &mut rc).is_ok() } {
        let cx = rc.left + ((rc.right - rc.left) - width) / 2;
        let cy = rc.top + ((rc.bottom - rc.top) - height) / 2;
        (cx.max(0), cy.max(0))
    } else {
        (CW_USEDEFAULT, CW_USEDEFAULT)
    }
}

fn ensure_window_classes() {
    REGISTER_CLASSES_ONCE.call_once(|| {
        let hinstance = current_hinstance();
        let bg_brush = unsafe { CreateSolidBrush(DARK_BG_COLORREF) };
        let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() };

        let container_w = to_wide(CONTAINER_CLASS_NAME);
        let container_cls = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(container_wnd_proc),
            hInstance: hinstance,
            hCursor: cursor,
            hbrBackground: bg_brush,
            lpszClassName: PCWSTR(container_w.as_ptr()),
            ..Default::default()
        };
        unsafe {
            RegisterClassExW(&container_cls);
        }

        let popout_w = to_wide(POPOUT_CLASS_NAME);
        let popout_cls = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(popout_wnd_proc),
            hInstance: hinstance,
            hCursor: cursor,
            hbrBackground: bg_brush,
            lpszClassName: PCWSTR(popout_w.as_ptr()),
            ..Default::default()
        };
        unsafe {
            RegisterClassExW(&popout_cls);
        }

        let ext_popup_w = to_wide(EXT_POPUP_CLASS_NAME);
        let ext_popup_cls = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(ext_popup_wnd_proc),
            hInstance: hinstance,
            hCursor: cursor,
            hbrBackground: bg_brush,
            lpszClassName: PCWSTR(ext_popup_w.as_ptr()),
            ..Default::default()
        };
        unsafe {
            RegisterClassExW(&ext_popup_cls);
        }
    });
}

unsafe extern "system" fn container_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn popout_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCCREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SIZE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const PopoutWindowData;
            if !ptr.is_null() {
                let data = &*ptr;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(1);
                let h = (rc.bottom - rc.top).max(1);
                if IsWindow(Some(data.container_hwnd)).as_bool() {
                    let _ = SetWindowPos(
                        data.container_hwnd,
                        Some(HWND_TOP),
                        0,
                        0,
                        w,
                        h,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
                if let Some(ctrl) = data.controller.borrow().as_ref() {
                    let _ = ctrl.SetBounds(RECT {
                        left: 0,
                        top: 0,
                        right: w,
                        bottom: h,
                    });
                    let _ = ctrl.NotifyParentWindowPositionChanged();
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const PopoutWindowData;
            if !ptr.is_null() {
                let data = &*ptr;
                if IsWindow(Some(data.container_hwnd)).as_bool()
                    && IsWindow(Some(data.main_hwnd)).as_bool()
                {
                    let _ = SetParent(data.container_hwnd, Some(data.main_hwnd));
                }
                data.detached.store(false, Ordering::Release);
                data.popout_hwnd_cell.set(0);
                data.events.emit(WebViewEvent::HistoryNote {
                    account_id: data.account_id.clone(),
                    message: "Janela destacada fechada — conta reacoplada".to_string(),
                });
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut PopoutWindowData;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn ext_popup_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCCREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SIZE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const ExtensionPopupData;
            if !ptr.is_null() {
                let data = &*ptr;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(1);
                let h = (rc.bottom - rc.top).max(1);
                if let Some(ctrl) = data.controller.borrow().as_ref() {
                    let _ = ctrl.SetBounds(RECT {
                        left: 0,
                        top: 0,
                        right: w,
                        bottom: h,
                    });
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut ExtensionPopupData;
            if !ptr.is_null() {
                let boxed = Box::from_raw(ptr);
                if let Some(ctrl) = boxed.controller.borrow_mut().take() {
                    let _ = ctrl.Close();
                }
                drop(boxed);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn current_hinstance() -> HINSTANCE {
    unsafe { GetModuleHandleW(PCWSTR::null()) }
        .map(HINSTANCE::from)
        .unwrap_or_default()
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
