pub mod dialogs;
pub mod layout;

use crate::config::LayoutMode;
use crate::state::{
    AccountRuntime, AccountStatus, GlobalTelemetry, InspectorTab, LoadedExtensionInfo,
    TelemetrySample, UiAction,
};
use layout::{AppLayout, Rect, TileLayout};
use std::collections::VecDeque;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WHOLE_WORD, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, GetDC, HBITMAP, HDC, HGDIOBJ, PAINTSTRUCT,
    ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows_core::w;

macro_rules! pt2 {
    ($x:expr, $y:expr) => {{
        let mut p = D2D1_ELLIPSE::default().point;
        p.X = $x;
        p.Y = $y;
        p
    }};
}

const fn hex_color(hex: u32, alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a: alpha,
    }
}

const COLOR_WINDOW_BG: D2D1_COLOR_F = hex_color(0x0D0F14, 1.0);
const COLOR_PANEL_BG: D2D1_COLOR_F = hex_color(0x12151E, 1.0);
const COLOR_CARD_BG: D2D1_COLOR_F = hex_color(0x191D29, 1.0);
const COLOR_HOVER_BG: D2D1_COLOR_F = hex_color(0x222738, 1.0);
const COLOR_BORDER: D2D1_COLOR_F = hex_color(0x252A3A, 1.0);
const COLOR_TEXT_PRIMARY: D2D1_COLOR_F = hex_color(0xE6EAF2, 1.0);
const COLOR_TEXT_SECONDARY: D2D1_COLOR_F = hex_color(0x8E97AE, 1.0);
const COLOR_TEXT_MUTED: D2D1_COLOR_F = hex_color(0x5E677D, 1.0);
const COLOR_INDIGO: D2D1_COLOR_F = hex_color(0x6366F1, 1.0);
const COLOR_INDIGO_SOFT: D2D1_COLOR_F = hex_color(0x6366F1, 0.20);
const COLOR_GREEN: D2D1_COLOR_F = hex_color(0x22C55E, 1.0);
const COLOR_GREEN_FILL: D2D1_COLOR_F = hex_color(0x22C55E, 0.18);
const COLOR_BLUE: D2D1_COLOR_F = hex_color(0x3B82F6, 1.0);
const COLOR_BLUE_FILL: D2D1_COLOR_F = hex_color(0x3B82F6, 0.18);
const COLOR_AMBER: D2D1_COLOR_F = hex_color(0xF59E0B, 1.0);
const COLOR_RED: D2D1_COLOR_F = hex_color(0xEF4444, 1.0);
const COLOR_RED_SOFT: D2D1_COLOR_F = hex_color(0xEF4444, 0.18);

#[derive(Debug, Clone)]
pub struct HitZone {
    pub rect: Rect,
    pub action: UiAction,
    #[allow(dead_code)]
    pub tooltip: String,
}

struct PaletteBrushes {
    panel_bg: ID2D1SolidColorBrush,
    card_bg: ID2D1SolidColorBrush,
    hover_bg: ID2D1SolidColorBrush,
    border: ID2D1SolidColorBrush,
    text_primary: ID2D1SolidColorBrush,
    text_secondary: ID2D1SolidColorBrush,
    text_muted: ID2D1SolidColorBrush,
    indigo: ID2D1SolidColorBrush,
    indigo_soft: ID2D1SolidColorBrush,
    green: ID2D1SolidColorBrush,
    green_fill: ID2D1SolidColorBrush,
    blue: ID2D1SolidColorBrush,
    blue_fill: ID2D1SolidColorBrush,
    amber: ID2D1SolidColorBrush,
    red: ID2D1SolidColorBrush,
    red_soft: ID2D1SolidColorBrush,
}

impl PaletteBrushes {
    fn new(rt: &ID2D1DCRenderTarget) -> windows_core::Result<Self> {
        let mk = |c: D2D1_COLOR_F| unsafe { rt.CreateSolidColorBrush(&c, None) };
        Ok(Self {
            panel_bg: mk(COLOR_PANEL_BG)?,
            card_bg: mk(COLOR_CARD_BG)?,
            hover_bg: mk(COLOR_HOVER_BG)?,
            border: mk(COLOR_BORDER)?,
            text_primary: mk(COLOR_TEXT_PRIMARY)?,
            text_secondary: mk(COLOR_TEXT_SECONDARY)?,
            text_muted: mk(COLOR_TEXT_MUTED)?,
            indigo: mk(COLOR_INDIGO)?,
            indigo_soft: mk(COLOR_INDIGO_SOFT)?,
            green: mk(COLOR_GREEN)?,
            green_fill: mk(COLOR_GREEN_FILL)?,
            blue: mk(COLOR_BLUE)?,
            blue_fill: mk(COLOR_BLUE_FILL)?,
            amber: mk(COLOR_AMBER)?,
            red: mk(COLOR_RED)?,
            red_soft: mk(COLOR_RED_SOFT)?,
        })
    }
}

struct TextFormats {
    f11_reg: IDWriteTextFormat,
    f11_reg_right: IDWriteTextFormat,
    f11_semi: IDWriteTextFormat,
    f11_semi_center: IDWriteTextFormat,
    #[allow(dead_code)]
    f12_reg: IDWriteTextFormat,
    f12_reg_center_wrap: IDWriteTextFormat,
    f12_semi: IDWriteTextFormat,
    f12_semi_center: IDWriteTextFormat,
    f13_semi: IDWriteTextFormat,
    f15_bold: IDWriteTextFormat,
    f15_bold_center: IDWriteTextFormat,
}

impl TextFormats {
    fn create_fmt(
        dw: &IDWriteFactory,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: DWRITE_TEXT_ALIGNMENT,
        wrap: bool,
    ) -> windows_core::Result<IDWriteTextFormat> {
        unsafe {
            let fmt = dw.CreateTextFormat(
                w!("Segoe UI"),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("pt-BR"),
            )?;
            fmt.SetTextAlignment(align)?;
            fmt.SetParagraphAlignment(if wrap {
                DWRITE_PARAGRAPH_ALIGNMENT_NEAR
            } else {
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER
            })?;
            fmt.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WHOLE_WORD
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            })?;
            if !wrap {
                if let Ok(ellipsis) = dw.CreateEllipsisTrimmingSign(&fmt) {
                    let trimming = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    let _ = fmt.SetTrimming(&trimming, &ellipsis);
                }
            }
            Ok(fmt)
        }
    }

    fn new(dw: &IDWriteFactory) -> windows_core::Result<Self> {
        Ok(Self {
            f11_reg: Self::create_fmt(dw, 11.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, false)?,
            f11_reg_right: Self::create_fmt(dw, 11.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING, false)?,
            f11_semi: Self::create_fmt(dw, 11.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, false)?,
            f11_semi_center: Self::create_fmt(dw, 11.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, false)?,
            f12_reg: Self::create_fmt(dw, 12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, false)?,
            f12_reg_center_wrap: Self::create_fmt(dw, 12.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER, true)?,
            f12_semi: Self::create_fmt(dw, 12.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, false)?,
            f12_semi_center: Self::create_fmt(dw, 12.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, false)?,
            f13_semi: Self::create_fmt(dw, 13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, false)?,
            f15_bold: Self::create_fmt(dw, 15.0, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING, false)?,
            f15_bold_center: Self::create_fmt(dw, 15.0, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER, false)?,
        })
    }
}

pub struct UiRenderer {
    d2d_factory: ID2D1Factory,
    dc_target: ID2D1DCRenderTarget,
    brushes: PaletteBrushes,
    formats: TextFormats,
    mem_dc: HDC,
    mem_bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    buf_w: i32,
    buf_h: i32,
    pub hit_zones: Vec<HitZone>,
    pub hovered_index: Option<usize>,
    last_cursor: Option<(i32, i32)>,
}

impl Drop for UiRenderer {
    fn drop(&mut self) {
        self.release_backbuffer();
    }
}

impl UiRenderer {
    pub fn new() -> windows_core::Result<Self> {
        let d2d_factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let dwrite_factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };

        let dc_target = Self::create_dc_target(&d2d_factory)?;
        let brushes = PaletteBrushes::new(&dc_target)?;
        let formats = TextFormats::new(&dwrite_factory)?;

        Ok(Self {
            d2d_factory,
            dc_target,
            brushes,
            formats,
            mem_dc: HDC::default(),
            mem_bmp: HBITMAP::default(),
            old_bmp: HGDIOBJ::default(),
            buf_w: 0,
            buf_h: 0,
            hit_zones: Vec::with_capacity(64),
            hovered_index: None,
            last_cursor: None,
        })
    }

    fn create_dc_target(factory: &ID2D1Factory) -> windows_core::Result<ID2D1DCRenderTarget> {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let target = unsafe { factory.CreateDCRenderTarget(&props)? };
        unsafe {
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        Ok(target)
    }

    fn release_backbuffer(&mut self) {
        unsafe {
            if !self.mem_dc.is_invalid() && !self.old_bmp.is_invalid() {
                SelectObject(self.mem_dc, self.old_bmp);
                self.old_bmp = HGDIOBJ::default();
            }
            if !self.mem_bmp.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(self.mem_bmp.0));
                self.mem_bmp = HBITMAP::default();
            }
            if !self.mem_dc.is_invalid() {
                let _ = DeleteDC(self.mem_dc);
                self.mem_dc = HDC::default();
            }
        }
        self.buf_w = 0;
        self.buf_h = 0;
    }

    fn ensure_backbuffer(&mut self, w: i32, h: i32) -> windows_core::Result<()> {
        if !self.mem_dc.is_invalid()
            && !self.mem_bmp.is_invalid()
            && self.buf_w == w
            && self.buf_h == h
        {
            return Ok(());
        }
        self.release_backbuffer();

        unsafe {
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(screen_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
            ReleaseDC(None, screen_dc);
            let bmp = match bmp {
                Ok(b) => b,
                Err(e) => {
                    let _ = DeleteDC(mem_dc);
                    return Err(e);
                }
            };
            let old_bmp = SelectObject(mem_dc, HGDIOBJ(bmp.0));
            self.mem_dc = mem_dc;
            self.mem_bmp = bmp;
            self.old_bmp = old_bmp;
            self.buf_w = w;
            self.buf_h = h;
        }
        Ok(())
    }

    pub fn set_hover(&mut self, x: i32, y: i32) -> bool {
        self.last_cursor = Some((x, y));
        let new_idx = self.hit_zones.iter().rposition(|z| z.rect.contains(x, y));
        let changed = new_idx != self.hovered_index;
        self.hovered_index = new_idx;
        changed
    }

    pub fn hit_test(&self, x: i32, y: i32) -> Option<UiAction> {
        self.hit_zones
            .iter()
            .rev()
            .find(|z| z.rect.contains(x, y))
            .map(|z| z.action.clone())
    }

    fn is_hovered(&self, rect: Rect) -> bool {
        self.last_cursor
            .map_or(false, |(mx, my)| rect.contains(mx, my))
    }

    fn push_zone(&mut self, rect: Rect, action: UiAction, tooltip: impl Into<String>) -> bool {
        let hovered = self.is_hovered(rect);
        self.hit_zones.push(HitZone {
            rect,
            action,
            tooltip: tooltip.into(),
        });
        hovered
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        hwnd: HWND,
        accounts: &[AccountRuntime],
        selected_id: Option<&str>,
        layout: &AppLayout,
        layout_mode: LayoutMode,
        inspector_tab: InspectorTab,
        global: &GlobalTelemetry,
        global_samples: &VecDeque<TelemetrySample>,
        tray_enabled: bool,
        eco_mode: bool,
    ) {
        let mut client_rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut client_rc);
        }
        let cw = (client_rc.right - client_rc.left).max(1);
        let ch = (client_rc.bottom - client_rc.top).max(1);

        if self.ensure_backbuffer(cw, ch).is_err() {
            return;
        }

        self.hit_zones.clear();

        let bind_rc = RECT {
            left: 0,
            top: 0,
            right: cw,
            bottom: ch,
        };
        if unsafe { self.dc_target.BindDC(self.mem_dc, &bind_rc) }.is_err() {
            return;
        }

        unsafe {
            self.dc_target.BeginDraw();
            self.dc_target.Clear(Some(&COLOR_WINDOW_BG));
        }

        self.draw_center_area(accounts, selected_id, layout, layout_mode);
        if !layout.sidebar_rect.is_empty() {
            self.draw_sidebar(accounts, selected_id, layout.sidebar_rect);
        }
        if !layout.inspector_rect.is_empty() {
            let selected_acc = selected_id.and_then(|id| accounts.iter().find(|a| a.config.id == id));
            self.draw_inspector(
                accounts,
                selected_acc,
                layout.inspector_rect,
                layout_mode,
                inspector_tab,
                global,
                global_samples,
            );
        }
        if !layout.status_bar_rect.is_empty() {
            self.draw_status_bar(layout, layout_mode, global, tray_enabled, eco_mode);
        }

        let end_res = unsafe { self.dc_target.EndDraw(None, None) };
        if end_res.is_err() {
            if let Ok(new_target) = Self::create_dc_target(&self.d2d_factory) {
                if let Ok(new_brushes) = PaletteBrushes::new(&new_target) {
                    self.dc_target = new_target;
                    self.brushes = new_brushes;
                }
            }
        }

        self.hovered_index = self
            .last_cursor
            .and_then(|(mx, my)| self.hit_zones.iter().rposition(|z| z.rect.contains(mx, my)));

        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_invalid() {
                let _ = BitBlt(hdc, 0, 0, cw, ch, Some(self.mem_dc), 0, 0, SRCCOPY);
            }
            let _ = EndPaint(hwnd, &ps);
        }
    }

    fn draw_sidebar(&mut self, accounts: &[AccountRuntime], selected_id: Option<&str>, rect: Rect) {
        self.fill_rect(rect, &self.brushes.panel_bg);
        self.draw_v_line(rect.right() as f32 - 0.5, rect.y as f32, rect.bottom() as f32);

        // Header
        self.draw_text(
            "IdleNav",
            Rect::new(rect.x + 14, rect.y + 8, rect.w - 58, 26),
            &self.formats.f15_bold,
            &self.brushes.text_primary,
        );
        let collapse_btn = Rect::new(rect.right() - 36, rect.y + 9, 24, 24);
        let hovered = self.push_zone(collapse_btn, UiAction::ToggleSidebar, "Recolher barra lateral");
        self.draw_button(
            collapse_btn,
            "«",
            &self.formats.f12_semi_center,
            false,
            hovered,
            false,
        );

        // Summary card
        let online = accounts
            .iter()
            .filter(|a| a.status == AccountStatus::Online)
            .count();
        let total = accounts.len();
        let total_accounts_ram: f32 = accounts.iter().map(|a| a.ram_ws_mb).sum();

        let summary_rect = Rect::new(rect.x + 10, rect.y + 42, rect.w - 20, 48);
        self.fill_rounded(summary_rect, 6.0, &self.brushes.card_bg);
        self.stroke_rounded(summary_rect, 6.0, &self.brushes.border, 1.0);
        self.draw_text(
            "Principal",
            Rect::new(summary_rect.x + 10, summary_rect.y + 6, summary_rect.w - 20, 18),
            &self.formats.f12_semi,
            &self.brushes.text_primary,
        );
        let summary_sub = format!("{online} de {total} ligadas · {total_accounts_ram:.0} MB");
        self.draw_text(
            &summary_sub,
            Rect::new(summary_rect.x + 10, summary_rect.y + 24, summary_rect.w - 20, 18),
            &self.formats.f11_reg,
            &self.brushes.text_secondary,
        );

        // Account rows
        let list_top = rect.y + 100;
        let list_bottom = (rect.bottom() - 52).max(list_top);
        let list_clip = d2d_rect(Rect::new(rect.x, list_top, rect.w - 1, list_bottom - list_top));
        unsafe {
            self.dc_target
                .PushAxisAlignedClip(&list_clip, D2D1_ANTIALIAS_MODE_ALIASED);
        }

        let mut row_y = list_top;
        for acc in accounts {
            if row_y >= list_bottom {
                break;
            }
            let row_rect = Rect::new(rect.x + 10, row_y, rect.w - 20, 46);
            let is_selected = selected_id == Some(acc.config.id.as_str());
            let hovered = self.push_zone(
                row_rect,
                UiAction::SelectAccount(acc.config.id.clone()),
                format!("Selecionar {}", acc.config.name),
            );

            let bg = if is_selected || hovered {
                &self.brushes.hover_bg
            } else {
                &self.brushes.card_bg
            };
            let border = if is_selected {
                &self.brushes.indigo
            } else {
                &self.brushes.border
            };
            self.fill_rounded(row_rect, 6.0, bg);
            self.stroke_rounded(row_rect, 6.0, border, if is_selected { 1.5 } else { 1.0 });

            // Avatar pill
            let avatar_rect = Rect::new(row_rect.x + 8, row_rect.y + 9, 28, 28);
            let avatar_bg = if is_selected {
                &self.brushes.indigo_soft
            } else {
                &self.brushes.panel_bg
            };
            self.fill_rounded(avatar_rect, 6.0, avatar_bg);
            self.draw_text(
                &acc.initials(),
                avatar_rect,
                &self.formats.f11_semi_center,
                &self.brushes.text_primary,
            );

            // Status dot
            self.draw_status_dot(
                row_rect.x as f32 + 34.0,
                row_rect.y as f32 + 34.0,
                3.5,
                &acc.status,
            );

            // Name & RAM
            self.draw_text(
                &acc.config.name,
                Rect::new(row_rect.x + 44, row_rect.y + 6, row_rect.w - 52, 18),
                &self.formats.f12_semi,
                &self.brushes.text_primary,
            );
            let sub = if acc.status.is_active() {
                if acc.is_detached {
                    format!("{:.0} MB · destacada", acc.ram_ws_mb)
                } else {
                    format!("{:.0} MB", acc.ram_ws_mb)
                }
            } else if acc.is_detached {
                "off · destacada".to_string()
            } else {
                "off".to_string()
            };
            self.draw_text(
                &sub,
                Rect::new(row_rect.x + 44, row_rect.y + 23, row_rect.w - 52, 16),
                &self.formats.f11_reg,
                &self.brushes.text_secondary,
            );

            row_y += 50;
        }

        unsafe {
            self.dc_target.PopAxisAlignedClip();
        }

        // Bottom "+ Nova conta" button
        let add_btn = Rect::new(rect.x + 10, rect.bottom() - 42, rect.w - 20, 32);
        let hovered = self.push_zone(add_btn, UiAction::AddAccountDialog, "Adicionar nova conta");
        self.draw_button(
            add_btn,
            "+ Nova conta",
            &self.formats.f12_semi_center,
            true,
            hovered,
            false,
        );
    }

    fn draw_center_area(
        &mut self,
        accounts: &[AccountRuntime],
        selected_id: Option<&str>,
        layout: &AppLayout,
        layout_mode: LayoutMode,
    ) {
        if layout.center_rect.is_empty() {
            return;
        }
        let has_top_tile = layout.tiles.iter().any(|t| t.is_top);
        if accounts.is_empty() || !has_top_tile {
            self.draw_welcome_card(accounts.is_empty(), layout.center_rect);
            return;
        }

        for tile in &layout.tiles {
            if !tile.is_top {
                continue;
            }
            self.draw_tile_header(tile, accounts, selected_id, layout_mode);
        }
    }

    fn draw_welcome_card(&mut self, no_accounts: bool, center_rect: Rect) {
        let card_w = 430.min((center_rect.w - 32).max(160));
        let card_h = 176.min((center_rect.h - 32).max(120));
        let card = Rect::new(
            center_rect.x + (center_rect.w - card_w) / 2,
            center_rect.y + (center_rect.h - card_h) / 2,
            card_w,
            card_h,
        );

        self.fill_rounded(card, 10.0, &self.brushes.panel_bg);
        self.stroke_rounded(card, 10.0, &self.brushes.border, 1.0);

        self.draw_text(
            "IdleNav — Navegador Multi-Conta",
            Rect::new(card.x + 18, card.y + 24, card.w - 36, 26),
            &self.formats.f15_bold_center,
            &self.brushes.text_primary,
        );
        self.draw_text(
            "Contas isoladas, sempre ativas e sem throttling",
            Rect::new(card.x + 18, card.y + 54, card.w - 36, 22),
            &self.formats.f12_reg_center_wrap,
            &self.brushes.text_secondary,
        );

        if no_accounts {
            let btn = Rect::new(card.x + (card.w - 220) / 2, card.y + 102, 220, 34);
            let hovered = self.push_zone(
                btn,
                UiAction::AddAccountDialog,
                "Criar sua primeira conta isolada",
            );
            self.draw_button(
                btn,
                "+ Adicionar primeira conta",
                &self.formats.f12_semi_center,
                true,
                hovered,
                false,
            );
        } else {
            self.draw_text(
                "Nenhuma conta ligada no painel principal.\nSelecione uma conta na barra lateral e clique em Ligar.",
                Rect::new(card.x + 20, card.y + 94, card.w - 40, 44),
                &self.formats.f12_reg_center_wrap,
                &self.brushes.text_muted,
            );
        }
    }

    fn draw_tile_header(
        &mut self,
        tile: &TileLayout,
        accounts: &[AccountRuntime],
        selected_id: Option<&str>,
        layout_mode: LayoutMode,
    ) {
        let h = tile.header_rect;
        if h.is_empty() {
            return;
        }
        let acc = accounts.iter().find(|a| a.config.id == tile.account_id);
        let is_selected = selected_id == Some(tile.account_id.as_str());

        self.fill_rect(h, &self.brushes.card_bg);
        self.draw_h_line(
            h.x as f32,
            h.right() as f32,
            h.bottom() as f32 - 0.5,
        );
        if is_selected {
            self.fill_rect(Rect::new(h.x, h.y, h.w, 2), &self.brushes.indigo);
        }

        // Action buttons right-aligned inside tile header
        let btn_specs: [(&str, i32, UiAction, &str); 5] = [
            (
                "GC",
                30,
                UiAction::LightGcAccount(tile.account_id.clone()),
                "GC Leve (sem reload)",
            ),
            (
                "Otimizar",
                58,
                UiAction::OptimizeAccount(tile.account_id.clone()),
                "Otimizar (Recriar processo)",
            ),
            (
                "↻",
                24,
                UiAction::ReloadAccount(tile.account_id.clone()),
                "Recarregar",
            ),
            (
                if acc.map_or(false, |a| a.is_detached) {
                    "↙"
                } else {
                    "↗"
                },
                24,
                UiAction::DetachOrReattachAccount(tile.account_id.clone()),
                "Destacar / Reacoplar janela",
            ),
            (
                "⛶",
                24,
                if layout_mode == LayoutMode::Focus {
                    UiAction::SetLayoutMode(LayoutMode::Grid)
                } else {
                    UiAction::FocusAccount(tile.account_id.clone())
                },
                if layout_mode == LayoutMode::Focus {
                    "Voltar para Grade"
                } else {
                    "Focar esta conta"
                },
            ),
        ];

        let total_btns_w: i32 = btn_specs.iter().map(|s| s.1).sum::<i32>() + (btn_specs.len() as i32 - 1) * 4 + 8;
        let left_w = (h.w - total_btns_w).max(0);
        if left_w > 12 {
            let select_area = Rect::new(h.x, h.y, left_w, h.h);
            self.push_zone(
                select_area,
                UiAction::SelectAccount(tile.account_id.clone()),
                "Selecionar conta",
            );
        }

        if let Some(a) = acc {
            self.draw_status_dot(h.x as f32 + 11.0, h.y as f32 + (h.h as f32) * 0.5, 3.5, &a.status);
            let title = if a.status.is_active() {
                format!("{} · {:.0} MB", a.config.name, a.ram_ws_mb)
            } else {
                a.config.name.clone()
            };
            if left_w > 24 {
                self.draw_text(
                    &title,
                    Rect::new(h.x + 20, h.y, left_w - 22, h.h),
                    &self.formats.f12_semi,
                    &self.brushes.text_primary,
                );
            }
        }

        let mut bx = h.right() - 6;
        for (label, bw, action, tip) in btn_specs.into_iter().rev() {
            bx -= bw;
            if bx > h.x + 24 {
                let btn_rect = Rect::new(bx, h.y + 4, bw, (h.h - 8).max(14));
                let hovered = self.push_zone(btn_rect, action, tip);
                self.draw_button(
                    btn_rect,
                    label,
                    &self.formats.f11_semi_center,
                    false,
                    hovered,
                    false,
                );
            }
            bx -= 4;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_inspector(
        &mut self,
        accounts: &[AccountRuntime],
        selected_acc: Option<&AccountRuntime>,
        rect: Rect,
        layout_mode: LayoutMode,
        inspector_tab: InspectorTab,
        global: &GlobalTelemetry,
        global_samples: &VecDeque<TelemetrySample>,
    ) {
        self.fill_rect(rect, &self.brushes.panel_bg);
        self.draw_v_line(rect.x as f32 + 0.5, rect.y as f32, rect.bottom() as f32);

        let collapse_btn = Rect::new(rect.right() - 34, rect.y + 10, 24, 24);
        let collapse_hovered =
            self.push_zone(collapse_btn, UiAction::ToggleInspector, "Recolher inspetor");
        self.draw_button(
            collapse_btn,
            "»",
            &self.formats.f12_semi_center,
            false,
            collapse_hovered,
            false,
        );

        let inner_x = rect.x + 10;
        let inner_w = (rect.w - 20).max(0);

        let Some(acc) = selected_acc else {
            self.draw_text(
                "Inspetor",
                Rect::new(rect.x + 12, rect.y + 10, rect.w - 54, 24),
                &self.formats.f13_semi,
                &self.brushes.text_primary,
            );
            self.draw_total_program_card(
                accounts,
                global,
                global_samples,
                inner_x,
                rect.y + 44,
                inner_w,
            );
            self.draw_text(
                "Selecione uma conta para visualizar telemetria individual, otimização e extensões.",
                Rect::new(rect.x + 18, rect.y + 168, rect.w - 36, 60),
                &self.formats.f12_reg_center_wrap,
                &self.brushes.text_muted,
            );
            return;
        };

        let id = acc.config.id.clone();

        // Header
        self.draw_status_dot(rect.x as f32 + 16.0, rect.y as f32 + 17.0, 4.0, &acc.status);
        self.draw_text(
            &acc.config.name,
            Rect::new(rect.x + 26, rect.y + 7, rect.w - 66, 20),
            &self.formats.f13_semi,
            &self.brushes.text_primary,
        );
        self.draw_text(
            &acc.uptime_text(),
            Rect::new(rect.x + 12, rect.y + 27, rect.w - 52, 16),
            &self.formats.f11_reg,
            &self.brushes.text_secondary,
        );

        // 4 quick buttons
        let q_y = rect.y + 50;
        let quick_items: [(&str, UiAction, bool, &str); 4] = [
            ("Início", UiAction::HomeAccount(id.clone()), false, "Ir para URL inicial"),
            ("Recarregar", UiAction::ReloadAccount(id.clone()), false, "Recarregar página"),
            (
                if acc.is_detached { "Acoplar" } else { "Destacar" },
                UiAction::DetachOrReattachAccount(id.clone()),
                acc.is_detached,
                "Destacar ou reacoplar janela",
            ),
            (
                "Extensões",
                UiAction::SwitchInspectorTab(if inspector_tab == InspectorTab::Extensions {
                    InspectorTab::Overview
                } else {
                    InspectorTab::Extensions
                }),
                inspector_tab == InspectorTab::Extensions,
                "Alternar aba de extensões",
            ),
        ];
        self.draw_button_row(inner_x, q_y, inner_w, 24, 4, &quick_items);

        // Tab switcher strip
        let tab_y = rect.y + 82;
        let tab_items: [(&str, UiAction, bool, &str); 2] = [
            (
                "Resumo",
                UiAction::SwitchInspectorTab(InspectorTab::Overview),
                inspector_tab == InspectorTab::Overview,
                "Resumo e telemetria",
            ),
            (
                "Extensões",
                UiAction::SwitchInspectorTab(InspectorTab::Extensions),
                inspector_tab == InspectorTab::Extensions,
                "Gerenciar extensões",
            ),
        ];
        self.draw_button_row(inner_x, tab_y, inner_w, 24, 4, &tab_items);

        // Body
        let body_top = rect.y + 114;
        let body_bottom = (rect.bottom() - 44).max(body_top);
        let body_clip = d2d_rect(Rect::new(rect.x, body_top, rect.w, body_bottom - body_top));
        unsafe {
            self.dc_target
                .PushAxisAlignedClip(&body_clip, D2D1_ANTIALIAS_MODE_ALIASED);
        }

        match inspector_tab {
            InspectorTab::Overview => {
                self.draw_inspector_overview(
                    accounts,
                    acc,
                    global,
                    global_samples,
                    inner_x,
                    body_top,
                    inner_w,
                    body_bottom,
                );
            }
            InspectorTab::Extensions => {
                self.draw_inspector_extensions(accounts, acc, inner_x, body_top, inner_w, body_bottom);
            }
        }

        unsafe {
            self.dc_target.PopAxisAlignedClip();
        }

        // Bottom action bar
        let b_y = rect.bottom() - 36;
        let is_focus = layout_mode == LayoutMode::Focus;
        let bottom_items: [(&str, UiAction, bool, &str); 4] = [
            (
                if is_focus { "Grade" } else { "Foco" },
                if is_focus {
                    UiAction::SetLayoutMode(LayoutMode::Grid)
                } else {
                    UiAction::FocusAccount(id.clone())
                },
                is_focus,
                "Alternar foco / grade",
            ),
            (
                if acc.status.is_active() { "Desligar" } else { "Ligar" },
                UiAction::TogglePower(id.clone()),
                false,
                "Ligar ou desligar conta",
            ),
            (
                "Editar",
                UiAction::EditAccountDialog(id.clone()),
                false,
                "Editar configurações da conta",
            ),
            (
                "Excluir",
                UiAction::DeleteAccount(id),
                false,
                "Remover conta",
            ),
        ];
        self.draw_button_row(inner_x, b_y, inner_w, 26, 4, &bottom_items);
    }

    fn draw_total_program_card(
        &self,
        accounts: &[AccountRuntime],
        global: &GlobalTelemetry,
        global_samples: &VecDeque<TelemetrySample>,
        x: i32,
        y: i32,
        w: i32,
    ) -> i32 {
        let card_h = 112;
        let card = Rect::new(x, y, w, card_h);
        self.fill_rounded(card, 6.0, &self.brushes.card_bg);
        self.stroke_rounded(card, 6.0, &self.brushes.border, 1.0);

        let total_ram_str = crate::monitor::format_memory_mb(global.total_ram_mb);
        self.draw_text(
            "Consumo Total (IdleNav)",
            Rect::new(x + 8, y + 5, w / 2 + 12, 16),
            &self.formats.f11_semi,
            &self.brushes.text_primary,
        );
        self.draw_text(
            &format!("{total_ram_str} · {:.1}%", global.total_cpu_pct),
            Rect::new(x + w / 2, y + 5, w / 2 - 8, 16),
            &self.formats.f11_reg_right,
            &self.brushes.indigo,
        );

        let tabs_ram_mb: f32 = accounts
            .iter()
            .filter(|a| a.status.is_active())
            .map(|a| a.ram_ws_mb)
            .sum();
        let active_tabs = accounts.iter().filter(|a| a.status.is_active()).count();
        let tabs_ram_str = crate::monitor::format_memory_mb(tabs_ram_mb);

        let line1 = format!(
            "App {:.0} MB · GPU {:.0} MB · Outros {:.0} MB",
            global.app_shell_mb, global.gpu_mb, global.shared_webview_mb
        );
        let line2 = format!(
            "Abas ({active_tabs}): {tabs_ram_str} · {} processos",
            global.process_count
        );
        self.draw_text(
            &line1,
            Rect::new(x + 8, y + 22, w - 16, 15),
            &self.formats.f11_reg,
            &self.brushes.text_secondary,
        );
        self.draw_text(
            &line2,
            Rect::new(x + 8, y + 36, w - 16, 15),
            &self.formats.f11_reg,
            &self.brushes.text_muted,
        );

        let half_w = ((w - 20) / 2).max(24);
        let spark_y = y + 55;
        let spark_h = 50;
        let total_ram_vals: Vec<f32> = global_samples.iter().map(|s| s.ram_mb).collect();
        let total_cpu_vals: Vec<f32> = global_samples.iter().map(|s| s.cpu_pct).collect();

        self.draw_sparkline_card(
            Rect::new(x + 6, spark_y, half_w, spark_h),
            "Total RAM",
            &total_ram_str,
            &total_ram_vals,
            1024.0,
            &self.brushes.blue,
            &self.brushes.blue_fill,
        );
        self.draw_sparkline_card(
            Rect::new(x + 14 + half_w, spark_y, half_w, spark_h),
            "Total CPU",
            &format!("{:.1}%", global.total_cpu_pct),
            &total_cpu_vals,
            40.0,
            &self.brushes.amber,
            &self.brushes.indigo_soft,
        );

        card_h
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_inspector_overview(
        &mut self,
        accounts: &[AccountRuntime],
        acc: &AccountRuntime,
        global: &GlobalTelemetry,
        global_samples: &VecDeque<TelemetrySample>,
        x: i32,
        mut y: i32,
        w: i32,
        bottom: i32,
    ) {
        let total_h = self.draw_total_program_card(accounts, global, global_samples, x, y, w);
        y += total_h + 8;

        self.draw_text(
            &format!("Esta conta ({})", acc.config.name),
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.text_secondary,
        );
        y += 18;

        // Compact RAM & CPU Sparkline cards for the selected account
        let ram_card = Rect::new(x, y, w, 50);
        let ram_vals: Vec<f32> = acc.samples.iter().map(|s| s.ram_mb).collect();
        self.draw_sparkline_card(
            ram_card,
            "Memória da aba",
            &crate::monitor::format_memory_mb(acc.ram_ws_mb),
            &ram_vals,
            600.0,
            &self.brushes.blue,
            &self.brushes.blue_fill,
        );
        y += 54;

        let cpu_card = Rect::new(x, y, w, 50);
        let cpu_vals: Vec<f32> = acc.samples.iter().map(|s| s.cpu_pct).collect();
        let fps_label = if acc.target_fps == 0 {
            "CPU · 60 FPS".to_string()
        } else {
            format!("CPU · {} FPS", acc.target_fps)
        };
        self.draw_sparkline_card(
            cpu_card,
            &fps_label,
            &format!("{:.1}%", acc.cpu_pct),
            &cpu_vals,
            25.0,
            &self.brushes.green,
            &self.brushes.green_fill,
        );
        y += 58;

        // Optimize section
        self.draw_text(
            "Otimizar",
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.text_secondary,
        );
        y += 20;

        let id = &acc.config.id;
        let opt_btn = Rect::new(x, y, w, 28);
        let opt_hovered = self.push_zone(
            opt_btn,
            UiAction::OptimizeAccount(id.clone()),
            "Recriar processo WebView2 liberando memória",
        );
        self.draw_button(
            opt_btn,
            "Otimizar (Recriar processo)",
            &self.formats.f12_semi_center,
            true,
            opt_hovered,
            false,
        );
        y += 34;

        let gc_btn = Rect::new(x, y, w, 24);
        let gc_hovered = self.push_zone(
            gc_btn,
            UiAction::LightGcAccount(id.clone()),
            "Forçar coleta leve sem recarregar o jogo",
        );
        self.draw_button(
            gc_btn,
            "GC Leve (sem reload)",
            &self.formats.f11_semi_center,
            false,
            gc_hovered,
            false,
        );
        y += 30;

        let auto_chip = Rect::new(x, y, w, 24);
        let auto_label = if acc.config.auto_optimize_enabled {
            format!("Sozinho: > {} MB", acc.config.auto_optimize_threshold_mb)
        } else {
            "Sozinho: desligado".to_string()
        };
        let auto_hovered = self.push_zone(
            auto_chip,
            UiAction::ToggleAutoOptimize(id.clone()),
            "Alternar otimização automática por limite de RAM",
        );
        self.draw_button(
            auto_chip,
            &auto_label,
            &self.formats.f11_semi_center,
            false,
            auto_hovered,
            acc.config.auto_optimize_enabled,
        );
        y += 34;

        // Account history
        if y + 18 >= bottom {
            return;
        }
        self.draw_text(
            "Histórico desta conta",
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.text_secondary,
        );
        y += 20;

        if acc.history.is_empty() {
            self.draw_text(
                "Sem eventos recentes.",
                Rect::new(x, y, w, 16),
                &self.formats.f11_reg,
                &self.brushes.text_muted,
            );
            return;
        }

        for entry in acc.history.iter().rev() {
            if y + 16 > bottom {
                break;
            }
            let line = format!("{}  {}", entry.timestamp, entry.message);
            self.draw_text(
                &line,
                Rect::new(x, y, w, 16),
                &self.formats.f11_reg,
                &self.brushes.text_secondary,
            );
            y += 17;
        }
    }

    fn draw_inspector_extensions(
        &mut self,
        accounts: &[AccountRuntime],
        acc: &AccountRuntime,
        x: i32,
        mut y: i32,
        w: i32,
        bottom: i32,
    ) {
        let add_btn = Rect::new(x, y, w, 28);
        let add_hovered = self.push_zone(
            add_btn,
            UiAction::AddExtensionFolder,
            "Carregar pasta de extensão unpacked",
        );
        self.draw_button(
            add_btn,
            "+ Carregar pasta (unpacked)",
            &self.formats.f12_semi_center,
            true,
            add_hovered,
            false,
        );
        y += 36;

        let fallback_exts: &[LoadedExtensionInfo] = if !acc.loaded_extensions.is_empty() {
            &acc.loaded_extensions
        } else {
            accounts
                .iter()
                .find(|other| !other.loaded_extensions.is_empty())
                .map(|other| other.loaded_extensions.as_slice())
                .unwrap_or(&[])
        };

        if fallback_exts.is_empty() {
            self.draw_text(
                "Nenhuma extensão unpacked carregada.\nClique acima para adicionar uma pasta com manifest.json.",
                Rect::new(x + 4, y + 12, w - 8, 44),
                &self.formats.f12_reg_center_wrap,
                &self.brushes.text_muted,
            );
            return;
        }

        let online = acc.status.is_active() && !acc.loaded_extensions.is_empty();
        for ext in fallback_exts {
            if y + 54 > bottom {
                break;
            }
            let card = Rect::new(x, y, w, 52);
            self.fill_rounded(card, 6.0, &self.brushes.card_bg);
            self.stroke_rounded(card, 6.0, &self.brushes.border, 1.0);

            self.draw_text(
                &ext.name,
                Rect::new(card.x + 8, card.y + 6, card.w - 38, 18),
                &self.formats.f12_semi,
                &self.brushes.text_primary,
            );

            let del_btn = Rect::new(card.right() - 26, card.y + 5, 20, 20);
            let del_hovered = self.push_zone(
                del_btn,
                UiAction::RemoveExtension(ext.path.clone()),
                "Remover extensão",
            );
            self.fill_rounded(
                del_btn,
                4.0,
                if del_hovered {
                    &self.brushes.red_soft
                } else {
                    &self.brushes.panel_bg
                },
            );
            self.draw_text(
                "X",
                del_btn,
                &self.formats.f11_semi_center,
                if del_hovered {
                    &self.brushes.red
                } else {
                    &self.brushes.text_secondary
                },
            );

            let mut chip_x = card.x + 8;
            let chip_y = card.y + 26;
            if online {
                if let Some(page) = &ext.popup_page {
                    let btn = Rect::new(chip_x, chip_y, 58, 20);
                    let url = format!("chrome-extension://{}/{}", ext.id, page.trim_start_matches('/'));
                    let hovered = self.push_zone(
                        btn,
                        UiAction::OpenExtensionPage {
                            account_id: acc.config.id.clone(),
                            url,
                            title: format!("{} — Popup", ext.name),
                        },
                        "Abrir popup da extensão",
                    );
                    self.draw_button(btn, "Popup", &self.formats.f11_semi_center, false, hovered, false);
                    chip_x += 64;
                }
                if let Some(page) = &ext.options_page {
                    let btn = Rect::new(chip_x, chip_y, 64, 20);
                    let url = format!("chrome-extension://{}/{}", ext.id, page.trim_start_matches('/'));
                    let hovered = self.push_zone(
                        btn,
                        UiAction::OpenExtensionPage {
                            account_id: acc.config.id.clone(),
                            url,
                            title: format!("{} — Opções", ext.name),
                        },
                        "Abrir opções da extensão",
                    );
                    self.draw_button(btn, "Opções", &self.formats.f11_semi_center, false, hovered, false);
                    chip_x += 70;
                }
                if ext.popup_page.is_none() && ext.options_page.is_none() {
                    self.draw_text(
                        "Ativa nesta conta",
                        Rect::new(chip_x, chip_y, card.w - 16, 20),
                        &self.formats.f11_reg,
                        &self.brushes.text_muted,
                    );
                }
            } else {
                self.draw_text(
                    "Ligue a conta para abrir popup/opções",
                    Rect::new(chip_x, chip_y, card.w - 16, 20),
                    &self.formats.f11_reg,
                    &self.brushes.text_muted,
                );
            }

            y += 58;
        }
    }

    fn draw_status_bar(
        &mut self,
        layout: &AppLayout,
        layout_mode: LayoutMode,
        global: &GlobalTelemetry,
        tray_enabled: bool,
        eco_mode: bool,
    ) {
        let rect = layout.status_bar_rect;
        self.fill_rect(rect, &self.brushes.panel_bg);
        self.draw_h_line(rect.x as f32, rect.right() as f32, rect.y as f32 + 0.5);

        let mut bx = rect.x + 10;
        let by = rect.y + 4;
        let bh = (rect.h - 8).max(16);

        let eco_label = if eco_mode { "Eco: ON" } else { "Eco: OFF" };
        let mut left_btns: Vec<(&str, i32, UiAction, bool, &str)> = vec![
            (
                "Grade",
                50,
                UiAction::SetLayoutMode(LayoutMode::Grid),
                layout_mode == LayoutMode::Grid,
                "Layout em grade",
            ),
            (
                "Foco",
                46,
                UiAction::SetLayoutMode(LayoutMode::Focus),
                layout_mode == LayoutMode::Focus,
                "Layout em foco",
            ),
            (
                "Colunas",
                58,
                UiAction::SetLayoutMode(LayoutMode::Columns),
                layout_mode == LayoutMode::Columns,
                "Layout em colunas",
            ),
            (
                eco_label,
                60,
                UiAction::ToggleEcoMode,
                eco_mode,
                "Reduz FPS das abas secundárias e minimizadas sem pausar o jogo",
            ),
            (
                "Bandeja",
                58,
                UiAction::MinimizeToTray,
                tray_enabled,
                "Minimizar para a bandeja",
            ),
        ];

        if layout.sidebar_rect.is_empty() {
            left_btns.push(("Sidebar", 60, UiAction::ToggleSidebar, false, "Mostrar barra lateral"));
        }
        if layout.inspector_rect.is_empty() {
            left_btns.push(("Inspetor", 64, UiAction::ToggleInspector, false, "Mostrar inspetor"));
        }

        for (label, bw, action, active, tip) in left_btns {
            let btn = Rect::new(bx, by, bw, bh);
            let hovered = self.push_zone(btn, action, tip);
            self.draw_button(
                btn,
                label,
                &self.formats.f11_semi_center,
                false,
                hovered,
                active,
            );
            bx += bw + 4;
        }

        let right_w = (rect.right() - bx - 14).max(0);
        if right_w > 60 {
            let total_str = crate::monitor::format_memory_mb(global.total_ram_mb);
            let telemetry_text = format!(
                "App: {:.0} MB · GPU: {:.0} MB · Total: {} · CPU: {:.1}% · v0.1.0",
                global.app_shell_mb,
                global.gpu_mb,
                total_str,
                global.total_cpu_pct
            );
            self.draw_text(
                &telemetry_text,
                Rect::new(bx + 6, rect.y, right_w, rect.h),
                &self.formats.f11_reg_right,
                &self.brushes.text_secondary,
            );
        }
    }

    fn draw_sparkline_card(
        &self,
        card: Rect,
        label: &str,
        value_text: &str,
        values: &[f32],
        min_scale_max: f32,
        stroke_brush: &ID2D1SolidColorBrush,
        fill_brush: &ID2D1SolidColorBrush,
    ) {
        self.fill_rounded(card, 6.0, &self.brushes.card_bg);
        self.stroke_rounded(card, 6.0, &self.brushes.border, 1.0);

        self.draw_text(
            label,
            Rect::new(card.x + 8, card.y + 4, card.w / 2, 16),
            &self.formats.f11_reg,
            &self.brushes.text_secondary,
        );
        self.draw_text(
            value_text,
            Rect::new(card.x + card.w / 2, card.y + 4, card.w / 2 - 8, 16),
            &self.formats.f11_reg_right,
            stroke_brush,
        );

        let plot = Rect::new(card.x + 8, card.y + 24, (card.w - 16).max(4), (card.h - 30).max(4));
        if values.is_empty() {
            let mid_y = plot.y as f32 + plot.h as f32 * 0.5;
            unsafe {
                self.dc_target.DrawLine(
                    pt2!(plot.x as f32, mid_y),
                    pt2!(plot.right() as f32, mid_y),
                    &self.brushes.border,
                    1.0,
                    None,
                );
            }
            return;
        }

        let max_v = values
            .iter()
            .copied()
            .fold(0.0_f32, f32::max)
            .max(min_scale_max * 0.15)
            .max(1.0);
        let n = values.len();
        let x0 = plot.x as f32;
        let y0 = plot.y as f32;
        let pw = plot.w as f32;
        let ph = plot.h as f32;

        let point_at = |i: usize, val: f32| -> (f32, f32) {
            let px = if n <= 1 {
                x0 + pw
            } else {
                x0 + (i as f32 / (n - 1) as f32) * pw
            };
            let norm = (val / max_v).clamp(0.0, 1.0);
            let py = y0 + ph - norm * (ph - 2.0) - 1.0;
            (px, py)
        };

        if n == 1 {
            let (_, py) = point_at(0, values[0]);
            self.fill_rect(
                Rect::new(plot.x, py as i32, plot.w, (plot.bottom() - py as i32).max(1)),
                fill_brush,
            );
            unsafe {
                self.dc_target.DrawLine(
                    pt2!(x0, py),
                    pt2!(x0 + pw, py),
                    stroke_brush,
                    1.5,
                    None,
                );
            }
            return;
        }

        if let Ok(fill_geo) = unsafe { self.d2d_factory.CreatePathGeometry() } {
            if let Ok(sink) = unsafe { fill_geo.Open() } {
                unsafe {
                    let (fx, fy) = point_at(0, values[0]);
                    sink.BeginFigure(pt2!(fx, y0 + ph), D2D1_FIGURE_BEGIN_FILLED);
                    sink.AddLine(pt2!(fx, fy));
                    for (i, &v) in values.iter().enumerate().skip(1) {
                        let (px, py) = point_at(i, v);
                        sink.AddLine(pt2!(px, py));
                    }
                    let (lx, _) = point_at(n - 1, values[n - 1]);
                    sink.AddLine(pt2!(lx, y0 + ph));
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    if sink.Close().is_ok() {
                        self.dc_target.FillGeometry(&fill_geo, fill_brush, None);
                    }
                }
            }
        }

        if let Ok(line_geo) = unsafe { self.d2d_factory.CreatePathGeometry() } {
            if let Ok(sink) = unsafe { line_geo.Open() } {
                unsafe {
                    let (fx, fy) = point_at(0, values[0]);
                    sink.BeginFigure(pt2!(fx, fy), D2D1_FIGURE_BEGIN_FILLED);
                    for (i, &v) in values.iter().enumerate().skip(1) {
                        let (px, py) = point_at(i, v);
                        sink.AddLine(pt2!(px, py));
                    }
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    if sink.Close().is_ok() {
                        self.dc_target.DrawGeometry(&line_geo, stroke_brush, 1.5, None);
                    }
                }
            }
        }
    }

    fn draw_button_row(
        &mut self,
        x: i32,
        y: i32,
        total_w: i32,
        h: i32,
        gap: i32,
        items: &[(&str, UiAction, bool, &str)],
    ) {
        let count = items.len() as i32;
        if count <= 0 || total_w <= 0 {
            return;
        }
        let avail = (total_w - gap * (count - 1)).max(0);
        for (i, (label, action, active, tip)) in items.iter().enumerate() {
            let idx = i as i32;
            let bx = x + (idx * avail) / count + idx * gap;
            let bx_end = x + ((idx + 1) * avail) / count + idx * gap;
            let btn = Rect::new(bx, y, (bx_end - bx).max(1), h);
            let hovered = self.push_zone(btn, action.clone(), *tip);
            self.draw_button(
                btn,
                label,
                &self.formats.f11_semi_center,
                false,
                hovered,
                *active,
            );
        }
    }

    fn draw_button(
        &self,
        rect: Rect,
        label: &str,
        fmt: &IDWriteTextFormat,
        primary: bool,
        hovered: bool,
        active: bool,
    ) {
        let (bg, border, text_brush) = if primary {
            (
                &self.brushes.indigo,
                &self.brushes.indigo,
                &self.brushes.text_primary,
            )
        } else if active {
            (
                &self.brushes.indigo_soft,
                &self.brushes.indigo,
                &self.brushes.text_primary,
            )
        } else if hovered {
            (
                &self.brushes.hover_bg,
                &self.brushes.indigo,
                &self.brushes.text_primary,
            )
        } else {
            (
                &self.brushes.card_bg,
                &self.brushes.border,
                &self.brushes.text_secondary,
            )
        };

        self.fill_rounded(rect, 5.0, bg);
        if !primary || hovered {
            self.stroke_rounded(rect, 5.0, border, if hovered && primary { 1.5 } else { 1.0 });
        }
        self.draw_text(label, rect, fmt, text_brush);
    }

    fn draw_status_dot(&self, cx: f32, cy: f32, r: f32, status: &AccountStatus) {
        let brush = match status {
            AccountStatus::Online => &self.brushes.green,
            AccountStatus::Starting => &self.brushes.amber,
            AccountStatus::Error(_) => &self.brushes.red,
            AccountStatus::Offline => &self.brushes.text_muted,
        };
        let mut ellipse = D2D1_ELLIPSE {
            radiusX: r,
            radiusY: r,
            ..Default::default()
        };
        ellipse.point.X = cx;
        ellipse.point.Y = cy;
        unsafe {
            self.dc_target.FillEllipse(&ellipse, brush);
        }
    }

    fn fill_rect(&self, rect: Rect, brush: &ID2D1SolidColorBrush) {
        let r = d2d_rect(rect);
        unsafe {
            self.dc_target.FillRectangle(&r, brush);
        }
    }

    fn fill_rounded(&self, rect: Rect, radius: f32, brush: &ID2D1SolidColorBrush) {
        let rr = D2D1_ROUNDED_RECT {
            rect: d2d_rect(rect),
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.dc_target.FillRoundedRectangle(&rr, brush);
        }
    }

    fn stroke_rounded(
        &self,
        rect: Rect,
        radius: f32,
        brush: &ID2D1SolidColorBrush,
        width: f32,
    ) {
        let half = width * 0.5;
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: rect.x as f32 + half,
                top: rect.y as f32 + half,
                right: rect.right() as f32 - half,
                bottom: rect.bottom() as f32 - half,
            },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.dc_target.DrawRoundedRectangle(&rr, brush, width, None);
        }
    }

    fn draw_h_line(&self, x0: f32, x1: f32, y: f32) {
        unsafe {
            self.dc_target
                .DrawLine(pt2!(x0, y), pt2!(x1, y), &self.brushes.border, 1.0, None);
        }
    }

    fn draw_v_line(&self, x: f32, y0: f32, y1: f32) {
        unsafe {
            self.dc_target
                .DrawLine(pt2!(x, y0), pt2!(x, y1), &self.brushes.border, 1.0, None);
        }
    }

    fn draw_text(
        &self,
        text: &str,
        rect: Rect,
        fmt: &IDWriteTextFormat,
        brush: &ID2D1SolidColorBrush,
    ) {
        if rect.is_empty() || text.is_empty() {
            return;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let layout_rect = d2d_rect(rect);
        unsafe {
            self.dc_target.DrawText(
                &wide,
                fmt,
                &layout_rect,
                brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}

fn d2d_rect(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x as f32,
        top: r.y as f32,
        right: r.right() as f32,
        bottom: r.bottom() as f32,
    }
}
