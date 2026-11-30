use crate::monitor::format_memory_mb;
use std::mem::size_of;
use std::ptr::null_mut;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, LoadIconW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, TrackPopupMenu, GWL_EXSTYLE, HICON, ICONINFO, IDI_APPLICATION,
    MF_SEPARATOR, MF_STRING, SM_CXVIRTUALSCREEN, SM_XVIRTUALSCREEN, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP,
    WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WS_EX_APPWINDOW,
    WS_EX_TOOLWINDOW,
};

/// Custom window message emitted by the Windows notification area icon.
pub const WM_TRAY_ICON: u32 = WM_APP + 101;

const TRAY_ICON_UID: u32 = 1;
const CMD_RESTORE: usize = 1001;
const CMD_OPTIMIZE_GC: usize = 1002;
const CMD_EXIT: usize = 1003;

/// Actions returned from handling a tray icon callback message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    None,
    Restore,
    OptimizeGcAll,
    Exit,
}

/// Manages the system tray icon, dynamic tooltip, context menu, and off-screen window hiding.
pub struct TrayManager {
    hwnd: HWND,
    icon: HICON,
    owns_icon: bool,
    added: bool,
    is_in_tray: bool,
    saved_rect: RECT,
}

impl TrayManager {
    /// Creates and registers the system tray icon for `hwnd`.
    pub fn new(hwnd: HWND) -> Self {
        let (icon, owns_icon) = create_tray_icon();

        let mut saved_rect = RECT::default();
        unsafe {
            let _ = GetWindowRect(hwnd, &mut saved_rect);
        }

        let mut nid = base_notify_icon_data(hwnd);
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_ICON;
        nid.hIcon = icon;
        nid.szTip = encode_tray_tip("IdleNav");

        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.as_bool();

        Self {
            hwnd,
            icon,
            owns_icon,
            added,
            is_in_tray: false,
            saved_rect,
        }
    }

    /// Updates the tray icon tooltip with active account count and total RAM usage.
    pub fn update_tooltip(&self, active_accounts: usize, total_ram_mb: f32) {
        if !self.added {
            return;
        }

        let ram_text = format_memory_mb(total_ram_mb);
        let tip = format!("IdleNav — {active_accounts} ativa(s) | {ram_text}");

        let mut nid = base_notify_icon_data(self.hwnd);
        nid.uFlags = NIF_TIP;
        nid.szTip = encode_tray_tip(&tip);

        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    /// Moves the main window off-screen and hides it from the taskbar without minimizing or hiding
    /// `WS_VISIBLE`, keeping WebView2 renderers unthrottled during background idle farming.
    pub fn hide_to_tray(&mut self) {
        if !self.is_in_tray {
            let mut rect = RECT::default();
            if unsafe { GetWindowRect(self.hwnd, &mut rect) }.is_ok() {
                self.saved_rect = rect;
            }
        }

        let ex_style = unsafe { GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) };
        let new_style = (ex_style | (WS_EX_TOOLWINDOW.0 as isize)) & !(WS_EX_APPWINDOW.0 as isize);
        unsafe {
            let _ = SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, new_style);
        }

        let x = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN) + 200 };
        let w = (self.saved_rect.right - self.saved_rect.left).max(320);
        let h = (self.saved_rect.bottom - self.saved_rect.top).max(240);

        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                x,
                0,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }

        self.is_in_tray = true;
    }

    /// Restores the main window from off-screen back to its saved coordinates and taskbar presence.
    pub fn restore_from_tray(&mut self) {
        if !self.is_in_tray {
            unsafe {
                let _ = SetForegroundWindow(self.hwnd);
            }
            return;
        }

        let ex_style = unsafe { GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) };
        let new_style = (ex_style | (WS_EX_APPWINDOW.0 as isize)) & !(WS_EX_TOOLWINDOW.0 as isize);
        unsafe {
            let _ = SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, new_style);
        }

        let w = (self.saved_rect.right - self.saved_rect.left).max(320);
        let h = (self.saved_rect.bottom - self.saved_rect.top).max(240);

        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                self.saved_rect.left,
                self.saved_rect.top,
                w,
                h,
                SWP_NOZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
            let _ = SetForegroundWindow(self.hwnd);
        }

        self.is_in_tray = false;
    }

    /// Returns `true` while the main window is parked off-screen in tray mode.
    pub fn is_in_tray(&self) -> bool {
        self.is_in_tray
    }

    /// Handles a `WM_TRAY_ICON` callback message and executes/returns the resulting `TrayCommand`.
    pub fn handle_tray_message(&mut self, lparam: LPARAM) -> TrayCommand {
        let msg = (lparam.0 & 0xFFFF) as u32;
        match msg {
            WM_LBUTTONDBLCLK | WM_LBUTTONUP => {
                self.restore_from_tray();
                TrayCommand::Restore
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => self.show_context_menu(),
            _ => TrayCommand::None,
        }
    }

    fn show_context_menu(&mut self) -> TrayCommand {
        let Ok(hmenu) = (unsafe { CreatePopupMenu() }) else {
            return TrayCommand::None;
        };

        let mut command = TrayCommand::None;
        unsafe {
            let _ = AppendMenuW(hmenu, MF_STRING, CMD_RESTORE, w!("Restaurar IdleNav"));
            let _ = AppendMenuW(hmenu, MF_STRING, CMD_OPTIMIZE_GC, w!("Otimizar GC (todas)"));
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(hmenu, MF_STRING, CMD_EXIT, w!("Sair"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);

            let selected = TrackPopupMenu(
                hmenu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                None,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(hmenu);

            match selected.0 as usize {
                CMD_RESTORE => {
                    self.restore_from_tray();
                    command = TrayCommand::Restore;
                }
                CMD_OPTIMIZE_GC => {
                    command = TrayCommand::OptimizeGcAll;
                }
                CMD_EXIT => {
                    command = TrayCommand::Exit;
                }
                _ => {}
            }
        }

        command
    }
}

impl Drop for TrayManager {
    fn drop(&mut self) {
        if self.added {
            let nid = base_notify_icon_data(self.hwnd);
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.added = false;
        }

        if self.owns_icon && !self.icon.is_invalid() {
            unsafe {
                let _ = DestroyIcon(self.icon);
            }
            self.icon = HICON::default();
        }
    }
}

fn base_notify_icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_UID,
        ..Default::default()
    }
}

/// Encodes `text` into a null-terminated UTF-16 `szTip` buffer (at most 127 code units + null).
fn encode_tray_tip(text: &str) -> [u16; 128] {
    let mut buf = [0u16; 128];
    for (dst, unit) in buf[..127].iter_mut().zip(text.encode_utf16()) {
        *dst = unit;
    }
    buf
}

/// Programmatically builds a 32x32 dark-indigo/emerald icon via `CreateIconIndirect`,
/// returning `None` if GDI icon creation fails.
pub fn create_app_icon(size: i32) -> Option<HICON> {
    build_custom_icon(size)
}

/// Programmatically builds a 32x32 dark-indigo/emerald icon via `CreateIconIndirect`,
/// falling back to `IDI_APPLICATION` if GDI icon creation fails.
fn create_tray_icon() -> (HICON, bool) {
    if let Some(icon) = build_custom_icon(32) {
        return (icon, true);
    }

    let fallback = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default();
    (fallback, false)
}

fn build_custom_icon(size: i32) -> Option<HICON> {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size, // top-down BGRA DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bits_ptr: *mut core::ffi::c_void = null_mut();
    let color_bmp: HBITMAP =
        unsafe { CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0) }.ok()?;
    if bits_ptr.is_null() {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(color_bmp.0));
        }
        return None;
    }

    let pixel_count = (size * size) as usize;
    let pixels = unsafe { std::slice::from_raw_parts_mut(bits_ptr.cast::<[u8; 4]>(), pixel_count) };
    render_badge_pixels(pixels, size);

    // 1-bpp monochrome AND mask (all zeros => alpha channel controls transparency).
    let mask_stride_bytes = ((size as usize + 31) / 32) * 4;
    let mask_bytes = vec![0u8; mask_stride_bytes * size as usize];
    let mask_bmp = unsafe { CreateBitmap(size, size, 1, 1, Some(mask_bytes.as_ptr().cast())) };
    if mask_bmp.is_invalid() {
        unsafe {
            let _ = DeleteObject(HGDIOBJ(color_bmp.0));
        }
        return None;
    }

    let icon_info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };

    let icon_res = unsafe { CreateIconIndirect(&icon_info) };

    unsafe {
        let _ = DeleteObject(HGDIOBJ(mask_bmp.0));
        let _ = DeleteObject(HGDIOBJ(color_bmp.0));
    }

    icon_res.ok().filter(|h| !h.is_invalid())
}

/// Renders a dark-indigo rounded badge with an emerald geometric emblem into a BGRA pixel buffer.
fn render_badge_pixels(pixels: &mut [[u8; 4]], size: i32) {
    let half = (size as f32 - 1.0) * 0.5;
    let badge_half = half - 1.5;
    let corner_r = 6.5_f32;

    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 - half).abs();
            let dy = (y as f32 - half).abs();

            // Signed distance to rounded square badge.
            let qx = (dx - (badge_half - corner_r)).max(0.0);
            let qy = (dy - (badge_half - corner_r)).max(0.0);
            let sd_badge = (qx * qx + qy * qy).sqrt() - corner_r;

            let idx = (y * size + x) as usize;
            if sd_badge > 0.75 {
                pixels[idx] = [0, 0, 0, 0];
                continue;
            }

            let badge_alpha = ((0.75 - sd_badge).clamp(0.0, 1.0) * 255.0) as u8;

            // Emerald border highlight + diamond/ring core inside dark-indigo background.
            let diamond_dist = (dx + dy) - (badge_half * 0.62);
            let inner_diamond_dist = (dx + dy) - (badge_half * 0.30);

            let (r, g, b) = if sd_badge > -1.4 {
                // Crisp indigo-violet rim
                (79u8, 70u8, 229u8)
            } else if diamond_dist <= 0.0 && inner_diamond_dist >= -0.8 {
                // Emerald core emblem (#10B981 / #34D399)
                if inner_diamond_dist < 0.8 {
                    (52u8, 211u8, 153u8)
                } else {
                    (16u8, 185u8, 129u8)
                }
            } else if inner_diamond_dist < -0.8 {
                // Deep indigo center
                (30u8, 27u8, 75u8)
            } else {
                // Dark indigo body (#1E1B4B -> #252262 gradient)
                let t = (y as f32 / size as f32).clamp(0.0, 1.0);
                let r = (30.0 + t * 14.0) as u8;
                let g = (27.0 + t * 12.0) as u8;
                let b = (75.0 + t * 32.0) as u8;
                (r, g, b)
            };

            // BGRA byte order for 32-bit Windows DIB.
            pixels[idx] = [b, g, r, badge_alpha];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_tray_tip_truncates_safely_with_null_terminator() {
        let short = encode_tray_tip("IdleNav");
        assert_eq!(short[7], 0);
        assert_eq!(String::from_utf16_lossy(&short[..7]), "IdleNav");

        let long_text = "A".repeat(200);
        let encoded = encode_tray_tip(&long_text);
        assert_eq!(encoded.len(), 128);
        assert_eq!(encoded[127], 0);
        assert!(encoded[..127].iter().all(|&u| u == b'A' as u16));
    }

    #[test]
    fn custom_tray_icon_creation_succeeds_on_windows() {
        let icon = build_custom_icon(32).expect("expected CreateIconIndirect to succeed");
        assert!(!icon.is_invalid());
        unsafe {
            let _ = DestroyIcon(icon);
        }
    }
}
