use crate::config::LayoutMode;

pub const SIDEBAR_WIDTH: i32 = 228;
pub const INSPECTOR_WIDTH: i32 = 340;
pub const TOP_BAR_HEIGHT: i32 = 38;
pub const STATUS_BAR_HEIGHT: i32 = 26;
pub const TILE_HEADER_HEIGHT: i32 = 28;
pub const TILE_GAP: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn right(&self) -> i32 {
        self.x + self.w
    }

    pub const fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub const fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    pub const fn contains(&self, px: i32, py: i32) -> bool {
        !self.is_empty()
            && px >= self.x
            && px < self.x + self.w
            && py >= self.y
            && py < self.y + self.h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileLayout {
    pub account_id: String,
    pub tile_rect: Rect,
    pub header_rect: Rect,
    pub webview_rect: Rect,
    pub is_top: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppLayout {
    pub top_bar_rect: Rect,
    pub sidebar_rect: Rect,
    pub center_rect: Rect,
    pub inspector_rect: Rect,
    pub game_panel_rect: Rect,
    pub status_bar_rect: Rect,
    pub tiles: Vec<TileLayout>,
}

fn split_tile(account_id: String, tile_rect: Rect, is_top: bool) -> TileLayout {
    let header_h = TILE_HEADER_HEIGHT.min(tile_rect.h.max(0));
    let header_rect = Rect::new(tile_rect.x, tile_rect.y, tile_rect.w, header_h);
    let webview_rect = Rect::new(
        tile_rect.x,
        tile_rect.y + header_h,
        tile_rect.w,
        (tile_rect.h - header_h).max(0),
    );
    TileLayout {
        account_id,
        tile_rect,
        header_rect,
        webview_rect,
        is_top,
    }
}

fn grid_dimensions(count: usize) -> (i32, i32) {
    match count {
        0 => (0, 0),
        1 => (1, 1),
        2 => (2, 1),
        3..=4 => (2, 2),
        5..=6 => (3, 2),
        7..=9 => (3, 3),
        _ => {
            let cols = 4;
            let rows = ((count + 3) / 4) as i32;
            (cols, rows)
        }
    }
}

/// Computes pixel bounds for two-axis or one-axis strips with exact `TILE_GAP` spacing.
fn slice_span(origin: i32, total: i32, index: i32, count: i32, gap: i32) -> (i32, i32) {
    let avail = (total - gap * (count - 1)).max(0);
    let start = origin + (index * avail) / count + index * gap;
    let end = origin + ((index + 1) * avail) / count + index * gap;
    (start, (end - start).max(0))
}

pub fn compute_layout(
    client_w: i32,
    client_h: i32,
    sidebar_visible: bool,
    inspector_visible: bool,
    game_panel_visible: bool,
    layout_mode: LayoutMode,
    visible_account_ids: &[String],
    focused_account_id: Option<&str>,
) -> AppLayout {
    let w = client_w.max(0);
    let h = client_h.max(0);

    let top_h = TOP_BAR_HEIGHT.min(h);
    let top_bar_rect = Rect::new(0, 0, w, top_h);

    let rem_h = (h - top_h).max(0);
    let status_h = STATUS_BAR_HEIGHT.min(rem_h);
    let main_h = (rem_h - status_h).max(0);
    let status_bar_rect = Rect::new(0, top_h + main_h, w, status_h);

    let sidebar_w = if sidebar_visible {
        SIDEBAR_WIDTH.min(w)
    } else {
        0
    };
    let sidebar_rect = Rect::new(0, top_h, sidebar_w, main_h);

    let rem_w = (w - sidebar_w).max(0);
    let right_w = if inspector_visible || game_panel_visible {
        INSPECTOR_WIDTH.min(rem_w)
    } else {
        0
    };
    let center_w = (rem_w - right_w).max(0);

    let center_rect = Rect::new(sidebar_w, top_h, center_w, main_h);
    let right_x = sidebar_w + center_w;
    let (inspector_rect, game_panel_rect) = match (inspector_visible, game_panel_visible) {
        (true, true) => {
            let gap = TILE_GAP.min(main_h);
            let top_panel_h = (main_h - gap).max(0) / 2;
            let bot_panel_y = top_h + top_panel_h + gap;
            let bot_panel_h = (top_h + main_h - bot_panel_y).max(0);
            (
                Rect::new(right_x, top_h, right_w, top_panel_h),
                Rect::new(right_x, bot_panel_y, right_w, bot_panel_h),
            )
        }
        (true, false) => (Rect::new(right_x, top_h, right_w, main_h), Rect::default()),
        (false, true) => (Rect::default(), Rect::new(right_x, top_h, right_w, main_h)),
        (false, false) => (Rect::default(), Rect::default()),
    };

    let mut tiles = Vec::with_capacity(visible_account_ids.len());
    if visible_account_ids.is_empty() || center_rect.is_empty() {
        return AppLayout {
            top_bar_rect,
            sidebar_rect,
            center_rect,
            inspector_rect,
            game_panel_rect,
            status_bar_rect,
            tiles,
        };
    }

    match layout_mode {
        LayoutMode::Grid => {
            let (cols, rows) = grid_dimensions(visible_account_ids.len());
            for (idx, account_id) in visible_account_ids.iter().enumerate() {
                let col = (idx as i32) % cols;
                let row = (idx as i32) / cols;
                let (x, tw) = slice_span(center_rect.x, center_rect.w, col, cols, TILE_GAP);
                let (y, th) = slice_span(center_rect.y, center_rect.h, row, rows, TILE_GAP);
                tiles.push(split_tile(account_id.clone(), Rect::new(x, y, tw, th), true));
            }
        }
        LayoutMode::Focus => {
            let focused_idx = focused_account_id
                .and_then(|fid| visible_account_ids.iter().position(|id| id == fid))
                .unwrap_or(0);
            for (idx, account_id) in visible_account_ids.iter().enumerate() {
                // Keep background WebViews at full valid non-zero bounds so Chromium never throttles them.
                tiles.push(split_tile(
                    account_id.clone(),
                    center_rect,
                    idx == focused_idx,
                ));
            }
        }
        LayoutMode::Columns => {
            let cols = visible_account_ids.len() as i32;
            for (idx, account_id) in visible_account_ids.iter().enumerate() {
                let (x, tw) = slice_span(center_rect.x, center_rect.w, idx as i32, cols, TILE_GAP);
                tiles.push(split_tile(
                    account_id.clone(),
                    Rect::new(x, center_rect.y, tw, center_rect.h),
                    true,
                ));
            }
        }
    }

    AppLayout {
        top_bar_rect,
        sidebar_rect,
        center_rect,
        inspector_rect,
        game_panel_rect,
        status_bar_rect,
        tiles,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: usize) -> Vec<String> {
        (1..=n).map(|i| format!("acc_{i}")).collect()
    }

    #[test]
    fn rect_helpers_behave_correctly() {
        let r = Rect::new(10, 20, 100, 50);
        assert_eq!(r.right(), 110);
        assert_eq!(r.bottom(), 70);
        assert!(!r.is_empty());
        assert!(r.contains(10, 20));
        assert!(r.contains(109, 69));
        assert!(!r.contains(110, 20));
        assert!(!r.contains(10, 70));
        assert!(!r.contains(9, 20));

        let empty = Rect::new(0, 0, 0, 10);
        assert!(empty.is_empty());
        assert!(!empty.contains(0, 0));
    }

    #[test]
    fn grid_layout_for_1_2_3_4_6_accounts() {
        let cw = 1500;
        let ch = 900;
        let expected_center_w = cw - SIDEBAR_WIDTH - INSPECTOR_WIDTH;
        let expected_center_h = ch - TOP_BAR_HEIGHT - STATUS_BAR_HEIGHT;

        // 1 account -> 1x1
        let l1 = compute_layout(cw, ch, true, true, false, LayoutMode::Grid, &ids(1), None);
        assert_eq!(l1.top_bar_rect, Rect::new(0, 0, cw, TOP_BAR_HEIGHT));
        assert_eq!(
            l1.center_rect,
            Rect::new(SIDEBAR_WIDTH, TOP_BAR_HEIGHT, expected_center_w, expected_center_h)
        );
        assert_eq!(l1.tiles.len(), 1);
        assert_eq!(l1.tiles[0].tile_rect, l1.center_rect);
        assert_eq!(l1.tiles[0].header_rect.h, TILE_HEADER_HEIGHT);
        assert_eq!(
            l1.tiles[0].webview_rect,
            Rect::new(
                SIDEBAR_WIDTH,
                TOP_BAR_HEIGHT + TILE_HEADER_HEIGHT,
                expected_center_w,
                expected_center_h - TILE_HEADER_HEIGHT
            )
        );
        assert!(l1.tiles[0].is_top);

        // 2 accounts -> 2x1
        let l2 = compute_layout(cw, ch, true, true, false, LayoutMode::Grid, &ids(2), None);
        assert_eq!(l2.tiles.len(), 2);
        assert_eq!(l2.tiles[0].tile_rect.y, l2.tiles[1].tile_rect.y);
        assert_eq!(l2.tiles[0].tile_rect.h, expected_center_h);
        assert_eq!(l2.tiles[1].tile_rect.x - l2.tiles[0].tile_rect.right(), TILE_GAP);
        assert_eq!(l2.tiles[1].tile_rect.right(), l2.center_rect.right());

        // 3 accounts -> 2x2
        let l3 = compute_layout(cw, ch, true, true, false, LayoutMode::Grid, &ids(3), None);
        assert_eq!(l3.tiles.len(), 3);
        assert_eq!(l3.tiles[2].tile_rect.x, l3.tiles[0].tile_rect.x);
        assert_eq!(l3.tiles[2].tile_rect.y - l3.tiles[0].tile_rect.bottom(), TILE_GAP);
        assert!(l3.tiles.iter().all(|t| t.is_top && !t.webview_rect.is_empty()));

        // 4 accounts -> 2x2
        let l4 = compute_layout(cw, ch, true, true, false, LayoutMode::Grid, &ids(4), None);
        assert_eq!(l4.tiles.len(), 4);
        assert_eq!(l4.tiles[3].tile_rect.x, l4.tiles[1].tile_rect.x);
        assert_eq!(l4.tiles[3].tile_rect.y, l4.tiles[2].tile_rect.y);
        assert_eq!(l4.tiles[3].tile_rect.bottom(), l4.center_rect.bottom());

        // 6 accounts -> 3x2
        let l6 = compute_layout(cw, ch, true, true, false, LayoutMode::Grid, &ids(6), None);
        assert_eq!(l6.tiles.len(), 6);
        // Row 0 has tiles 0, 1, 2
        assert_eq!(l6.tiles[0].tile_rect.y, TOP_BAR_HEIGHT);
        assert_eq!(l6.tiles[1].tile_rect.y, TOP_BAR_HEIGHT);
        assert_eq!(l6.tiles[2].tile_rect.y, TOP_BAR_HEIGHT);
        assert_eq!(l6.tiles[1].tile_rect.x - l6.tiles[0].tile_rect.right(), TILE_GAP);
        assert_eq!(l6.tiles[2].tile_rect.x - l6.tiles[1].tile_rect.right(), TILE_GAP);
        assert_eq!(l6.tiles[2].tile_rect.right(), l6.center_rect.right());
        // Row 1 has tiles 3, 4, 5
        assert_eq!(l6.tiles[3].tile_rect.y - l6.tiles[0].tile_rect.bottom(), TILE_GAP);
        assert_eq!(l6.tiles[5].tile_rect.bottom(), l6.center_rect.bottom());
    }

    #[test]
    fn focus_mode_keeps_background_webviews_non_zero_and_bottom_z() {
        let list = ids(4);
        let layout = compute_layout(
            1400,
            800,
            true,
            true,
            false,
            LayoutMode::Focus,
            &list,
            Some("acc_3"),
        );
        assert_eq!(layout.tiles.len(), 4);

        for (i, tile) in layout.tiles.iter().enumerate() {
            assert_eq!(tile.tile_rect, layout.center_rect);
            assert!(!tile.webview_rect.is_empty());
            assert_eq!(tile.header_rect.h, TILE_HEADER_HEIGHT);
            assert_eq!(tile.webview_rect.w, layout.center_rect.w);
            assert_eq!(tile.webview_rect.h, layout.center_rect.h - TILE_HEADER_HEIGHT);
            assert_eq!(tile.is_top, i == 2);
        }

        // Fallback to first account when focused_account_id is None or missing
        let fallback_none = compute_layout(
            1400,
            800,
            true,
            true,
            false,
            LayoutMode::Focus,
            &list,
            None,
        );
        assert!(fallback_none.tiles[0].is_top);
        assert!(!fallback_none.tiles[1].is_top);

        let fallback_unknown = compute_layout(
            1400,
            800,
            true,
            true,
            false,
            LayoutMode::Focus,
            &list,
            Some("nope"),
        );
        assert!(fallback_unknown.tiles[0].is_top);
        assert_eq!(fallback_unknown.tiles.iter().filter(|t| t.is_top).count(), 1);
    }

    #[test]
    fn columns_mode_distributes_full_height_columns() {
        let layout = compute_layout(
            1200,
            700,
            true,
            false,
            false,
            LayoutMode::Columns,
            &ids(3),
            None,
        );
        assert!(layout.inspector_rect.is_empty());
        assert!(layout.game_panel_rect.is_empty());
        assert_eq!(layout.tiles.len(), 3);
        for (i, tile) in layout.tiles.iter().enumerate() {
            assert!(tile.is_top);
            assert_eq!(tile.tile_rect.y, TOP_BAR_HEIGHT);
            assert_eq!(tile.tile_rect.h, 700 - TOP_BAR_HEIGHT - STATUS_BAR_HEIGHT);
            if i > 0 {
                assert_eq!(tile.tile_rect.x - layout.tiles[i - 1].tile_rect.right(), TILE_GAP);
            }
        }
        assert_eq!(layout.tiles.last().unwrap().tile_rect.right(), layout.center_rect.right());
    }

    #[test]
    fn collapsed_sidebar_and_inspector_expand_center() {
        let layout = compute_layout(1000, 600, false, false, false, LayoutMode::Grid, &ids(1), None);
        assert!(layout.sidebar_rect.is_empty());
        assert!(layout.inspector_rect.is_empty());
        assert!(layout.game_panel_rect.is_empty());
        assert_eq!(
            layout.center_rect,
            Rect::new(0, TOP_BAR_HEIGHT, 1000, 600 - TOP_BAR_HEIGHT - STATUS_BAR_HEIGHT)
        );
        assert_eq!(
            layout.status_bar_rect,
            Rect::new(0, 600 - STATUS_BAR_HEIGHT, 1000, STATUS_BAR_HEIGHT)
        );
    }

    #[test]
    fn right_panel_split_and_single_mode() {
        let cw = 1500;
        let ch = 900;
        let main_h = ch - TOP_BAR_HEIGHT - STATUS_BAR_HEIGHT;

        // Both visible -> stacked 50/50 outside center_rect
        let both = compute_layout(cw, ch, true, true, true, LayoutMode::Grid, &ids(1), None);
        assert_eq!(both.center_rect.right(), both.inspector_rect.x);
        assert_eq!(both.inspector_rect.x, both.game_panel_rect.x);
        assert_eq!(both.inspector_rect.w, INSPECTOR_WIDTH);
        assert_eq!(both.game_panel_rect.w, INSPECTOR_WIDTH);
        assert_eq!(
            both.game_panel_rect.y - both.inspector_rect.bottom(),
            TILE_GAP
        );
        assert_eq!(both.game_panel_rect.bottom(), TOP_BAR_HEIGHT + main_h);

        // Only inspector -> full height
        let only_insp =
            compute_layout(cw, ch, true, true, false, LayoutMode::Grid, &ids(1), None);
        assert_eq!(only_insp.inspector_rect.h, main_h);
        assert!(only_insp.game_panel_rect.is_empty());

        // Only game panel -> full height
        let only_game =
            compute_layout(cw, ch, true, false, true, LayoutMode::Grid, &ids(1), None);
        assert!(only_game.inspector_rect.is_empty());
        assert_eq!(only_game.game_panel_rect.h, main_h);
        assert_eq!(only_game.game_panel_rect.w, INSPECTOR_WIDTH);

        // Neither -> center expands
        let neither =
            compute_layout(cw, ch, true, false, false, LayoutMode::Grid, &ids(1), None);
        assert!(neither.inspector_rect.is_empty());
        assert!(neither.game_panel_rect.is_empty());
        assert_eq!(neither.center_rect.w, cw - SIDEBAR_WIDTH);
    }

    #[test]
    fn zero_or_tiny_window_does_not_underflow() {
        let layout = compute_layout(0, 0, true, true, true, LayoutMode::Grid, &ids(3), None);
        assert!(layout.center_rect.is_empty());
        assert!(layout.tiles.is_empty());
    }
}
