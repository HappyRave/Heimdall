/// A screen rectangle in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Top-left corner for a `popup` (width, height), tucked into the work-area corner
/// nearest the `tray` icon like Windows' own flyouts, `gap` pixels from both edges.
pub fn place(tray: Area, popup: (i32, i32), work: Area, gap: i32) -> (i32, i32) {
    let (w, h) = popup;
    let right = work.x + work.w;
    let bottom = work.y + work.h;
    let side_taskbar = tray.x >= right || tray.x + tray.w <= work.x;
    let near_right = tray.x + tray.w / 2 >= work.x + work.w / 2;
    let near_top = !side_taskbar && tray.y + tray.h <= work.y;
    let x = if near_right {
        right - w - gap
    } else {
        work.x + gap
    };
    let y = if near_top {
        work.y + gap
    } else {
        bottom - h - gap
    };
    (x, y.max(work.y + gap))
}

/// The popup's height: `want`, cut down to what fits in the `work` area with `gap` above and below.
pub fn fit_height(want: i32, work: Area, gap: i32) -> i32 {
    want.min(work.h - 2 * gap)
}

/// Bottom-right fallback corner inside `work`, used when the tray icon position isn't known yet.
pub fn place_fallback(popup: (i32, i32), work: Area, gap: i32) -> (i32, i32) {
    let (w, h) = popup;
    (
        work.x + work.w - w - gap,
        (work.y + work.h - h - gap).max(work.y + gap),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_height_keeps_the_full_height_when_it_fits() {
        let work = Area { h: 1032, ..SCREEN };
        assert_eq!(fit_height(580, work, GAP), 580);
    }

    #[test]
    fn fit_height_shrinks_to_a_small_work_area() {
        let work = Area { h: 566, ..SCREEN };
        assert_eq!(fit_height(580, work, GAP), 566 - 24);
    }

    const SCREEN: Area = Area {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    const POPUP: (i32, i32) = (340, 500);
    const GAP: i32 = 12;

    #[test]
    fn bottom_taskbar_sits_above_it_and_stays_on_screen() {
        let work = Area { h: 1032, ..SCREEN };
        let tray = Area {
            x: 1800,
            y: 1040,
            w: 24,
            h: 24,
        };
        assert_eq!(
            place(tray, POPUP, work, GAP),
            (1920 - 340 - 12, 1032 - 500 - 12)
        );
    }

    #[test]
    fn anchors_to_the_corner_not_the_icon() {
        let work = Area { h: 1032, ..SCREEN };
        let mid_right = Area {
            x: 1000,
            y: 1040,
            w: 24,
            h: 24,
        };
        assert_eq!(place(mid_right, POPUP, work, GAP).0, 1920 - 340 - 12);
        let left_half = Area {
            x: 300,
            ..mid_right
        };
        assert_eq!(place(left_half, POPUP, work, GAP).0, 12);
    }

    #[test]
    fn top_taskbar_hangs_below_it() {
        let work = Area {
            y: 48,
            h: 1032,
            ..SCREEN
        };
        let tray = Area {
            x: 1800,
            y: 12,
            w: 24,
            h: 24,
        };
        assert_eq!(place(tray, POPUP, work, GAP).1, 48 + 12);
    }

    #[test]
    fn side_taskbars() {
        let right_work = Area { w: 1872, ..SCREEN };
        let tray = Area {
            x: 1884,
            y: 900,
            w: 24,
            h: 24,
        };
        assert_eq!(
            place(tray, POPUP, right_work, GAP),
            (1872 - 340 - 12, 1080 - 500 - 12)
        );
        let left_work = Area {
            x: 48,
            w: 1872,
            ..SCREEN
        };
        let tray = Area {
            x: 12,
            y: 300,
            w: 24,
            h: 24,
        };
        assert_eq!(
            place(tray, POPUP, left_work, GAP),
            (48 + 12, 1080 - 500 - 12)
        );
    }

    #[test]
    fn second_monitor_with_offset_origin() {
        let work = Area {
            x: 1920,
            y: -200,
            w: 2560,
            h: 1392,
        };
        let tray = Area {
            x: 4400,
            y: 1200,
            w: 24,
            h: 24,
        };
        assert_eq!(
            place(tray, POPUP, work, GAP),
            (1920 + 2560 - 340 - 12, -200 + 1392 - 500 - 12)
        );
    }

    #[test]
    fn popup_taller_than_the_work_area_keeps_its_top_visible() {
        let work = Area { h: 400, ..SCREEN };
        let tray = Area {
            x: 1000,
            y: 1040,
            w: 24,
            h: 24,
        };
        assert_eq!(place(tray, POPUP, work, GAP).1, 12);
    }

    #[test]
    fn fallback_places_in_bottom_right_and_clamps_tall_popup() {
        let work = Area { h: 1032, ..SCREEN };
        assert_eq!(
            place_fallback(POPUP, work, GAP),
            (1920 - 340 - 12, 1032 - 500 - 12)
        );
        let short = Area { h: 400, ..SCREEN };
        assert_eq!(place_fallback(POPUP, short, GAP).1, 12);
    }
}
