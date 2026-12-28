//! The signs in the middle of the ring. They tell the states apart without colour. Shapes from the design (small.js, `signs`), on a square of 20.

use std::f32::consts::{FRAC_1_SQRT_2, TAU};

use crate::home::now::State;

type Point = (f32, f32);

pub const BOX: f32 = 20.0;
const LINE: f32 = 1.9;
const CUT: f32 = 2.3;

/// How far a point of the square is outside of the sign, and outside of what is cut out of it
pub struct Outside {
    pub sign: f32,
    pub cut: f32,
}

/// None: this state has no sign.
pub fn outside(state: State, at: Point) -> Option<Outside> {
    let whole = |sign: f32| Some(Outside { sign, cut: f32::MAX });
    match state {
        State::Fine | State::Nothing => None,
        State::Changed => whole(far(at, (10.0, 10.0)) - 3.0),
        State::Demo => whole(triangle(at, [(8.0, 6.5), (8.0, 13.5), (13.8, 10.0)]) - 0.8),
        State::Failing => Some(Outside { sign: octagon(at), cut: line(at, &[(10.0, 5.6), (10.0, 10.6)]).min(far(at, (10.0, 14.25))) - CUT / 2.0 }),
        State::Warning => {
            let sign = triangle(at, [(10.0, 3.26), (17.0, 15.65), (3.0, 15.65)]) - 1.75;
            Some(Outside { sign, cut: line(at, &[(10.0, 6.9), (10.0, 11.1)]).min(far(at, (10.0, 14.35))) - CUT / 2.0 })
        }
        State::Unknown => {
            let rim = (far(at, (10.0, 10.0)) - 7.8).abs();
            let hook: Vec<Point> = (0..=8).map(|step| on_circle((10.0, 8.2), 2.3, 0.75 + 0.665 * step as f32 / 8.0)).collect();
            let foot = [hook[8], (10.55, 10.75), (10.15, 11.2), (10.0, 11.9)];
            whole(rim.min(line(at, &hook)).min(line(at, &foot)).min(far(at, (10.0, 14.3))) - LINE / 2.0)
        }
    }
}

fn octagon(at: Point) -> f32 {
    let (x, y) = ((at.0 - 10.0).abs(), (at.1 - 10.0).abs());
    (x.max(y) - 8.5).max((x + y - 11.9) * FRAC_1_SQRT_2)
}

/// Its corners go round with the clock or against it.
fn triangle(at: Point, [a, b, c]: [Point; 3]) -> f32 {
    let side = |from: Point, to: Point| (to.0 - from.0) * (at.1 - from.1) - (to.1 - from.1) * (at.0 - from.0);
    let sides = [side(a, b), side(b, c), side(c, a)];
    let is_inside = sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0);
    let edge = line(at, &[a, b, c, a]);
    if is_inside { -edge } else { edge }
}

fn line(at: Point, points: &[Point]) -> f32 {
    points.array_windows().map(|[from, to]| to_piece(at, *from, *to)).fold(f32::MAX, f32::min)
}

fn to_piece(at: Point, from: Point, to: Point) -> f32 {
    let (along, off) = ((to.0 - from.0, to.1 - from.1), (at.0 - from.0, at.1 - from.1));
    let part = ((off.0 * along.0 + off.1 * along.1) / (along.0 * along.0 + along.1 * along.1)).clamp(0.0, 1.0);
    far(off, (along.0 * part, along.1 * part))
}

fn far(at: Point, from: Point) -> f32 {
    (at.0 - from.0).hypot(at.1 - from.1)
}

/// 0 is the top, and it goes round with the clock.
fn on_circle(middle: Point, radius: f32, turn: f32) -> Point {
    let angle = turn * TAU;
    (middle.0 + radius * angle.sin(), middle.1 - radius * angle.cos())
}
