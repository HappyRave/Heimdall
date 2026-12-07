use crate::settings::TrayIcon;
use std::f32::consts::TAU;

/// What the tray ring is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingState {
    Normal,
    Charging,
    Low,
    Offline,
}

/// Ring colours for one taskbar theme, as straight RGBA.
pub struct Palette {
    pub track: [u8; 4],
    pub normal: [u8; 4],
    pub charging: [u8; 4],
    pub low: [u8; 4],
    pub offline: [u8; 4],
}

pub const DARK_TASKBAR: Palette = Palette {
    track: [255, 255, 255, 56],
    normal: [242, 240, 234, 255],
    charging: [214, 161, 75, 255],
    low: [255, 79, 69, 255],
    offline: [138, 138, 138, 255],
};

pub const LIGHT_TASKBAR: Palette = Palette {
    track: [0, 0, 0, 41],
    normal: [27, 28, 31, 255],
    charging: [185, 130, 42, 255],
    low: [216, 53, 43, 255],
    offline: [154, 154, 154, 255],
};

// Geometry in the 16-unit design space of the lab mock-up.
const DESIGN: f32 = 16.0;
const CENTER: f32 = 8.0;
const RADIUS: f32 = 6.0;
const HALF_STROKE: f32 = 1.0;
const DASH: f32 = 2.0;
const BOLT: [(f32, f32); 6] = [
    (8.7, 4.6),
    (6.0, 8.7),
    (8.0, 8.7),
    (7.4, 11.5),
    (10.0, 7.4),
    (8.0, 7.4),
];
// 4-point star from Heimdall's app icon (design/icon.svg), sized for the ring interior.
const STAR: [(f32, f32); 8] = [
    (8.0, 4.2),
    (8.95, 7.05),
    (11.8, 8.0),
    (8.95, 8.95),
    (8.0, 11.8),
    (7.05, 8.95),
    (4.2, 8.0),
    (7.05, 7.05),
];
const STAR_DOT_R: f32 = 0.65;
// Polestar dual-chevron emblem (upper-right and 180°-mirrored lower-left halves).
const POLESTAR_TR: [(f32, f32); 6] = [
    (8.50, 1.00),
    (8.24, 1.35),
    (8.24, 7.76),
    (14.65, 7.76),
    (15.00, 7.50),
    (9.55, 6.45),
];
const POLESTAR_BL: [(f32, f32); 6] = [
    (7.50, 15.00),
    (7.76, 14.65),
    (7.76, 8.24),
    (1.35, 8.24),
    (1.00, 8.50),
    (6.45, 9.55),
];
const SAMPLES: u32 = 4;

/// Renders the tray icon as a `size`×`size` straight-alpha RGBA buffer.
pub fn render(
    size: u32,
    soc: Option<u8>,
    state: RingState,
    style: TrayIcon,
    palette: &Palette,
) -> Vec<u8> {
    let fill = f32::from(soc.unwrap_or(0).min(100)) / 100.0;
    let arc_color = match state {
        RingState::Normal => palette.normal,
        RingState::Charging => palette.charging,
        RingState::Low => palette.low,
        RingState::Offline => palette.offline,
    };
    let scale = DESIGN / size as f32;
    let step = 1.0 / SAMPLES as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);

    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = (px as f32 + (sx as f32 + 0.5) * step) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) * step) * scale;
                    if let Some(c) = sample(x, y, fill, state, style, arc_color, palette) {
                        let a = f32::from(c[3]) / 255.0;
                        for i in 0..3 {
                            acc[i] += f32::from(c[i]) * a;
                        }
                        acc[3] += a;
                    }
                }
            }
            let n = (SAMPLES * SAMPLES) as f32;
            let alpha = acc[3] / n;
            if alpha == 0.0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                for c in &acc[..3] {
                    out.push((c / acc[3]).round() as u8);
                }
                out.push((alpha * 255.0).round() as u8);
            }
        }
    }
    out
}

fn sample(
    x: f32,
    y: f32,
    fill: f32,
    state: RingState,
    style: TrayIcon,
    arc: [u8; 4],
    palette: &Palette,
) -> Option<[u8; 4]> {
    let (dx, dy) = (x - CENTER, y - CENTER);
    match style {
        TrayIcon::Polestar => {
            return (in_polygon(x, y, &POLESTAR_TR) || in_polygon(x, y, &POLESTAR_BL))
                .then_some(palette.normal);
        }
        TrayIcon::Ring => {
            if state == RingState::Charging && in_polygon(x, y, &BOLT) {
                return Some(palette.charging);
            }
        }
        TrayIcon::Heimdall => {
            if dx * dx + dy * dy <= STAR_DOT_R * STAR_DOT_R {
                return Some(match state {
                    RingState::Offline => palette.offline,
                    RingState::Low => palette.low,
                    RingState::Normal | RingState::Charging => palette.charging,
                });
            }
            if in_polygon(x, y, &STAR) {
                return Some(if state == RingState::Offline {
                    palette.offline
                } else {
                    palette.normal
                });
            }
        }
    }
    if ((dx * dx + dy * dy).sqrt() - RADIUS).abs() > HALF_STROKE {
        return None;
    }
    // Angle clockwise from 12 o'clock, as a fraction of a full turn.
    let turn = dx.atan2(-dy).rem_euclid(TAU) / TAU;
    let lit = if state == RingState::Offline {
        ((turn * TAU * RADIUS / DASH) as u32).is_multiple_of(2)
    } else {
        turn < fill
    };
    Some(if lit { arc } else { palette.track })
}

fn in_polygon(x: f32, y: f32, points: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let (xi, yi) = points[i];
        let (xj, yj) = points[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: u32 = 32;

    fn pixel(buf: &[u8], x: u32, y: u32) -> [u8; 4] {
        let i = ((y * SIZE + x) * 4) as usize;
        buf[i..i + 4].try_into().unwrap()
    }

    // Design point -> pixel in a 32 px icon.
    fn at(buf: &[u8], x: f32, y: f32) -> [u8; 4] {
        pixel(buf, (x * 2.0) as u32, (y * 2.0) as u32)
    }

    #[test]
    fn buffer_has_one_rgba_pixel_per_point() {
        assert_eq!(
            render(
                SIZE,
                Some(50),
                RingState::Normal,
                TrayIcon::Ring,
                &DARK_TASKBAR
            )
            .len(),
            (SIZE * SIZE * 4) as usize
        );
    }

    #[test]
    fn arc_fills_clockwise_from_the_top() {
        let buf = render(
            SIZE,
            Some(50),
            RingState::Normal,
            TrayIcon::Ring,
            &DARK_TASKBAR,
        );
        assert_eq!(
            at(&buf, 8.4, 2.0),
            DARK_TASKBAR.normal,
            "top, just right of 12 o'clock, is lit"
        );
        assert_eq!(
            at(&buf, 14.0, 8.2),
            DARK_TASKBAR.normal,
            "3 o'clock is lit at 50%"
        );
        assert_eq!(
            at(&buf, 2.0, 8.2),
            DARK_TASKBAR.track,
            "9 o'clock is track at 50%"
        );
    }

    #[test]
    fn full_battery_lights_the_whole_ring() {
        let buf = render(
            SIZE,
            Some(100),
            RingState::Normal,
            TrayIcon::Ring,
            &LIGHT_TASKBAR,
        );
        assert_eq!(at(&buf, 2.0, 8.2), LIGHT_TASKBAR.normal);
    }

    #[test]
    fn centre_is_empty_unless_charging() {
        let idle = render(
            SIZE,
            Some(50),
            RingState::Normal,
            TrayIcon::Ring,
            &DARK_TASKBAR,
        );
        assert_eq!(at(&idle, 8.0, 8.0)[3], 0);
        let charging = render(
            SIZE,
            Some(50),
            RingState::Charging,
            TrayIcon::Ring,
            &DARK_TASKBAR,
        );
        assert_eq!(at(&charging, 8.0, 8.0), DARK_TASKBAR.charging);
        assert_eq!(at(&charging, 14.0, 8.2), DARK_TASKBAR.charging);
    }

    #[test]
    fn low_battery_uses_the_low_colour() {
        let buf = render(
            SIZE,
            Some(10),
            RingState::Low,
            TrayIcon::Ring,
            &DARK_TASKBAR,
        );
        assert_eq!(at(&buf, 8.4, 2.0), DARK_TASKBAR.low);
    }

    #[test]
    fn offline_ring_is_dashed() {
        let buf = render(
            SIZE,
            None,
            RingState::Offline,
            TrayIcon::Ring,
            &DARK_TASKBAR,
        );
        let ring: Vec<[u8; 4]> = (0..64)
            .map(|i| {
                let a = i as f32 / 64.0 * TAU;
                at(&buf, CENTER + RADIUS * a.sin(), CENTER - RADIUS * a.cos())
            })
            .collect();
        assert!(ring.contains(&DARK_TASKBAR.offline));
        assert!(ring.contains(&DARK_TASKBAR.track));
    }

    #[test]
    fn heimdall_draws_star_gold_dot_and_adaptive_arc() {
        let buf = render(
            SIZE,
            Some(50),
            RingState::Normal,
            TrayIcon::Heimdall,
            &DARK_TASKBAR,
        );
        assert_eq!(at(&buf, 8.0, 8.0), DARK_TASKBAR.charging);
        assert_eq!(at(&buf, 7.5, 6.5), DARK_TASKBAR.normal);
        assert_eq!(at(&buf, 14.0, 8.2), DARK_TASKBAR.normal);
        assert_eq!(at(&buf, 2.0, 8.2), DARK_TASKBAR.track);

        let offline = render(
            SIZE,
            None,
            RingState::Offline,
            TrayIcon::Heimdall,
            &DARK_TASKBAR,
        );
        assert_eq!(at(&offline, 8.0, 8.0), DARK_TASKBAR.offline);
        assert_eq!(at(&offline, 7.5, 6.5), DARK_TASKBAR.offline);
    }

    #[test]
    fn polestar_draws_two_plain_chevrons_with_center_gap() {
        let charging = render(
            SIZE,
            Some(10),
            RingState::Charging,
            TrayIcon::Polestar,
            &DARK_TASKBAR,
        );
        assert_eq!(at(&charging, 8.0, 8.0)[3], 0);
        assert_eq!(at(&charging, 9.0, 6.9), DARK_TASKBAR.normal);
        assert_eq!(at(&charging, 7.0, 9.1), DARK_TASKBAR.normal);

        let light = render(
            SIZE,
            Some(80),
            RingState::Low,
            TrayIcon::Polestar,
            &LIGHT_TASKBAR,
        );
        assert_eq!(at(&light, 9.0, 6.9), LIGHT_TASKBAR.normal);
        assert_eq!(at(&light, 7.0, 9.1), LIGHT_TASKBAR.normal);
    }

    #[test]
    fn polygon_test_for_the_bolt() {
        assert!(in_polygon(8.0, 8.0, &BOLT));
        assert!(!in_polygon(2.0, 2.0, &BOLT));
    }
}
