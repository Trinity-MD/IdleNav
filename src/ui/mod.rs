pub mod dialogs;
pub mod layout;

use crate::config::{
    format_static_frame, AppConfig, LayoutMode, PerformanceProfile, StaticFrameScope,
};
use crate::extensions_catalog::{is_catalog_managed_path, CatalogUiState};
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
    f11_reg_wrap: IDWriteTextFormat,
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
            f11_reg_wrap: Self::create_fmt(dw, 11.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING, true)?,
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
    inspector_scroll_y: i32,
    inspector_max_scroll: i32,
    inspector_clip_bounds: Option<(i32, i32)>,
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
            inspector_scroll_y: 0,
            inspector_max_scroll: 0,
            inspector_clip_bounds: None,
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

    pub fn reset_inspector_scroll(&mut self) {
        self.inspector_scroll_y = 0;
    }

    pub fn scroll_inspector(&mut self, delta_px: i32) -> bool {
        let next = (self.inspector_scroll_y + delta_px).clamp(0, self.inspector_max_scroll);
        if next != self.inspector_scroll_y {
            self.inspector_scroll_y = next;
            true
        } else {
            false
        }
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

    fn push_zone(&mut self, mut rect: Rect, action: UiAction, tooltip: impl Into<String>) -> bool {
        if let Some((clip_top, clip_bottom)) = self.inspector_clip_bounds {
            let y0 = rect.y.max(clip_top);
            let y1 = rect.bottom().min(clip_bottom);
            if y1 <= y0 {
                return false;
            }
            rect = Rect::new(rect.x, y0, rect.w, y1 - y0);
        }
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
        config: &AppConfig,
        inspector_tab: InspectorTab,
        catalog: &CatalogUiState,
        global: &GlobalTelemetry,
        global_samples: &VecDeque<TelemetrySample>,
        engine_restart_needed: bool,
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
        self.inspector_clip_bounds = None;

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

        if !layout.top_bar_rect.is_empty() {
            self.draw_top_bar(layout.top_bar_rect, config);
        }
        self.draw_center_area(accounts, selected_id, layout, config.layout_mode);
        if !layout.sidebar_rect.is_empty() {
            self.draw_sidebar(accounts, selected_id, layout.sidebar_rect);
        }
        if !layout.inspector_rect.is_empty() {
            let selected_acc = selected_id.and_then(|id| accounts.iter().find(|a| a.config.id == id));
            self.draw_inspector(
                accounts,
                selected_acc,
                layout.inspector_rect,
                config,
                inspector_tab,
                catalog,
                global,
                global_samples,
                engine_restart_needed,
            );
        }
        self.inspector_clip_bounds = None;
        if !layout.game_panel_rect.is_empty() {
            self.fill_rect(layout.game_panel_rect, &self.brushes.panel_bg);
            self.draw_v_line(
                layout.game_panel_rect.x as f32 + 0.5,
                layout.game_panel_rect.y as f32,
                layout.game_panel_rect.bottom() as f32,
            );
            if !layout.inspector_rect.is_empty() {
                let sep_y = layout.inspector_rect.bottom() as f32 + 1.5;
                self.draw_h_line(
                    layout.game_panel_rect.x as f32,
                    layout.game_panel_rect.right() as f32,
                    sep_y,
                );
            }
        }
        if !layout.status_bar_rect.is_empty() {
            self.draw_status_bar(layout.status_bar_rect, config, global);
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

    fn draw_top_bar(&mut self, rect: Rect, config: &AppConfig) {
        self.fill_rect(rect, &self.brushes.panel_bg);
        self.draw_h_line(rect.x as f32, rect.right() as f32, rect.bottom() as f32 - 0.5);

        let by = rect.y + 6;
        let bh = (rect.h - 12).max(20);

        // Right-aligned UI & Tray controls first so we know max_left_x and never overlap.
        let mut rx = rect.right() - 10;
        let ui_label = if config.ui_auto_mode {
            "UI: Auto"
        } else {
            "UI: Man"
        };
        let right_btns: [(&str, i32, UiAction, bool, &str); 5] = [
            (
                "Bandeja",
                58,
                UiAction::MinimizeToTray,
                false,
                "Minimizar para a bandeja mantendo contas ativas",
            ),
            (
                "Inspetor",
                58,
                UiAction::ToggleInspector,
                config.inspector_visible,
                "Mostrar/ocultar painel inspetor (Ctrl+I)",
            ),
            (
                "Painel Ext",
                64,
                UiAction::ToggleGamePanel,
                config.game_panel_visible,
                "Mostrar/ocultar painel da extensão ativa (Ctrl+M)",
            ),
            (
                "Contas",
                52,
                UiAction::ToggleSidebar,
                config.sidebar_visible,
                "Mostrar/ocultar barra de contas (Ctrl+B)",
            ),
            (
                ui_label,
                64,
                UiAction::ToggleUiAutoMode,
                config.ui_auto_mode,
                "Alternar modo Automático / Manual da UI",
            ),
        ];

        for (label, bw, action, active, tip) in right_btns {
            rx -= bw;
            if rx > rect.x + 120 {
                let btn = Rect::new(rx, by, bw, bh);
                let hovered = self.push_zone(btn, action, tip);
                self.draw_button(
                    btn,
                    label,
                    &self.formats.f11_semi_center,
                    false,
                    hovered,
                    active,
                );
            }
            rx -= 4;
        }
        let max_left_x = rx - 6;

        // Brand + New Account
        let mut lx = rect.x + 10;
        self.draw_text(
            "IdleNav",
            Rect::new(lx, rect.y, 62, rect.h),
            &self.formats.f15_bold,
            &self.brushes.text_primary,
        );
        lx += 64;

        let push_top_btn = |ui: &mut Self,
                            lx: &mut i32,
                            label: &str,
                            bw: i32,
                            action: UiAction,
                            primary: bool,
                            active: bool,
                            tip: &str| {
            if *lx + bw <= max_left_x {
                let btn = Rect::new(*lx, by, bw, bh);
                let hovered = ui.push_zone(btn, action, tip);
                ui.draw_button(
                    btn,
                    label,
                    &ui.formats.f11_semi_center,
                    primary,
                    hovered,
                    active,
                );
            }
            *lx += bw + 4;
        };

        push_top_btn(
            self,
            &mut lx,
            "+ Conta",
            62,
            UiAction::AddAccountDialog,
            true,
            false,
            "Adicionar nova conta (Ctrl+N)",
        );

        // Separator
        if lx + 6 <= max_left_x {
            self.draw_v_line((lx + 2) as f32, (by + 2) as f32, (by + bh - 2) as f32);
            lx += 8;
        }

        // Global Layout controls
        push_top_btn(
            self,
            &mut lx,
            "Grade",
            46,
            UiAction::SetLayoutMode(LayoutMode::Grid),
            false,
            config.layout_mode == LayoutMode::Grid,
            "Visualização em grade",
        );
        push_top_btn(
            self,
            &mut lx,
            "Foco",
            42,
            UiAction::SetLayoutMode(LayoutMode::Focus),
            false,
            config.layout_mode == LayoutMode::Focus,
            "Visualização em foco (Ctrl+G)",
        );
        push_top_btn(
            self,
            &mut lx,
            "Colunas",
            56,
            UiAction::SetLayoutMode(LayoutMode::Columns),
            false,
            config.layout_mode == LayoutMode::Columns,
            "Visualização em colunas",
        );

        // Separator
        if lx + 6 <= max_left_x {
            self.draw_v_line((lx + 2) as f32, (by + 2) as f32, (by + bh - 2) as f32);
            lx += 8;
        }

        // Global Eco + Mute + Static AFK + 3D Quality + Zoom + FPS + GC Todas
        let eco_lbl = if config.eco_mode { "Eco: ON" } else { "Eco: OFF" };
        push_top_btn(
            self,
            &mut lx,
            eco_lbl,
            58,
            UiAction::ToggleEcoMode,
            false,
            config.eco_mode,
            "Ativar/desativar Eco Global (sobrescreve contas)",
        );

        let mute_lbl = if config.global_muted { "Som: OFF" } else { "Som: ON" };
        push_top_btn(
            self,
            &mut lx,
            mute_lbl,
            62,
            UiAction::ToggleGlobalMute,
            false,
            config.global_muted,
            "Mutar/desmutar som de todas as contas com 1 clique",
        );

        let afk_active =
            config.global_static_scope == StaticFrameScope::AllWindows && config.global_static_frame_secs > 0;
        let afk_lbl = if afk_active {
            format!("AFK: {}s", config.global_static_frame_secs)
        } else if config.global_static_frame_secs > 0 {
            format!("Estát: {}s", config.global_static_frame_secs)
        } else {
            "Estát: OFF".to_string()
        };
        push_top_btn(
            self,
            &mut lx,
            &afk_lbl,
            68,
            UiAction::ToggleStaticAfkAll,
            false,
            afk_active,
            "Ativar/desativar Frame Estático AFK em todas as janelas",
        );

        let q_lbl = format!("3D: {}", config.global_render_quality.label());
        push_top_btn(
            self,
            &mut lx,
            &q_lbl,
            64,
            UiAction::StepGlobalRenderQuality(0),
            false,
            config.global_render_quality != crate::config::RenderQuality::Native,
            "Alternar qualidade 3D global (144p..1080p/Nativo)",
        );

        // Global FPS stepper: [-] [FPS 10/2] [+]
        let fps_w = 108;
        if lx + fps_w <= max_left_x {
            let minus = Rect::new(lx, by, 20, bh);
            let m_hov = self.push_zone(minus, UiAction::StepGlobalActiveFps(-1), "Diminuir FPS global");
            self.draw_button(minus, "-", &self.formats.f11_semi_center, false, m_hov, false);

            let mid = Rect::new(lx + 22, by, 64, bh);
            let m_lbl = format!("FPS {}/{}", config.global_active_fps, config.global_background_fps);
            let mid_hov = self.push_zone(
                mid,
                UiAction::SwitchInspectorTab(InspectorTab::Performance),
                "Abrir menu Desempenho",
            );
            self.draw_button(mid, &m_lbl, &self.formats.f11_semi_center, false, mid_hov, false);

            let plus = Rect::new(lx + 88, by, 20, bh);
            let p_hov = self.push_zone(plus, UiAction::StepGlobalActiveFps(1), "Aumentar FPS global");
            self.draw_button(plus, "+", &self.formats.f11_semi_center, false, p_hov, false);
        }
        lx += fps_w + 5;

        // Global Zoom stepper: [-] [Zoom 100%] [+]
        let zoom_w = 110;
        if lx + zoom_w <= max_left_x {
            let minus = Rect::new(lx, by, 20, bh);
            let m_hov = self.push_zone(minus, UiAction::StepGlobalZoom(-10), "Diminuir zoom global");
            self.draw_button(minus, "-", &self.formats.f11_semi_center, false, m_hov, false);

            let mid = Rect::new(lx + 22, by, 66, bh);
            let z_lbl = format!("Zoom {}%", config.global_zoom_pct);
            let mid_hov = self.push_zone(
                mid,
                UiAction::SwitchInspectorTab(InspectorTab::Performance),
                "Abrir menu Desempenho",
            );
            self.draw_button(mid, &z_lbl, &self.formats.f11_semi_center, false, mid_hov, false);

            let plus = Rect::new(lx + 90, by, 20, bh);
            let p_hov = self.push_zone(plus, UiAction::StepGlobalZoom(10), "Aumentar zoom global");
            self.draw_button(plus, "+", &self.formats.f11_semi_center, false, p_hov, false);
        }
        lx += zoom_w + 5;

        push_top_btn(
            self,
            &mut lx,
            "GC Todas",
            58,
            UiAction::GlobalGcAll,
            false,
            false,
            "Executar GC leve em todas as abas ativas",
        );
        push_top_btn(
            self,
            &mut lx,
            "Trim RAM",
            62,
            UiAction::TrimAllWorkingSets,
            false,
            false,
            "Executar GC leve + liberar RAM ociosa (EmptyWorkingSet)",
        );
    }

    fn draw_sidebar(&mut self, accounts: &[AccountRuntime], selected_id: Option<&str>, rect: Rect) {
        self.fill_rect(rect, &self.brushes.panel_bg);
        self.draw_v_line(rect.right() as f32 - 0.5, rect.y as f32, rect.bottom() as f32);

        // Header
        self.draw_text(
            "Contas",
            Rect::new(rect.x + 14, rect.y + 8, rect.w - 58, 24),
            &self.formats.f13_semi,
            &self.brushes.text_primary,
        );
        let collapse_btn = Rect::new(rect.right() - 34, rect.y + 8, 24, 24);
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

        let summary_rect = Rect::new(rect.x + 10, rect.y + 40, rect.w - 20, 46);
        self.fill_rounded(summary_rect, 6.0, &self.brushes.card_bg);
        self.stroke_rounded(summary_rect, 6.0, &self.brushes.border, 1.0);
        self.draw_text(
            "Janelas Isoladas",
            Rect::new(summary_rect.x + 10, summary_rect.y + 6, summary_rect.w - 20, 16),
            &self.formats.f12_semi,
            &self.brushes.text_primary,
        );
        let ram_str = crate::monitor::format_memory_mb(total_accounts_ram);
        let summary_sub = format!("{online} de {total} ligadas · {ram_str}");
        self.draw_text(
            &summary_sub,
            Rect::new(summary_rect.x + 10, summary_rect.y + 23, summary_rect.w - 20, 16),
            &self.formats.f11_reg,
            &self.brushes.text_secondary,
        );

        // Account rows
        let list_top = rect.y + 94;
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

            // Name & RAM / FPS
            self.draw_text(
                &acc.config.name,
                Rect::new(row_rect.x + 44, row_rect.y + 6, row_rect.w - 52, 18),
                &self.formats.f12_semi,
                &self.brushes.text_primary,
            );
            let mode_tag = if acc.config.custom_perf_enabled {
                " · Ind"
            } else {
                ""
            };
            let fps_tag = if acc.effective_static_secs > 0 {
                format!("Estát {}s", acc.effective_static_secs)
            } else if acc.target_fps == 0 {
                "60 FPS".to_string()
            } else {
                format!("{} FPS", acc.target_fps)
            };
            let mute_tag = if acc.effective_muted { " · Mudo" } else { "" };
            let sub = if acc.status.is_active() {
                if acc.is_detached {
                    format!("{:.0} MB · {} · destac.{mode_tag}{mute_tag}", acc.ram_ws_mb, fps_tag)
                } else {
                    format!("{:.0} MB · {fps_tag}{mode_tag}{mute_tag}", acc.ram_ws_mb)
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

        if is_selected {
            self.fill_rect(h, &self.brushes.hover_bg);
            self.fill_rect(Rect::new(h.x, h.y, h.w, 2), &self.brushes.indigo);
        } else {
            self.fill_rect(h, &self.brushes.card_bg);
        }
        self.draw_h_line(
            h.x as f32,
            h.right() as f32,
            h.bottom() as f32 - 0.5,
        );

        let is_ind = acc.is_some_and(|a| a.config.custom_perf_enabled);
        // Clear individual window action buttons right-aligned inside tile header
        let btn_specs: [(&str, i32, UiAction, bool, &str); 7] = [
            (
                if is_ind { "Ind" } else { "G" },
                28,
                UiAction::ToggleAccountIndividual(tile.account_id.clone()),
                is_ind,
                "Habilitar/desabilitar configuração individual nesta janela (G = segue Global)",
            ),
            (
                "Início",
                40,
                UiAction::HomeAccount(tile.account_id.clone()),
                false,
                "Voltar à URL inicial desta janela",
            ),
            (
                "↻",
                22,
                UiAction::ReloadAccount(tile.account_id.clone()),
                false,
                "Recarregar esta janela",
            ),
            (
                "GC",
                26,
                UiAction::LightGcAccount(tile.account_id.clone()),
                false,
                "GC leve desta janela (sem reload)",
            ),
            (
                "Otimizar",
                52,
                UiAction::OptimizeAccount(tile.account_id.clone()),
                false,
                "Recriar processo desta janela",
            ),
            (
                if acc.map_or(false, |a| a.is_detached) {
                    "↙"
                } else {
                    "↗"
                },
                22,
                UiAction::DetachOrReattachAccount(tile.account_id.clone()),
                false,
                "Destacar / Reacoplar esta janela",
            ),
            (
                if layout_mode == LayoutMode::Focus {
                    "Grade"
                } else {
                    "Foco"
                },
                38,
                if layout_mode == LayoutMode::Focus {
                    UiAction::SetLayoutMode(LayoutMode::Grid)
                } else {
                    UiAction::FocusAccount(tile.account_id.clone())
                },
                false,
                if layout_mode == LayoutMode::Focus {
                    "Voltar para Grade"
                } else {
                    "Focar esta janela"
                },
            ),
        ];

        let total_btns_w: i32 =
            btn_specs.iter().map(|s| s.1).sum::<i32>() + (btn_specs.len() as i32 - 1) * 3 + 8;
        let left_w = (h.w - total_btns_w).max(0);
        if left_w > 12 {
            let select_area = Rect::new(h.x, h.y, left_w, h.h);
            self.push_zone(
                select_area,
                UiAction::SelectAccount(tile.account_id.clone()),
                "Selecionar e focar configurações desta janela",
            );
        }

        if let Some(a) = acc {
            self.draw_status_dot(
                h.x as f32 + 11.0,
                h.y as f32 + (h.h as f32) * 0.5,
                3.5,
                &a.status,
            );
            let rate_str = if a.effective_static_secs > 0 {
                format!("Estát {}s", a.effective_static_secs)
            } else if a.target_fps == 0 {
                "60 FPS".to_string()
            } else {
                format!("{} FPS", a.target_fps)
            };
            let mute_badge = if a.effective_muted { " · Mudo" } else { "" };
            let title = if a.status.is_active() {
                format!(
                    "{} · {:.0} MB · {} · {} · {}%{mute_badge}",
                    a.config.name,
                    a.ram_ws_mb,
                    rate_str,
                    a.effective_render_quality.label(),
                    a.effective_zoom_pct
                )
            } else {
                a.config.name.clone()
            };
            if left_w > 24 {
                self.draw_text(
                    &title,
                    Rect::new(h.x + 20, h.y, left_w - 22, h.h),
                    &self.formats.f11_semi,
                    if is_selected {
                        &self.brushes.text_primary
                    } else {
                        &self.brushes.text_secondary
                    },
                );
            }
        }

        let mut bx = h.right() - 5;
        for (label, bw, action, active_btn, tip) in btn_specs.into_iter().rev() {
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
                    active_btn,
                );
            }
            bx -= 3;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_inspector(
        &mut self,
        accounts: &[AccountRuntime],
        selected_acc: Option<&AccountRuntime>,
        rect: Rect,
        config: &AppConfig,
        inspector_tab: InspectorTab,
        catalog: &CatalogUiState,
        global: &GlobalTelemetry,
        global_samples: &VecDeque<TelemetrySample>,
        engine_restart_needed: bool,
    ) {
        self.fill_rect(rect, &self.brushes.panel_bg);
        self.draw_v_line(rect.x as f32 + 0.5, rect.y as f32, rect.bottom() as f32);

        let collapse_btn = Rect::new(rect.right() - 34, rect.y + 8, 24, 24);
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

        // Header title (selected account or Inspetor)
        if let Some(acc) = selected_acc {
            self.draw_status_dot(rect.x as f32 + 16.0, rect.y as f32 + 16.0, 4.0, &acc.status);
            self.draw_text(
                &acc.config.name,
                Rect::new(rect.x + 26, rect.y + 6, rect.w - 66, 18),
                &self.formats.f13_semi,
                &self.brushes.text_primary,
            );
            let focus_hint = if acc.is_webview_focused {
                " · EM FOCO"
            } else if acc.effective_static_secs > 0 {
                " · Estático"
            } else {
                ""
            };
            self.draw_text(
                &format!("{}{focus_hint}", acc.uptime_text()),
                Rect::new(rect.x + 12, rect.y + 24, rect.w - 52, 15),
                &self.formats.f11_reg,
                &self.brushes.text_secondary,
            );
        } else {
            self.draw_text(
                "Inspetor",
                Rect::new(rect.x + 12, rect.y + 8, rect.w - 54, 22),
                &self.formats.f13_semi,
                &self.brushes.text_primary,
            );
        }

        // Persistent Total Program Telemetry card
        let total_h = self.draw_total_program_card(
            accounts,
            global,
            global_samples,
            inner_x,
            rect.y + 44,
            inner_w,
        );

        // 3 clear tabs: Conta | Desempenho | Extensões
        let updates_n = catalog.updates_available_count();
        let ext_tab_label = if updates_n > 0 {
            format!("Extensões ({updates_n})")
        } else {
            "Extensões".to_string()
        };
        let tab_y = rect.y + 44 + total_h + 8;
        let tab_items: [(&str, UiAction, bool, &str); 3] = [
            (
                "Conta",
                UiAction::SwitchInspectorTab(InspectorTab::Account),
                inspector_tab == InspectorTab::Account,
                "Configurações e telemetria individual da janela selecionada",
            ),
            (
                "Desempenho",
                UiAction::SwitchInspectorTab(InspectorTab::Performance),
                inspector_tab == InspectorTab::Performance,
                "Perfis, FPS, 144p..1080p, Frame Estático, Som, Motor WebView2 e UI",
            ),
            (
                &ext_tab_label,
                UiAction::SwitchInspectorTab(InspectorTab::Extensions),
                inspector_tab == InspectorTab::Extensions,
                "Catálogo online (GitHub) e extensões unpacked",
            ),
        ];
        self.draw_button_row(inner_x, tab_y, inner_w, 24, 4, &tab_items);

        let body_top = tab_y + 32;
        let has_bottom_bar = inspector_tab == InspectorTab::Account && selected_acc.is_some();
        let body_bottom = (rect.bottom() - if has_bottom_bar { 40 } else { 10 }).max(body_top);
        let body_clip = d2d_rect(Rect::new(rect.x, body_top, rect.w, body_bottom - body_top));
        unsafe {
            self.dc_target
                .PushAxisAlignedClip(&body_clip, D2D1_ANTIALIAS_MODE_ALIASED);
        }
        self.inspector_clip_bounds = Some((body_top, body_bottom));
        let start_y = body_top - self.inspector_scroll_y;

        let end_y = match inspector_tab {
            InspectorTab::Account => {
                if let Some(acc) = selected_acc {
                    self.draw_inspector_account(
                        acc,
                        config,
                        inner_x,
                        start_y,
                        inner_w,
                        body_bottom,
                    )
                } else {
                    self.draw_text(
                        "Clique em qualquer janela ou na barra lateral para configurar a aba individual.",
                        Rect::new(inner_x + 8, body_top + 24, inner_w - 16, 60),
                        &self.formats.f12_reg_center_wrap,
                        &self.brushes.text_muted,
                    );
                    start_y + 84
                }
            }
            InspectorTab::Performance => self.draw_inspector_performance(
                config,
                engine_restart_needed,
                inner_x,
                start_y,
                inner_w,
            ),
            InspectorTab::Extensions => self.draw_inspector_extensions(
                accounts,
                selected_acc,
                catalog,
                inner_x,
                start_y,
                inner_w,
                body_bottom,
            ),
        };

        let content_h = (end_y - start_y).max(0);
        self.inspector_max_scroll = (content_h - (body_bottom - body_top)).max(0);
        self.inspector_scroll_y = self.inspector_scroll_y.clamp(0, self.inspector_max_scroll);
        self.inspector_clip_bounds = None;
        unsafe {
            self.dc_target.PopAxisAlignedClip();
        }

        if let Some(acc) = selected_acc {
            if inspector_tab == InspectorTab::Account {
                let id = acc.config.id.clone();
                let b_y = rect.bottom() - 34;
                let is_focus = config.layout_mode == LayoutMode::Focus;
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
                        "Ligar ou desligar esta janela",
                    ),
                    (
                        "Editar",
                        UiAction::EditAccountDialog(id.clone()),
                        false,
                        "Editar nome, URL e grupo da conta",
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
        }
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
        let engine_shared_mb = global.gpu_mb + global.shared_webview_mb;

        let line1 = format!(
            "App Rust: {:.0} MB · WebView2 (GPU+Rede): {:.0} MB",
            global.app_shell_mb, engine_shared_mb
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

    fn draw_stepper_row(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        label: &str,
        value: &str,
        dec_action: UiAction,
        inc_action: UiAction,
    ) {
        self.draw_text(
            label,
            Rect::new(x, y, (w - 118).max(40), 22),
            &self.formats.f11_reg,
            &self.brushes.text_secondary,
        );

        let rx = x + w - 114;
        let minus = Rect::new(rx, y, 22, 22);
        let m_hov = self.push_zone(minus, dec_action, format!("Diminuir {label}"));
        self.draw_button(minus, "-", &self.formats.f11_semi_center, false, m_hov, false);

        let val_box = Rect::new(rx + 24, y, 66, 22);
        self.fill_rounded(val_box, 4.0, &self.brushes.card_bg);
        self.stroke_rounded(val_box, 4.0, &self.brushes.border, 1.0);
        self.draw_text(
            value,
            val_box,
            &self.formats.f11_semi_center,
            &self.brushes.text_primary,
        );

        let plus = Rect::new(rx + 92, y, 22, 22);
        let p_hov = self.push_zone(plus, inc_action, format!("Aumentar {label}"));
        self.draw_button(plus, "+", &self.formats.f11_semi_center, false, p_hov, false);
    }

    fn draw_inspector_account(
        &mut self,
        acc: &AccountRuntime,
        config: &AppConfig,
        x: i32,
        mut y: i32,
        w: i32,
        _bottom: i32,
    ) -> i32 {
        let id = acc.config.id.clone();

        // Individual quick actions
        let quick_items: [(&str, UiAction, bool, &str); 3] = [
            ("Início", UiAction::HomeAccount(id.clone()), false, "Ir para URL inicial desta aba"),
            ("Recarregar", UiAction::ReloadAccount(id.clone()), false, "Recarregar esta aba"),
            (
                if acc.is_detached { "Acoplar" } else { "Destacar" },
                UiAction::DetachOrReattachAccount(id.clone()),
                acc.is_detached,
                "Destacar ou reacoplar janela",
            ),
        ];
        self.draw_button_row(x, y, w, 24, 4, &quick_items);
        y += 30;

        // Compact RAM & CPU Sparklines side-by-side
        let half_w = ((w - 6) / 2).max(40);
        let ram_vals: Vec<f32> = acc.samples.iter().map(|s| s.ram_mb).collect();
        self.draw_sparkline_card(
            Rect::new(x, y, half_w, 48),
            "Memória aba",
            &crate::monitor::format_memory_mb(acc.ram_ws_mb),
            &ram_vals,
            600.0,
            &self.brushes.blue,
            &self.brushes.blue_fill,
        );
        let cpu_vals: Vec<f32> = acc.samples.iter().map(|s| s.cpu_pct).collect();
        let fps_label = if acc.effective_static_secs > 0 {
            format!("CPU · Est {}s", acc.effective_static_secs)
        } else if acc.target_fps == 0 {
            "CPU · 60".to_string()
        } else {
            format!("CPU · {} FPS", acc.target_fps)
        };
        self.draw_sparkline_card(
            Rect::new(x + half_w + 6, y, half_w, 48),
            &fps_label,
            &format!("{:.1}%", acc.cpu_pct),
            &cpu_vals,
            25.0,
            &self.brushes.green,
            &self.brushes.green_fill,
        );
        y += 56;

        // Independent per-window configuration section
        self.draw_text(
            "Configuração Individual (só esta janela)",
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.text_secondary,
        );
        y += 18;

        let ind = acc.config.custom_perf_enabled;
        if ind {
            let mode_w = (w - 58).max(40);
            let mode_btn = Rect::new(x, y, mode_w, 22);
            let mode_hov = self.push_zone(
                mode_btn,
                UiAction::ToggleAccountIndividual(id.clone()),
                "Desativar configuração individual e voltar ao Global nesta janela",
            );
            self.draw_button(
                mode_btn,
                "Individual: ATIVO (desligar)",
                &self.formats.f11_semi_center,
                false,
                mode_hov,
                true,
            );
            let rst_btn = Rect::new(x + mode_w + 4, y, 54, 22);
            let rst_hov = self.push_zone(
                rst_btn,
                UiAction::ClearAccountOverrides(id.clone()),
                "Limpar todos os valores manuais desta janela",
            );
            self.draw_button(
                rst_btn,
                "Limpar",
                &self.formats.f11_semi_center,
                false,
                rst_hov,
                false,
            );
        } else {
            let mode_btn = Rect::new(x, y, w, 22);
            let mode_hov = self.push_zone(
                mode_btn,
                UiAction::ToggleAccountIndividual(id.clone()),
                "Habilitar ajustes individuais só para esta janela",
            );
            self.draw_button(
                mode_btn,
                "Individual: OFF (seguindo Global)",
                &self.formats.f11_semi_center,
                false,
                mode_hov,
                false,
            );
        }
        y += 26;

        let fps_tag = if ind && acc.config.custom_fps.is_some() { "M" } else { "G" };
        let eff_fps = if ind {
            acc.config.custom_fps.unwrap_or(acc.target_fps)
        } else {
            acc.target_fps
        };
        let eff_fps_str = if eff_fps == 0 {
            "60 FPS".to_string()
        } else {
            format!("{eff_fps} FPS")
        };
        self.draw_stepper_row(
            x,
            y,
            w,
            &format!("FPS ({fps_tag})"),
            &eff_fps_str,
            UiAction::StepAccountFps(id.clone(), -1),
            UiAction::StepAccountFps(id.clone(), 1),
        );
        y += 26;

        let zoom_tag = if ind && acc.config.custom_zoom_pct.is_some() { "M" } else { "G" };
        let eff_zoom = if ind {
            acc.config.custom_zoom_pct.unwrap_or(config.global_zoom_pct)
        } else {
            acc.effective_zoom_pct
        };
        self.draw_stepper_row(
            x,
            y,
            w,
            &format!("Zoom ({zoom_tag})"),
            &format!("{eff_zoom}%"),
            UiAction::StepAccountZoom(id.clone(), -10),
            UiAction::StepAccountZoom(id.clone(), 10),
        );
        y += 26;

        let q_tag = if ind && acc.config.custom_render_quality.is_some() { "M" } else { "G" };
        let eff_q = if ind {
            acc.config.custom_render_quality.unwrap_or(config.global_render_quality)
        } else {
            acc.effective_render_quality
        };
        self.draw_stepper_row(
            x,
            y,
            w,
            &format!("3D ({q_tag})"),
            eff_q.label(),
            UiAction::StepAccountRenderQuality(id.clone(), -1),
            UiAction::StepAccountRenderQuality(id.clone(), 1),
        );
        y += 26;

        let st_tag = if ind && acc.config.custom_static_frame_secs.is_some() { "M" } else { "G" };
        let st_val = if ind {
            acc.config
                .custom_static_frame_secs
                .unwrap_or(config.global_static_frame_secs)
        } else {
            acc.effective_static_secs
        };
        let st_active = st_val > 0;

        let mu_tag = if ind && acc.config.custom_muted.is_some() { "M" } else { "G" };
        let mu_val = if ind {
            acc.config.custom_muted.unwrap_or(config.global_muted)
        } else {
            acc.effective_muted
        };

        let row_pair: [(&str, UiAction, bool, &str); 2] = [
            (
                &format!("Estát ({st_tag}): {}", format_static_frame(st_val)),
                UiAction::CycleAccountStaticFrame(id.clone()),
                st_active,
                "Alternar intervalo de Frame Estático desta aba (OFF/2s/5s/10s/30s)",
            ),
            (
                &format!("Som ({mu_tag}): {}", if mu_val { "Mudo" } else { "Ativo" }),
                UiAction::ToggleAccountMute(id.clone()),
                mu_val,
                "Mutar ou desmutar apenas esta janela",
            ),
        ];
        self.draw_button_row(x, y, w, 22, 4, &row_pair);
        y += 28;

        // Individual Optimization section
        let opt_btn = Rect::new(x, y, w, 26);
        let opt_hovered = self.push_zone(
            opt_btn,
            UiAction::OptimizeAccount(id.clone()),
            "Recriar processo WebView2 desta conta liberando memória",
        );
        self.draw_button(
            opt_btn,
            "Otimizar (Recriar processo)",
            &self.formats.f12_semi_center,
            true,
            opt_hovered,
            false,
        );
        y += 30;

        let auto_label = if acc.config.auto_optimize_enabled {
            format!("Auto: > {} MB", acc.config.auto_optimize_threshold_mb)
        } else {
            "Auto: desligado".to_string()
        };
        let opt_pair: [(&str, UiAction, bool, &str); 2] = [
            (
                "GC Leve",
                UiAction::LightGcAccount(id.clone()),
                false,
                "Forçar coleta leve sem recarregar o jogo",
            ),
            (
                &auto_label,
                UiAction::ToggleAutoOptimize(id),
                acc.config.auto_optimize_enabled,
                "Alternar otimização automática por limite de RAM",
            ),
        ];
        self.draw_button_row(x, y, w, 22, 4, &opt_pair);
        y += 28;

        // Account history
        self.draw_text(
            "Histórico desta conta",
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.text_secondary,
        );
        y += 18;

        if acc.history.is_empty() {
            self.draw_text(
                "Sem eventos recentes.",
                Rect::new(x, y, w, 16),
                &self.formats.f11_reg,
                &self.brushes.text_muted,
            );
            return y + 18;
        }

        for entry in acc.history.iter().rev().take(12) {
            let line = format!("{}  {}", entry.timestamp, entry.message);
            self.draw_text(
                &line,
                Rect::new(x, y, w, 15),
                &self.formats.f11_reg,
                &self.brushes.text_secondary,
            );
            y += 16;
        }
        y + 6
    }

    fn draw_inspector_performance(
        &mut self,
        config: &AppConfig,
        engine_restart_needed: bool,
        x: i32,
        mut y: i32,
        w: i32,
    ) -> i32 {
        // Section 1: Ready Profiles
        self.draw_text(
            &format!("Perfis Prontos (Atual: {})", config.perf_profile.label()),
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.text_secondary,
        );
        y += 18;

        let p_row1: [(&str, UiAction, bool, &str); 2] = [
            (
                "Ultra Eco (PC Fraco)",
                UiAction::ApplyPerformanceProfile(PerformanceProfile::UltraEco),
                config.perf_profile == PerformanceProfile::UltraEco,
                "5 FPS ativa · 1 FPS fundo · 144p · Estático 5s · Som OFF",
            ),
            (
                "Idle Farm (Rec.)",
                UiAction::ApplyPerformanceProfile(PerformanceProfile::IdleFarm),
                config.perf_profile == PerformanceProfile::IdleFarm,
                "10 FPS ativa · 2 FPS fundo · 360p · Estático 5s · Som OFF",
            ),
        ];
        self.draw_button_row(x, y, w, 24, 4, &p_row1);
        y += 28;

        let p_row2: [(&str, UiAction, bool, &str); 2] = [
            (
                "Equilibrado",
                UiAction::ApplyPerformanceProfile(PerformanceProfile::Balanced),
                config.perf_profile == PerformanceProfile::Balanced,
                "20 FPS ativa · 5 FPS fundo · 480p · Sem frame estático",
            ),
            (
                "Fluido (60 FPS)",
                UiAction::ApplyPerformanceProfile(PerformanceProfile::Fluid),
                config.perf_profile == PerformanceProfile::Fluid,
                "60 FPS nativa · 15 FPS fundo · Qualidade Nativa · Eco OFF",
            ),
        ];
        self.draw_button_row(x, y, w, 24, 4, &p_row2);
        y += 28;

        let p_row3: [(&str, UiAction, bool, &str); 2] = [
            (
                if config.saved_profile.is_some() {
                    "★ Meu Perfil"
                } else {
                    "★ Meu Perfil (vazio)"
                },
                UiAction::ApplySavedProfile,
                config.perf_profile == PerformanceProfile::Custom
                    && config.saved_profile.is_some(),
                "Restaura o perfil personalizado salvo (Global + individuais das contas)",
            ),
            (
                "Salvar Atual",
                UiAction::SaveCurrentProfile,
                false,
                "Salva Global + ajustes individuais de todas as contas neste perfil",
            ),
        ];
        self.draw_button_row(x, y, w, 24, 4, &p_row3);
        y += 26;

        if let Some(summary) = config.saved_profile_summary() {
            self.draw_text(
                &format!("Salvo: {summary}"),
                Rect::new(x, y, w, 15),
                &self.formats.f11_reg,
                &self.brushes.text_muted,
            );
            y += 16;
        } else {
            y += 2;
        }

        let force_btn = Rect::new(x, y, w, 22);
        let force_hov = self.push_zone(
            force_btn,
            UiAction::ForceGlobalToAllAccounts,
            "Desativar modo individual em todas as abas para obedecer o Global",
        );
        self.draw_button(
            force_btn,
            "Aplicar Global em Todas as Abas",
            &self.formats.f11_semi_center,
            false,
            force_hov,
            false,
        );
        y += 30;

        // Section 2: Global Dynamic Controls
        self.draw_text(
            "Ajustes Globais (Ao Vivo)",
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.text_secondary,
        );
        y += 18;

        let row_eco_mute: [(&str, UiAction, bool, &str); 2] = [
            (
                if config.eco_mode { "Eco: ON" } else { "Eco: OFF" },
                UiAction::ToggleEcoMode,
                config.eco_mode,
                "Ligar/desligar Eco Global em todas as contas",
            ),
            (
                if config.global_muted { "Som Global: OFF" } else { "Som Global: ON" },
                UiAction::ToggleGlobalMute,
                config.global_muted,
                "Mutar ou desmutar todas as contas com 1 clique",
            ),
        ];
        self.draw_button_row(x, y, w, 23, 4, &row_eco_mute);
        y += 27;

        let row_static: [(&str, UiAction, bool, &str); 2] = [
            (
                &format!("Estático: {}", format_static_frame(config.global_static_frame_secs)),
                UiAction::CycleGlobalStaticFrame,
                config.global_static_frame_secs > 0,
                "Pausar desenho 3D deixando frame estático (OFF/2s/5s/10s/30s)",
            ),
            (
                &format!("Escopo: {}", config.global_static_scope.label()),
                UiAction::ToggleGlobalStaticScope,
                config.global_static_scope == StaticFrameScope::AllWindows,
                "Só abas em fundo (clique foca) vs Todas as abas (AFK total)",
            ),
        ];
        self.draw_button_row(x, y, w, 23, 4, &row_static);
        y += 27;

        let sleep_btn = Rect::new(x, y, w, 22);
        let sleep_hov = self.push_zone(
            sleep_btn,
            UiAction::ToggleStaticSleepHud,
            "Reduz também rAF/HUD para 1 FPS em abas com Frame Estático ativo",
        );
        self.draw_button(
            sleep_btn,
            if config.static_sleep_hud {
                "Dormir HUD em Frame Estático: ON (1 FPS)"
            } else {
                "Dormir HUD em Frame Estático: OFF"
            },
            &self.formats.f11_semi_center,
            false,
            sleep_hov,
            config.static_sleep_hud,
        );
        y += 27;

        self.draw_stepper_row(
            x,
            y,
            w,
            "FPS Janela Focada",
            &format!("{} FPS", config.global_active_fps),
            UiAction::StepGlobalActiveFps(-1),
            UiAction::StepGlobalActiveFps(1),
        );
        y += 26;

        self.draw_stepper_row(
            x,
            y,
            w,
            "FPS Abas em Fundo",
            &format!("{} FPS", config.global_background_fps),
            UiAction::StepGlobalBackgroundFps(-1),
            UiAction::StepGlobalBackgroundFps(1),
        );
        y += 26;

        self.draw_stepper_row(
            x,
            y,
            w,
            "FPS Bandeja",
            &format!("{} FPS", config.global_tray_fps),
            UiAction::StepGlobalTrayFps(-1),
            UiAction::StepGlobalTrayFps(1),
        );
        y += 26;

        self.draw_stepper_row(
            x,
            y,
            w,
            "Zoom Global",
            &format!("{}%", config.global_zoom_pct),
            UiAction::StepGlobalZoom(-10),
            UiAction::StepGlobalZoom(10),
        );
        y += 26;

        self.draw_stepper_row(
            x,
            y,
            w,
            "Qualidade 3D",
            config.global_render_quality.label(),
            UiAction::StepGlobalRenderQuality(-1),
            UiAction::StepGlobalRenderQuality(1),
        );
        y += 32;

        // Section 3: Optional WebView2 Engine Caps
        self.draw_text(
            "Motor WebView2 (Capagens Opcionais)",
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.text_secondary,
        );
        y += 18;

        let e_row1: [(&str, UiAction, bool, &str); 2] = [
            (
                if config.engine.low_gpu_cache { "Cache GPU/Disco*: ON" } else { "Cache GPU/Disco*: OFF" },
                UiAction::ToggleEngineLowGpuCache,
                config.engine.low_gpu_cache,
                "Limita cache de disco, mídia e shaders da GPU (aplica ao reiniciar)",
            ),
            (
                if config.engine.eco_webgl_context { "WebGL Eco: ON" } else { "WebGL Eco: OFF" },
                UiAction::ToggleEngineEcoWebGl,
                config.engine.eco_webgl_context,
                "Força GPU low-power e desativa MSAA quando abaixo de Nativo",
            ),
        ];
        self.draw_button_row(x, y, w, 23, 4, &e_row1);
        y += 27;

        let e_row2: [(&str, UiAction, bool, &str); 2] = [
            (
                if config.engine.optimize_v8_memory { "V8 Compacto*: ON" } else { "V8 Compacto*: OFF" },
                UiAction::ToggleEngineOptimizeV8,
                config.engine.optimize_v8_memory,
                "Passa --optimize-for-size para o heap JS (aplica ao reiniciar)",
            ),
            (
                if config.engine.disable_engine_audio { "Motor Mudo*: ON" } else { "Motor Mudo*: OFF" },
                UiAction::ToggleEngineDisableAudio,
                config.engine.disable_engine_audio,
                "Passa --mute-audio direto no Chromium (aplica ao reiniciar)",
            ),
        ];
        self.draw_button_row(x, y, w, 23, 4, &e_row2);
        y += 27;

        let e_row3: [(&str, UiAction, bool, &str); 2] = [
            (
                if config.engine.disable_edge_ooui_features {
                    "Sem OOUI/PDF*: ON"
                } else {
                    "Sem OOUI/PDF*: OFF"
                },
                UiAction::ToggleEngineDisableEdgeOoui,
                config.engine.disable_edge_ooui_features,
                "Desativa msWebOOUI, msPdfOOUI e SmartScreen (aplica ao reiniciar)",
            ),
            (
                if config.engine.disable_gpu_msaa {
                    "Sem MSAA GPU*: ON"
                } else {
                    "Sem MSAA GPU*: OFF"
                },
                UiAction::ToggleEngineDisableGpuMsaa,
                config.engine.disable_gpu_msaa,
                "Desativa MSAA na GPU/Canvas (--gpu-rasterization-msaa-sample-count=0 — aplica ao reiniciar)",
            ),
        ];
        self.draw_button_row(x, y, w, 23, 4, &e_row3);
        y += 26;

        let engine_note = if engine_restart_needed {
            "* Reinicie o IdleNav para aplicar alterações no motor."
        } else {
            "* Opções com * aplicam ao reiniciar o app."
        };
        let note_brush = if engine_restart_needed {
            &self.brushes.amber
        } else {
            &self.brushes.text_muted
        };
        self.draw_text(engine_note, Rect::new(x, y, w, 16), &self.formats.f11_reg, note_brush);
        y += 22;

        // Section 4: Interface & Maintenance
        self.draw_text(
            "Interface & Manutenção",
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.text_secondary,
        );
        y += 18;

        let ui_btn = Rect::new(x, y, w, 23);
        let ui_hov = self.push_zone(
            ui_btn,
            UiAction::ToggleUiAutoMode,
            "Alternar modo Automático (recolhe painéis em janela pequena) / Manual",
        );
        self.draw_button(
            ui_btn,
            if config.ui_auto_mode {
                "Modo UI: Automático (responsivo)"
            } else {
                "Modo UI: Manual (painéis fixos)"
            },
            &self.formats.f11_semi_center,
            false,
            ui_hov,
            config.ui_auto_mode,
        );
        y += 27;

        let gc_trim_row: [(&str, UiAction, bool, &str); 2] = [
            (
                if config.periodic_gc_enabled { "GC Auto (10m)" } else { "GC Auto: OFF" },
                UiAction::TogglePeriodicGc,
                config.periodic_gc_enabled,
                "Ativar ou desativar GC leve periódico sem recarregar abas",
            ),
            (
                if config.auto_trim_ram_enabled { "Trim Auto (5m)" } else { "Trim Auto: OFF" },
                UiAction::ToggleAutoTrimRam,
                config.auto_trim_ram_enabled,
                "Ativar ou desativar EmptyWorkingSet automático a cada 5 min",
            ),
        ];
        self.draw_button_row(x, y, w, 23, 4, &gc_trim_row);
        y += 27;

        let global_btns: [(&str, UiAction, bool, &str); 3] = [
            (
                "GC Todas",
                UiAction::GlobalGcAll,
                false,
                "Executar GC leve em todas as abas ativas",
            ),
            (
                "Limpar RAM",
                UiAction::TrimAllWorkingSets,
                false,
                "GC leve + EmptyWorkingSet no Windows (sem reload)",
            ),
            (
                "Recarregar",
                UiAction::GlobalReloadAll,
                false,
                "Recarregar todas as abas ativas",
            ),
        ];
        self.draw_button_row(x, y, w, 25, 4, &global_btns);
        y + 32
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_inspector_extensions(
        &mut self,
        accounts: &[AccountRuntime],
        selected_acc: Option<&AccountRuntime>,
        catalog: &CatalogUiState,
        x: i32,
        mut y: i32,
        w: i32,
        _bottom: i32,
    ) -> i32 {
        let refresh_btn = Rect::new(x, y, w, 28);
        let refresh_hovered = if catalog.loading {
            false
        } else {
            self.push_zone(
                refresh_btn,
                UiAction::RefreshExtensionCatalog,
                "Buscar catálogo e atualizações no GitHub",
            )
        };
        let refresh_lbl = if catalog.loading {
            "Buscando catálogo no GitHub..."
        } else {
            "↻ Atualizar Catálogo (GitHub)"
        };
        self.draw_button(
            refresh_btn,
            refresh_lbl,
            &self.formats.f12_semi_center,
            true,
            refresh_hovered,
            catalog.loading,
        );
        y += 34;

        if let Some(err) = &catalog.last_error {
            let banner = Rect::new(x, y, w, 34);
            self.fill_rounded(banner, 5.0, &self.brushes.red_soft);
            self.stroke_rounded(banner, 5.0, &self.brushes.red, 1.0);
            self.draw_text(
                err,
                Rect::new(banner.x + 8, banner.y + 4, banner.w - 16, banner.h - 8),
                &self.formats.f11_reg_wrap,
                &self.brushes.red,
            );
            y += 40;
        } else if let Some(msg) = &catalog.status_message {
            let banner = Rect::new(x, y, w, 28);
            self.fill_rounded(banner, 5.0, &self.brushes.blue_fill);
            self.stroke_rounded(banner, 5.0, &self.brushes.blue, 1.0);
            self.draw_text(
                msg,
                Rect::new(banner.x + 8, banner.y + 2, banner.w - 16, banner.h - 4),
                &self.formats.f11_semi,
                &self.brushes.text_primary,
            );
            y += 34;
        }

        // 1. Instaladas do Catálogo
        self.draw_text(
            &format!("INSTALADAS ({})", catalog.installed.len()),
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.blue,
        );
        y += 20;

        if catalog.installed.is_empty() {
            self.draw_text(
                "Nenhuma extensão do catálogo instalada ainda.",
                Rect::new(x, y, w, 18),
                &self.formats.f11_reg,
                &self.brushes.text_muted,
            );
            y += 24;
        } else {
            for plugin in &catalog.installed {
                let update_opt = catalog.available_update_for(&plugin.id);
                let is_busy = catalog.busy_id.as_deref() == Some(plugin.id.as_str());
                let card_h = if update_opt.is_some() { 82 } else { 52 };
                let card = Rect::new(x, y, w, card_h);
                self.fill_rounded(card, 6.0, &self.brushes.card_bg);
                self.stroke_rounded(
                    card,
                    6.0,
                    if plugin.enabled {
                        &self.brushes.indigo
                    } else {
                        &self.brushes.border
                    },
                    1.0,
                );

                self.draw_text(
                    &format!("{}  v{}", plugin.name, plugin.version),
                    Rect::new(card.x + 8, card.y + 5, card.w - 86, 17),
                    &self.formats.f12_semi,
                    &self.brushes.text_primary,
                );
                let panel_tag = if plugin.has_desktop_panel {
                    " · Painel Desktop"
                } else {
                    ""
                };
                self.draw_text(
                    &format!("{}{}", plugin.game, panel_tag),
                    Rect::new(card.x + 8, card.y + 23, card.w - 86, 15),
                    &self.formats.f11_reg,
                    &self.brushes.text_secondary,
                );

                let tog_btn = Rect::new(card.right() - 72, card.y + 6, 40, 20);
                let tog_hovered = if is_busy {
                    false
                } else {
                    self.push_zone(
                        tog_btn,
                        UiAction::ToggleCatalogPlugin(plugin.id.clone()),
                        "Ativar ou desativar extensão",
                    )
                };
                self.draw_button(
                    tog_btn,
                    if plugin.enabled { "ON" } else { "OFF" },
                    &self.formats.f11_semi_center,
                    false,
                    tog_hovered,
                    plugin.enabled,
                );

                let del_btn = Rect::new(card.right() - 26, card.y + 6, 20, 20);
                let del_hovered = if is_busy {
                    false
                } else {
                    self.push_zone(
                        del_btn,
                        UiAction::RemoveCatalogPlugin(plugin.id.clone()),
                        "Desinstalar extensão",
                    )
                };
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

                if let Some(up) = update_opt {
                    let up_btn = Rect::new(card.x + 8, card.y + 50, card.w - 16, 24);
                    let up_hovered = if is_busy || catalog.busy_id.is_some() {
                        false
                    } else {
                        self.push_zone(
                            up_btn,
                            UiAction::InstallCatalogExtension(plugin.id.clone()),
                            &format!("Atualizar para v{}", up.version),
                        )
                    };
                    let up_lbl = if is_busy {
                        "Baixando atualização...".to_string()
                    } else {
                        format!("↑ Atualizar para v{}", up.version)
                    };
                    self.draw_button(
                        up_btn,
                        &up_lbl,
                        &self.formats.f11_semi_center,
                        true,
                        up_hovered,
                        false,
                    );
                }

                y += card_h + 6;
            }
        }

        y += 6;
        // 2. Catálogo Online (GitHub)
        self.draw_text(
            "CATÁLOGO DISPONÍVEL (GITHUB)",
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.blue,
        );
        y += 20;

        if catalog.catalog.is_empty() {
            self.draw_text(
                if catalog.loading {
                    "Carregando lista..."
                } else {
                    "Nenhuma extensão listada. Clique em Atualizar Catálogo."
                },
                Rect::new(x, y, w, 28),
                &self.formats.f11_reg_wrap,
                &self.brushes.text_muted,
            );
            y += 34;
        } else {
            for entry in &catalog.catalog {
                let installed_match = catalog.installed_by_id(&entry.id);
                let has_update = catalog.available_update_for(&entry.id).is_some();
                let is_busy = catalog.busy_id.as_deref() == Some(entry.id.as_str());
                let any_busy = catalog.busy_id.is_some();

                let card = Rect::new(x, y, w, 92);
                self.fill_rounded(card, 6.0, &self.brushes.card_bg);
                self.stroke_rounded(card, 6.0, &self.brushes.border, 1.0);

                self.draw_text(
                    &format!("{}  v{}", entry.name, entry.version),
                    Rect::new(card.x + 8, card.y + 6, card.w - 16, 16),
                    &self.formats.f12_semi,
                    &self.brushes.text_primary,
                );
                let author_part = if entry.author.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", entry.author)
                };
                self.draw_text(
                    &format!("{}{}", entry.game, author_part),
                    Rect::new(card.x + 8, card.y + 23, card.w - 16, 14),
                    &self.formats.f11_reg,
                    &self.brushes.text_secondary,
                );
                self.draw_text(
                    &entry.description,
                    Rect::new(card.x + 8, card.y + 38, card.w - 16, 28),
                    &self.formats.f11_reg_wrap,
                    &self.brushes.text_muted,
                );

                let act_btn = Rect::new(card.x + 8, card.y + 66, card.w - 16, 20);
                if is_busy {
                    self.draw_button(
                        act_btn,
                        "Baixando do GitHub...",
                        &self.formats.f11_semi_center,
                        false,
                        false,
                        true,
                    );
                } else if has_update {
                    let hov = if any_busy {
                        false
                    } else {
                        self.push_zone(
                            act_btn,
                            UiAction::InstallCatalogExtension(entry.id.clone()),
                            "Baixar nova versão",
                        )
                    };
                    self.draw_button(
                        act_btn,
                        "↑ Atualizar",
                        &self.formats.f11_semi_center,
                        true,
                        hov,
                        false,
                    );
                } else if installed_match.is_some() {
                    self.fill_rounded(act_btn, 4.0, &self.brushes.green_fill);
                    self.draw_text(
                        "✓ Instalada",
                        act_btn,
                        &self.formats.f11_semi_center,
                        &self.brushes.green,
                    );
                } else {
                    let hov = if any_busy {
                        false
                    } else {
                        self.push_zone(
                            act_btn,
                            UiAction::InstallCatalogExtension(entry.id.clone()),
                            "Baixar e instalar pelo GitHub",
                        )
                    };
                    self.draw_button(
                        act_btn,
                        "↓ Instalar",
                        &self.formats.f11_semi_center,
                        true,
                        hov,
                        false,
                    );
                }

                y += 98;
            }
        }

        y += 8;
        // 3. Extensões Locais (Unpacked)
        self.draw_text(
            "LOCAIS (PASTA UNPACKED)",
            Rect::new(x, y, w, 16),
            &self.formats.f11_semi,
            &self.brushes.text_secondary,
        );
        y += 20;

        let add_btn = Rect::new(x, y, w, 24);
        let add_hovered = self.push_zone(
            add_btn,
            UiAction::AddExtensionFolder,
            "Carregar pasta de extensão unpacked manualmente",
        );
        self.draw_button(
            add_btn,
            "+ Carregar pasta (unpacked)",
            &self.formats.f11_semi_center,
            false,
            add_hovered,
            false,
        );
        y += 30;

        let raw_exts: &[LoadedExtensionInfo] = if let Some(acc) = selected_acc {
            if !acc.loaded_extensions.is_empty() {
                &acc.loaded_extensions
            } else {
                accounts
                    .iter()
                    .find(|other| !other.loaded_extensions.is_empty())
                    .map(|other| other.loaded_extensions.as_slice())
                    .unwrap_or(&[])
            }
        } else {
            accounts
                .iter()
                .find(|other| !other.loaded_extensions.is_empty())
                .map(|other| other.loaded_extensions.as_slice())
                .unwrap_or(&[])
        };

        let local_exts: Vec<&LoadedExtensionInfo> = raw_exts
            .iter()
            .filter(|e| !is_catalog_managed_path(&e.path))
            .collect();

        let online_acc_id = selected_acc
            .filter(|a| a.status.is_active() && !a.loaded_extensions.is_empty())
            .map(|a| a.config.id.clone());

        for ext in local_exts {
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
            if let Some(acc_id) = &online_acc_id {
                if let Some(page) = &ext.popup_page {
                    let btn = Rect::new(chip_x, chip_y, 58, 20);
                    let url = format!("chrome-extension://{}/{}", ext.id, page.trim_start_matches('/'));
                    let hovered = self.push_zone(
                        btn,
                        UiAction::OpenExtensionPage {
                            account_id: acc_id.clone(),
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
                            account_id: acc_id.clone(),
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
                    "Selecione uma conta ativa p/ popup",
                    Rect::new(chip_x, chip_y, card.w - 16, 20),
                    &self.formats.f11_reg,
                    &self.brushes.text_muted,
                );
            }

            y += 58;
        }
        y + 8
    }

    fn draw_status_bar(&self, rect: Rect, config: &AppConfig, global: &GlobalTelemetry) {
        self.fill_rect(rect, &self.brushes.panel_bg);
        self.draw_h_line(rect.x as f32, rect.right() as f32, rect.y as f32 + 0.5);

        let left_text = format!(
            "{} · Eco: {} · FPS {}/{}/{} · 3D: {} · Estát: {} · Zoom {}% · Som: {}",
            config.perf_profile.label(),
            if config.eco_mode { "ON" } else { "OFF" },
            config.global_active_fps,
            config.global_background_fps,
            config.global_tray_fps,
            config.global_render_quality.label(),
            format_static_frame(config.global_static_frame_secs),
            config.global_zoom_pct,
            if config.global_muted { "OFF" } else { "ON" },
        );
        let left_w = (rect.w * 58 / 100).max(200);
        self.draw_text(
            &left_text,
            Rect::new(rect.x + 12, rect.y, left_w, rect.h),
            &self.formats.f11_reg,
            &self.brushes.text_muted,
        );

        let right_w = (rect.w - left_w - 24).max(0);
        if right_w > 60 {
            let total_str = crate::monitor::format_memory_mb(global.total_ram_mb);
            let engine_mb = global.gpu_mb + global.shared_webview_mb;
            let telemetry_text = format!(
                "App: {:.0} MB · WebView2: {:.0} MB · Total: {} · CPU: {:.1}% · v0.3.0",
                global.app_shell_mb,
                engine_mb,
                total_str,
                global.total_cpu_pct
            );
            self.draw_text(
                &telemetry_text,
                Rect::new(rect.x + left_w + 12, rect.y, right_w, rect.h),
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
