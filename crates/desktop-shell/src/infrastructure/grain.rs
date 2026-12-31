//! The grain of a pencil: noise that depends on nothing but the place, so the same thing drawn
//! again looks the same and no picture has to be kept.
//!
//! AI-DLC: unit=desktop-shell story=US-desktop-shell-ui-style

/// A number from 0 to 1 for a point with whole coordinates.
#[allow(
    clippy::cast_precision_loss,
    reason = "sixteen bits, which a float holds exactly"
)]
pub(super) fn speck(x: i32, y: i32, seed: u32) -> f32 {
    let mixed = x
        .cast_unsigned()
        .wrapping_mul(0x1656_67B1)
        .wrapping_add(y.cast_unsigned().wrapping_mul(0x27D4_EB2F))
        .wrapping_add(seed.wrapping_mul(0x4BF1_9F61));
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(0x4BF1_9F61);
    ((mixed ^ (mixed >> 16)) & 0xFFFF) as f32 / 65_535.0
}

/// The same for any point; it changes smoothly from one whole point to the next.
#[allow(clippy::cast_possible_truncation, reason = "places on a screen")]
pub(super) fn grain(x: f32, y: f32, seed: u32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let smooth = |v: f32| v * v * (3.0 - 2.0 * v);
    let (across, down) = (smooth(x - left), smooth(y - top));
    let (left, top) = (left as i32, top as i32);
    let row = |y: i32| {
        let (a, b) = (speck(left, y, seed), speck(left + 1, y, seed));
        a + (b - a) * across
    };
    let (upper, lower) = (row(top), row(top + 1));
    upper + (lower - upper) * down
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_the_same_every_time_and_covers_the_whole_range() {
        let all: Vec<f32> = (0_u8..200)
            .map(|i| grain(f32::from(i) * 0.7, f32::from(i) * 0.3, 4))
            .collect();
        assert!(all.iter().all(|v| (0.0..=1.0).contains(v)));
        assert!(all.iter().any(|v| *v < 0.25) && all.iter().any(|v| *v > 0.75));
        assert!((grain(3.4, -8.1, 9) - grain(3.4, -8.1, 9)).abs() < f32::EPSILON);
        assert!((grain(3.4, 8.1, 9) - grain(3.4, 8.1, 10)).abs() > 0.001);
    }

    #[test]
    fn it_has_no_steps_between_points() {
        for i in -40_i16..40 {
            let x = f32::from(i) * 0.25;
            assert!((grain(x, 1.5, 1) - grain(x + 0.01, 1.5, 1)).abs() < 0.05);
        }
    }
}
