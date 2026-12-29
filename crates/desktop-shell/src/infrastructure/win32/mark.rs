//! The mark of GitHub, drawn from its outline: no font of Windows has it.
//!
//! The outline is the icon `mark-github` of Octicons, Copyright (c) GitHub Inc., MIT License.
//! The mark belongs to GitHub; it only stands for the link to the page of OKey there.

use windows_sys::Win32::Foundation::{COLORREF, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetPixel, HDC, SetPixelV};

use super::surface::{mix, real};

/// Side of the square the outline lies in.
const SIDE: f32 = 1600.0;
/// Lines looked at in each line of pixels.
const LINES: i32 = 8;

/// The outline, closed.
#[rustfmt::skip]
const OUTLINE: &[(i16, i16)] = &[
    (800, 0), (670, 10), (547, 41), (432, 89), (327, 154), (234, 234),
    (154, 327), (89, 432), (41, 547), (10, 670), (0, 800), (7, 904),
    (26, 1005), (58, 1100), (101, 1190), (154, 1273), (217, 1348), (289, 1415),
    (368, 1473), (454, 1522), (547, 1559), (602, 1521), (602, 1464), (601, 1372),
    (476, 1379), (397, 1356), (353, 1317), (332, 1278), (300, 1220), (250, 1165),
    (214, 1133), (249, 1112), (328, 1144), (372, 1194), (432, 1258), (498, 1280),
    (559, 1276), (605, 1260), (625, 1194), (656, 1153), (589, 1143), (524, 1126),
    (463, 1100), (407, 1063), (360, 1012), (324, 946), (300, 862), (292, 758),
    (302, 676), (330, 604), (374, 543), (363, 504), (359, 430), (382, 331),
    (405, 329), (477, 346), (602, 413), (667, 398), (734, 389), (802, 386),
    (870, 389), (937, 398), (1002, 413), (1127, 346), (1199, 329), (1222, 331),
    (1245, 430), (1241, 504), (1230, 543), (1274, 604), (1302, 676), (1312, 758),
    (1304, 862), (1280, 946), (1243, 1013), (1196, 1063), (1141, 1100), (1079, 1126),
    (1014, 1143), (947, 1153), (985, 1208), (1001, 1301), (1001, 1400), (1000, 1476),
    (1000, 1521), (1012, 1551), (1055, 1559), (1147, 1521), (1234, 1472), (1314, 1413),
    (1386, 1344), (1450, 1267), (1503, 1183), (1545, 1092), (1575, 997), (1594, 899),
    (1600, 800), (1590, 670), (1559, 547), (1511, 432), (1446, 327), (1366, 234),
    (1273, 154), (1168, 89), (1053, 41), (930, 10),
];

/// Where the outline crosses the line at `y`, from the left.
fn crossings(y: f32) -> Vec<f32> {
    let ends = OUTLINE.iter().cycle().skip(1);
    let mut found: Vec<f32> = OUTLINE
        .iter()
        .zip(ends)
        .filter_map(|(from, to)| {
            let [(x0, y0), (x1, y1)] = [from, to].map(|p| (f32::from(p.0), f32::from(p.1)));
            ((y0 <= y) != (y1 <= y)).then(|| x0 + (x1 - x0) * (y - y0) / (y1 - y0))
        })
        .collect();
    found.sort_by(f32::total_cmp);
    found
}

/// Draws the mark in the middle of `rect`, `side` large, over what is there.
pub(super) fn draw_mark(dc: HDC, rect: RECT, side: i32, color: COLORREF) {
    if side <= 0 {
        return;
    }
    let left = i32::midpoint(rect.left, rect.right - side);
    let top = i32::midpoint(rect.top, rect.bottom - side);
    let scale = SIDE / real(side);
    for row in 0..side {
        let lines = (0..LINES).map(|l| (real(row) + (real(l) + 0.5) / real(LINES)) * scale);
        let lines: Vec<Vec<f32>> = lines.map(crossings).collect();
        for column in 0..side {
            let (from, to) = (real(column) * scale, real(column + 1) * scale);
            // How much of the pixel lies between a way in and the next way out.
            let ways = lines.iter().flat_map(|l| l.as_chunks::<2>().0);
            let inside = ways.map(|[start, end]| (end.min(to) - start.max(from)).max(0.0));
            let share = inside.sum::<f32>() / (scale * real(LINES));
            if share > 0.0 {
                let (x, y) = (left + column, top + row);
                // SAFETY: plain values; points outside are ignored.
                unsafe { SetPixelV(dc, x, y, mix(GetPixel(dc, x, y), color, share.min(1.0))) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::win32::paint::fill;
    use crate::infrastructure::win32::test_picture::drawn;

    const WHITE: COLORREF = 0x00FF_FFFF;

    #[test]
    fn the_mark_is_a_dark_disc_with_a_light_cat_at_every_size() {
        for side in [16, 20, 24, 32] {
            let whole = RECT {
                left: 0,
                top: 0,
                right: side + 4,
                bottom: side + 4,
            };
            let picture = drawn(side + 4, side + 4, |dc| {
                fill(dc, whole, WHITE);
                draw_mark(dc, whole, side, 0);
            });
            let at = |x: i32, y: i32| picture.at(2 + x * side / 16, 2 + y * side / 16);
            assert_eq!(picture.at(0, 0), WHITE, "nothing around it");
            assert_eq!(at(0, 0), WHITE, "round");
            assert_eq!(at(1, 8), 0, "the disc, {side}");
            assert_eq!(at(8, 1), 0, "the disc, {side}");
            assert_eq!(at(8, 7), WHITE, "the cat, {side}");
        }
    }

    #[test]
    fn without_room_nothing_is_drawn() {
        let nothing = RECT::default();
        let picture = drawn(4, 4, |dc| {
            for side in [-1, 0] {
                draw_mark(dc, nothing, side, WHITE);
            }
        });
        assert_eq!(picture.at(0, 0), 0);
    }
}
