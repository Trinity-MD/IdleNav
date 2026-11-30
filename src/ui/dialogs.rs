use crate::config::{
    AccountConfig, DEFAULT_AUTO_OPTIMIZE_THRESHOLD_MB, DEFAULT_GAME_URL, DEFAULT_GROUP,
};
use std::path::PathBuf;
use std::sync::Once;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, CreateFontW, DEFAULT_CHARSET,
    DEFAULT_PITCH, DeleteObject, FF_DONTCARE, FW_NORMAL, HBRUSH, HFONT, HGDIOBJ,
    OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::BST_CHECKED;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
    SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CreateWindowExW,
    DefWindowProcW, DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL, ES_NUMBER, GWLP_USERDATA,
    GetMessageW, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, HMENU, IDC_ARROW, IDCANCEL, IDOK, IsDialogMessageW, LoadCursorW,
    MB_ICONERROR, MB_OK, MSG, MessageBoxW, PostQuitMessage, RegisterClassW, SM_CXSCREEN,
    SM_CYSCREEN, SW_SHOW, SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_EX_DLGMODALFRAME, WS_GROUP, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows_core::{PCWSTR, w};

#[derive(Debug, Clone)]
pub struct AccountDialogResult {
    pub name: String,
    pub url: String,
    pub group: String,
    pub auto_start: bool,
    pub auto_optimize_enabled: bool,
    pub auto_optimize_threshold_mb: u32,
}

const ID_EDIT_NAME: usize = 101;
const ID_EDIT_URL: usize = 102;
const ID_EDIT_GROUP: usize = 103;
const ID_CHK_AUTO_START: usize = 104;
const ID_CHK_AUTO_OPT: usize = 105;
const ID_EDIT_THRESHOLD: usize = 106;

static REGISTER_DIALOG_CLASS: Once = Once::new();
const DIALOG_CLASS_NAME: PCWSTR = w!("IdleNavAccountDialog");

struct DialogState {
    edit_name: HWND,
    edit_url: HWND,
    edit_group: HWND,
    chk_auto_start: HWND,
    chk_auto_opt: HWND,
    edit_threshold: HWND,
    font: HFONT,
    done: bool,
    result: Option<AccountDialogResult>,
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn read_window_text(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len as usize) + 1];
    let read = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if read <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..read as usize])
}

pub fn show_error_box(owner: HWND, title: &str, message: &str) {
    let title_w = to_wide(title);
    let msg_w = to_wide(message);
    let owner_opt = (!owner.is_invalid()).then_some(owner);
    unsafe {
        MessageBoxW(
            owner_opt,
            PCWSTR(msg_w.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn new() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        // S_OK (0) or S_FALSE (1) both require a matching CoUninitialize.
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

pub fn pick_extension_folder(owner: HWND) -> Option<PathBuf> {
    let _com = ComGuard::new();
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dialog.GetOptions().ok()?;
        dialog
            .SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST)
            .ok()?;
        let _ = dialog.SetTitle(w!("Selecionar pasta da extensão (unpacked)"));

        let owner_opt = (!owner.is_invalid()).then_some(owner);
        if dialog.Show(owner_opt).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        if pwstr.is_null() {
            return None;
        }
        let path_str = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0 as *const _));
        path_str.map(PathBuf::from)
    }
}

fn ensure_dialog_class() {
    REGISTER_DIALOG_CLASS.call_once(|| unsafe {
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(dialog_wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as *mut _),
            lpszClassName: DIALOG_CLASS_NAME,
            ..Default::default()
        };
        RegisterClassW(&wc);
    });
}

unsafe extern "system" fn dialog_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let ctrl_id = (wparam.0 & 0xFFFF) as i32;
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DialogState };
            if !state_ptr.is_null() {
                let state = unsafe { &mut *state_ptr };
                if ctrl_id == IDOK.0 {
                    let name = unsafe { read_window_text(state.edit_name) }.trim().to_string();
                    if name.is_empty() {
                        show_error_box(
                            hwnd,
                            "Campo obrigatório",
                            "Informe um nome para a conta.",
                        );
                        unsafe {
                            let _ = SetFocus(Some(state.edit_name));
                        }
                        return LRESULT(0);
                    }
                    let raw_url = unsafe { read_window_text(state.edit_url) }.trim().to_string();
                    let url = if raw_url.is_empty() {
                        DEFAULT_GAME_URL.to_string()
                    } else {
                        raw_url
                    };
                    let raw_group = unsafe { read_window_text(state.edit_group) }.trim().to_string();
                    let group = if raw_group.is_empty() {
                        DEFAULT_GROUP.to_string()
                    } else {
                        raw_group
                    };
                    let auto_start = unsafe {
                        SendMessageW(state.chk_auto_start, BM_GETCHECK, None, None).0 as u32
                            == BST_CHECKED.0
                    };
                    let auto_optimize_enabled = unsafe {
                        SendMessageW(state.chk_auto_opt, BM_GETCHECK, None, None).0 as u32
                            == BST_CHECKED.0
                    };
                    let threshold_text = unsafe { read_window_text(state.edit_threshold) };
                    let parsed_threshold = threshold_text
                        .trim()
                        .parse::<u32>()
                        .unwrap_or(DEFAULT_AUTO_OPTIMIZE_THRESHOLD_MB)
                        .max(128);

                    state.result = Some(AccountDialogResult {
                        name,
                        url,
                        group,
                        auto_start,
                        auto_optimize_enabled,
                        auto_optimize_threshold_mb: parsed_threshold,
                    });
                    state.done = true;
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                    return LRESULT(0);
                } else if ctrl_id == IDCANCEL.0 {
                    state.result = None;
                    state.done = true;
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                    return LRESULT(0);
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DialogState };
            if !state_ptr.is_null() {
                let state = unsafe { &mut *state_ptr };
                state.result = None;
                state.done = true;
            }
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DialogState };
            if !state_ptr.is_null() {
                let state = unsafe { &mut *state_ptr };
                state.done = true;
                if !state.font.is_invalid() {
                    unsafe {
                        let _ = DeleteObject(HGDIOBJ(state.font.0));
                    }
                    state.font = HFONT::default();
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn show_account_dialog(
    owner: HWND,
    existing: Option<&AccountConfig>,
) -> Option<AccountDialogResult> {
    ensure_dialog_class();

    let dlg_w = 430;
    let dlg_h = 330;

    let (x, y) = unsafe {
        let mut rc = RECT::default();
        if !owner.is_invalid() && GetWindowRect(owner, &mut rc).is_ok() {
            let ox = rc.left + ((rc.right - rc.left) - dlg_w) / 2;
            let oy = rc.top + ((rc.bottom - rc.top) - dlg_h) / 2;
            (ox.max(20), oy.max(20))
        } else {
            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            (((sw - dlg_w) / 2).max(20), ((sh - dlg_h) / 2).max(20))
        }
    };

    let title = if existing.is_some() {
        w!("Editar conta")
    } else {
        w!("Nova conta")
    };

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let owner_opt = (!owner.is_invalid()).then_some(owner);

    let dlg = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(WS_EX_DLGMODALFRAME.0),
            DIALOG_CLASS_NAME,
            title,
            WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0),
            x,
            y,
            dlg_w,
            dlg_h,
            owner_opt,
            None,
            Some(hinstance.into()),
            None,
        )
    }
    .ok()?;

    let font = unsafe {
        CreateFontW(
            -14,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
            w!("Segoe UI"),
        )
    };

    let apply_font = |ctrl: HWND| unsafe {
        SendMessageW(
            ctrl,
            WM_SETFONT,
            Some(WPARAM(font.0 as usize)),
            Some(LPARAM(1)),
        );
    };

    let create_ctrl = |class: PCWSTR,
                       text: PCWSTR,
                       style: u32,
                       ex_style: u32,
                       cx: i32,
                       cy: i32,
                       cw: i32,
                       ch: i32,
                       id: usize|
     -> HWND {
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(ex_style),
                class,
                text,
                WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | style),
                cx,
                cy,
                cw,
                ch,
                Some(dlg),
                Some(HMENU(id as *mut _)),
                Some(hinstance.into()),
                None,
            )
        }
        .unwrap_or_default();
        apply_font(hwnd);
        hwnd
    };

    let default_name = existing.map(|a| a.name.as_str()).unwrap_or("");
    let default_url = existing.map(|a| a.url.as_str()).unwrap_or(DEFAULT_GAME_URL);
    let default_group = existing.map(|a| a.group.as_str()).unwrap_or(DEFAULT_GROUP);
    let default_auto_start = existing.map(|a| a.auto_start).unwrap_or(true);
    let default_auto_opt = existing.map(|a| a.auto_optimize_enabled).unwrap_or(false);
    let default_threshold = existing
        .map(|a| a.auto_optimize_threshold_mb)
        .unwrap_or(DEFAULT_AUTO_OPTIMIZE_THRESHOLD_MB);

    let name_w = to_wide(default_name);
    let url_w = to_wide(default_url);
    let group_w = to_wide(default_group);
    let threshold_w = to_wide(&default_threshold.to_string());

    // Labels and inputs
    create_ctrl(w!("STATIC"), w!("Nome da conta:"), 0, 0, 18, 16, 120, 20, 0);
    let edit_name = create_ctrl(
        w!("EDIT"),
        PCWSTR(name_w.as_ptr()),
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        0,
        18,
        38,
        378,
        26,
        ID_EDIT_NAME,
    );

    create_ctrl(w!("STATIC"), w!("URL:"), 0, 0, 18, 74, 120, 20, 0);
    let edit_url = create_ctrl(
        w!("EDIT"),
        PCWSTR(url_w.as_ptr()),
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        0,
        18,
        96,
        378,
        26,
        ID_EDIT_URL,
    );

    create_ctrl(w!("STATIC"), w!("Grupo:"), 0, 0, 18, 132, 120, 20, 0);
    let edit_group = create_ctrl(
        w!("EDIT"),
        PCWSTR(group_w.as_ptr()),
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        0,
        18,
        154,
        378,
        26,
        ID_EDIT_GROUP,
    );

    let chk_auto_start = create_ctrl(
        w!("BUTTON"),
        w!("Iniciar automaticamente ao abrir"),
        WS_TABSTOP.0 | WS_GROUP.0 | BS_AUTOCHECKBOX as u32,
        0,
        18,
        194,
        300,
        22,
        ID_CHK_AUTO_START,
    );
    if default_auto_start {
        unsafe {
            SendMessageW(
                chk_auto_start,
                BM_SETCHECK,
                Some(WPARAM(BST_CHECKED.0 as usize)),
                None,
            );
        }
    }

    let chk_auto_opt = create_ctrl(
        w!("BUTTON"),
        w!("Otimizar sozinho acima de (MB):"),
        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
        0,
        18,
        224,
        232,
        22,
        ID_CHK_AUTO_OPT,
    );
    if default_auto_opt {
        unsafe {
            SendMessageW(
                chk_auto_opt,
                BM_SETCHECK,
                Some(WPARAM(BST_CHECKED.0 as usize)),
                None,
            );
        }
    }

    let edit_threshold = create_ctrl(
        w!("EDIT"),
        PCWSTR(threshold_w.as_ptr()),
        WS_TABSTOP.0 | WS_BORDER.0 | ES_NUMBER as u32 | ES_AUTOHSCROLL as u32,
        0,
        256,
        222,
        76,
        25,
        ID_EDIT_THRESHOLD,
    );

    create_ctrl(
        w!("BUTTON"),
        w!("Salvar"),
        WS_TABSTOP.0 | WS_GROUP.0 | BS_DEFPUSHBUTTON as u32,
        0,
        214,
        258,
        88,
        28,
        IDOK.0 as usize,
    );
    create_ctrl(
        w!("BUTTON"),
        w!("Cancelar"),
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        0,
        308,
        258,
        88,
        28,
        IDCANCEL.0 as usize,
    );

    let mut state = Box::new(DialogState {
        edit_name,
        edit_url,
        edit_group,
        chk_auto_start,
        chk_auto_opt,
        edit_threshold,
        font,
        done: false,
        result: None,
    });

    unsafe {
        SetWindowLongPtrW(dlg, GWLP_USERDATA, (&mut *state as *mut DialogState) as isize);
        if !owner.is_invalid() {
            let _ = EnableWindow(owner, false);
        }
        let _ = SetWindowPos(dlg, None, x, y, dlg_w, dlg_h, SWP_NOZORDER);
        let _ = ShowWindow(dlg, SW_SHOW);
        let _ = SetFocus(Some(edit_name));

        let mut msg = MSG::default();
        while !state.done {
            let ret = GetMessageW(&mut msg, None, 0, 0);
            if ret.0 <= 0 {
                if ret.0 == 0 {
                    PostQuitMessage(msg.wParam.0 as i32);
                }
                break;
            }
            if !IsDialogMessageW(dlg, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        if !owner.is_invalid() {
            let _ = EnableWindow(owner, true);
            let _ = SetForegroundWindow(owner);
        }
        if !state.font.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(state.font.0));
            state.font = HFONT::default();
        }
    }

    state.result.take()
}
