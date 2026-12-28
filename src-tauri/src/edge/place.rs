//! Where the small window stands. Only rectangles go in and out; all of them in pixels of the screen.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    pub name: String,
    /// All of it
    pub whole: Area,
    /// Without the taskbar
    pub free: Area,
    pub scale: f32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

/// Where the person put it: how far along which side of which screen. So it stays in place when the taskbar, the scale or the resolution changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    /// None: the main screen
    pub screen: Option<String>,
    pub side: Side,
    /// 0 is the left or upper end, 1 the right or lower one
    pub along: f32,
}

/// Bottom right, above the taskbar
impl Default for Spot {
    fn default() -> Self {
        Self { screen: None, side: Side::Right, along: 1.0 }
    }
}

/// Sizes and distances at 100 %
#[derive(Debug, Clone, Copy)]
pub struct Measures {
    /// The smallest size is a square. Every larger size grows out of the place where it stands.
    pub point: f32,
    pub gap: f32,
}

impl Area {
    pub fn width(self) -> i32 {
        self.right - self.left
    }

    pub fn height(self) -> i32 {
        self.bottom - self.top
    }

    fn middle(self) -> (i32, i32) {
        (self.left + self.width() / 2, self.top + self.height() / 2)
    }

    fn shrunk(self, by: i32) -> Self {
        Self { left: self.left + by, top: self.top + by, right: self.right - by, bottom: self.bottom - by }
    }

    /// How far a point is from it. 0 inside.
    fn distance(self, (x, y): (i32, i32)) -> i64 {
        let off = |at: i32, from: i32, to: i32| i64::from((from - at).max(at - to + 1).max(0));
        off(x, self.left, self.right).pow(2) + off(y, self.top, self.bottom).pow(2)
    }

    fn covers(self, other: Self) -> bool {
        self.left <= other.left && self.top <= other.top && self.right >= other.right && self.bottom >= other.bottom
    }
}

pub fn px(size: f32, scale: f32) -> i32 {
    #[expect(clippy::cast_possible_truncation, reason = "sizes on a screen are far below the limit")]
    let whole = (size * scale).round() as i32;
    whole
}

/// The screen of the spot. If it was taken away, the main one, until it is back.
pub fn screen_of<'a>(spot: &Spot, screens: &'a [Screen]) -> Option<&'a Screen> {
    let named = spot.screen.as_ref().and_then(|name| screens.iter().find(|one| one.name == *name));
    named.or_else(|| screens.iter().find(|one| one.is_primary)).or_else(|| screens.first())
}

/// The rectangle of a size (width and height at 100 %) at this spot. It lies inside the free part of the screen as far as there is room.
pub fn place(spot: &Spot, screen: &Screen, size: (f32, f32), measures: Measures) -> Area {
    let point = point_at(spot, screen, measures);
    let (width, height) = (px(size.0, screen.scale), px(size.1, screen.scale));
    let (middle, own) = (screen.free.middle(), point.middle());
    // It grows towards the middle of the screen and keeps the corner that is farthest from it.
    let left = if own.0 >= middle.0 { point.right - width } else { point.left };
    let top = if own.1 >= middle.1 { point.bottom - height } else { point.top };
    let room = screen.free.shrunk(px(measures.gap, screen.scale));
    let (left, top) = (fit(left, width, room.left, room.right), fit(top, height, room.top, room.bottom));
    Area { left, top, right: left + width, bottom: top + height }
}

/// The point under a mouse that holds it, as large as the screen there asks for
pub fn held_at((x, y): (i32, i32), screens: &[Screen], measures: Measures) -> Option<(Area, &Screen)> {
    let screen = screens.iter().min_by_key(|one| one.whole.distance((x, y)))?;
    let size = px(measures.point, screen.scale);
    let (left, top) = (x - size / 2, y - size / 2);
    Some((Area { left, top, right: left + size, bottom: top + size }, screen))
}

/// The spot next to where it was let go: always at a side of the screen, so that it never covers the middle of somebody's work.
pub fn spot_at(point: Area, screens: &[Screen], measures: Measures) -> Option<Spot> {
    let (x, y) = point.middle();
    let screen = screens.iter().min_by_key(|one| one.whole.distance((x, y)))?;
    let free = screen.free;
    let sides = [(Side::Right, free.right - x), (Side::Bottom, free.bottom - y), (Side::Left, x - free.left), (Side::Top, y - free.top)];
    let (side, _) = sides.into_iter().min_by_key(|(_, distance)| *distance)?;
    let room = room_of(screen, measures);
    let along = match side {
        Side::Left | Side::Right => share(point.top, room.top, room.bottom),
        Side::Top | Side::Bottom => share(point.left, room.left, room.right),
    };
    Some(Spot { screen: (!screen.is_primary).then(|| screen.name.clone()), side, along })
}

/// The window in front, as Windows describes it
#[derive(Debug, Clone, Copy)]
pub struct Front {
    pub area: Area,
    pub is_ours: bool,
    pub is_desktop: bool,
    pub is_maximized: bool,
    pub has_title: bool,
}

/// A film, a game or a talk fills the screen on which the small window stands. A maximized window does so too when the taskbar hides itself, but
/// it has a title.
pub fn is_full(front: &Front, screen: &Screen) -> bool {
    front.area.covers(screen.whole) && !front.is_ours && !front.is_desktop && !(front.is_maximized && front.has_title)
}

/// Where the upper left corner of the point may be
fn room_of(screen: &Screen, measures: Measures) -> Area {
    let (gap, point) = (px(measures.gap, screen.scale), px(measures.point, screen.scale));
    let free = screen.free.shrunk(gap);
    Area { right: (free.right - point).max(free.left), bottom: (free.bottom - point).max(free.top), ..free }
}

fn point_at(spot: &Spot, screen: &Screen, measures: Measures) -> Area {
    let (room, point) = (room_of(screen, measures), px(measures.point, screen.scale));
    let along = if spot.along.is_finite() { spot.along.clamp(0.0, 1.0) } else { 1.0 };
    let on = |from: i32, to: i32| from + px(along, (to - from) as f32);
    let (left, top) = match spot.side {
        Side::Left => (room.left, on(room.top, room.bottom)),
        Side::Right => (room.right, on(room.top, room.bottom)),
        Side::Top => (on(room.left, room.right), room.top),
        Side::Bottom => (on(room.left, room.right), room.bottom),
    };
    Area { left, top, right: left + point, bottom: top + point }
}

fn share(at: i32, from: i32, to: i32) -> f32 {
    if to <= from { 1.0 } else { ((at - from) as f32 / (to - from) as f32).clamp(0.0, 1.0) }
}

/// If it is larger than the room, its beginning can be seen.
fn fit(at: i32, size: i32, from: i32, to: i32) -> i32 {
    at.min(to - size).max(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEASURES: Measures = Measures { point: 64.0, gap: 16.0 };
    const POINT: (f32, f32) = (64.0, 64.0);
    const LINE: (f32, f32) = (300.0, 64.0);

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    /// 1920 x 1080 with a taskbar at the bottom
    fn main_screen(scale: f32) -> Screen {
        let bar = px(48.0, scale);
        Screen { name: "one".to_owned(), whole: area(0, 0, 1920, 1080), free: area(0, 0, 1920, 1080 - bar), scale, is_primary: true }
    }

    /// Left of the main one, larger, at another scale
    fn second_screen() -> Screen {
        Screen { name: "two".to_owned(), whole: area(-2560, 0, 0, 1440), free: area(-2560, 0, 0, 1380), scale: 1.25, is_primary: false }
    }

    #[test]
    fn stands_at_the_bottom_right_above_the_taskbar_at_every_scale() {
        for (scale, wanted) in [
            (1.0, area(1840, 952, 1904, 1016)),
            (1.25, area(1820, 920, 1900, 1000)),
            (1.5, area(1800, 888, 1896, 984)),
            (1.75, area(1780, 856, 1892, 968)),
            (2.0, area(1760, 824, 1888, 952)),
        ] {
            assert_eq!(place(&Spot::default(), &main_screen(scale), POINT, MEASURES), wanted, "{scale}");
        }
    }

    #[test]
    fn follows_a_taskbar_at_every_side() {
        for free in [area(48, 0, 1920, 1080), area(0, 48, 1920, 1080), area(0, 0, 1872, 1080), area(0, 0, 1920, 1080)] {
            let placed = place(&Spot::default(), &Screen { free, ..main_screen(1.0) }, POINT, MEASURES);
            assert_eq!((placed.right, placed.bottom), (free.right - 16, free.bottom - 16));
        }
    }

    /// The point never moves when it becomes the line: the line grows out of it.
    #[test]
    fn a_larger_size_grows_out_of_the_point_towards_the_middle() {
        for (side, along, keeps) in [
            (Side::Right, 1.0, "right bottom"),
            (Side::Right, 0.0, "right top"),
            (Side::Left, 1.0, "left bottom"),
            (Side::Left, 0.1, "left top"),
            (Side::Bottom, 0.7, "right bottom"),
            (Side::Top, 0.3, "left top"),
        ] {
            let (spot, screen) = (Spot { screen: None, side, along }, main_screen(1.5));
            let (point, line) = (place(&spot, &screen, POINT, MEASURES), place(&spot, &screen, (372.0, 232.0), MEASURES));
            let is_right = keeps.contains("right");
            assert_eq!(if is_right { point.right - line.right } else { point.left - line.left }, 0, "{keeps}");
            assert_eq!(if keeps.contains("bottom") { point.bottom - line.bottom } else { point.top - line.top }, 0, "{keeps}");
        }
    }

    #[test]
    fn never_leaves_the_free_part_of_the_screen() {
        for step in 0..=20 {
            for side in [Side::Left, Side::Top, Side::Right, Side::Bottom] {
                for (screen, size) in [main_screen(1.0), main_screen(2.0), second_screen()].iter().flat_map(|one| [(one, POINT), (one, LINE)]) {
                    let placed = place(&Spot { screen: None, side, along: step as f32 / 20.0 }, screen, size, MEASURES);
                    assert!(screen.free.shrunk(px(16.0, screen.scale)).covers(placed), "{side:?} {step} {placed:?}");
                }
            }
        }
    }

    #[test]
    fn where_it_is_let_go_it_stays() {
        let screens = [main_screen(1.0), second_screen()];
        for (dropped, side, screen) in [
            (area(1700, 300, 1764, 364), Side::Right, None),
            (area(20, 500, 84, 564), Side::Left, None),
            (area(900, 940, 964, 1004), Side::Bottom, None),
            (area(900, 30, 964, 94), Side::Top, None),
            (area(-2500, 700, -2420, 780), Side::Left, Some("two".to_owned())),
        ] {
            let spot = spot_at(dropped, &screens, MEASURES).unwrap();
            assert_eq!((spot.side, &spot.screen), (side, &screen));
            let home = screen_of(&spot, &screens).unwrap();
            let placed = place(&spot, home, POINT, MEASURES);
            let slid = if matches!(side, Side::Left | Side::Right) { placed.top - dropped.top } else { placed.left - dropped.left };
            assert!(slid.abs() <= 1, "it slides to the side and not along it: {slid}");
            assert_eq!(spot_at(placed, &screens, MEASURES).unwrap().side, side);
        }
    }

    #[test]
    fn a_drop_outside_of_every_screen_counts_for_the_nearest_one() {
        let screens = [main_screen(1.0), second_screen()];
        assert_eq!(spot_at(area(5000, 5000, 5064, 5064), &screens, MEASURES).unwrap().screen, None);
        assert_eq!(spot_at(area(0, 0, 64, 64), &[], MEASURES), None);
    }

    #[test]
    fn goes_to_the_main_screen_while_its_own_is_away_and_comes_back() {
        let spot = Spot { screen: Some("two".to_owned()), side: Side::Left, along: 0.5 };
        let (one, two) = (main_screen(1.0), second_screen());
        assert_eq!(screen_of(&spot, &[one.clone(), two.clone()]), Some(&two));
        assert_eq!(screen_of(&spot, std::slice::from_ref(&one)), Some(&one));
        assert_eq!(screen_of(&spot, &[]), None);
    }

    #[test]
    fn a_stored_spot_that_makes_no_sense_still_gives_a_place() {
        for along in [f32::NAN, -5.0, 7.0, f32::INFINITY] {
            let placed = place(&Spot { along, ..Spot::default() }, &main_screen(1.0), POINT, MEASURES);
            assert!(main_screen(1.0).free.covers(placed), "{along}");
        }
    }

    #[test]
    fn steps_aside_for_a_film_and_not_for_a_maximized_window() {
        let screen = main_screen(1.0);
        let film = Front { area: screen.whole, is_ours: false, is_desktop: false, is_maximized: false, has_title: false };
        assert!(is_full(&film, &screen));
        assert!(is_full(&Front { is_maximized: true, ..film }, &screen), "some players maximize a window without a title");
        assert!(!is_full(&Front { area: area(-8, -8, 1928, 1088), is_maximized: true, has_title: true, ..film }, &screen), "the taskbar hides itself");
        assert!(!is_full(&Front { is_ours: true, ..film }, &screen));
        assert!(!is_full(&Front { is_desktop: true, ..film }, &screen));
        assert!(!is_full(&Front { area: screen.free, ..film }, &screen));
        assert!(!is_full(&film, &second_screen()), "the film runs on the other screen");
    }
}
