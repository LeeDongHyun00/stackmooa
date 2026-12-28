//! Every colour, size and distance of the small window. Taken from `drafts/beside`; the final ones replace them here and nowhere else.
//! Sizes are those at 100 %.

use super::place::Measures;
use crate::home::now::State;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color(pub u8, pub u8, pub u8, pub f32);

const fn solid(hex: u32) -> Color {
    let [_, red, green, blue] = hex.to_be_bytes();
    Color(red, green, blue, 1.0)
}

/// The plate of the point and the height of the line
pub const POINT: f32 = 52.0;
/// The picture is larger than the plate, so that its edge has room.
pub const MARGIN: f32 = 2.0;
pub const MEASURES: Measures = Measures { point: POINT + 2.0 * MARGIN, gap: 14.0 };

/// Middle of the band of the ring, and how thick it is
pub const RING: f32 = 15.0;
pub const BAND: f32 = 5.5;
/// How far what fails stands out of the ring
pub const LIFT: f32 = 2.75;
/// The part of the ring that fails, in turns
pub const BROKEN: f32 = 0.2;
pub const HOLLOW: f32 = 1.25;
pub const DOTS: usize = 24;
pub const DOT: f32 = 1.25;
pub const HAND: f32 = 2.4;
pub const EDGE: f32 = 1.0;

pub const LETTERS: f32 = 16.0;
pub const LINE_HEIGHT: f32 = 20.0;
pub const SIGN: f32 = 19.0;
/// The sentence of the line may take two rows of this width.
pub const SENTENCE: f32 = 340.0;
/// Beside the sentence, at the end without the ring and at the end with it
pub const PAD: f32 = 22.0;
pub const BESIDE_RING: f32 = 12.0;

/// How long a size takes to grow
pub const GROW_MS: u64 = 240;
/// One jump of the hand, in turns
pub const JUMP: f32 = 1.0 / 36.0;

#[derive(Debug, Clone, Copy)]
pub struct Paints {
    pub body: Color,
    pub edge: Color,
    pub ink: Color,
    pub ring: Color,
    pub mark: Color,
}

/// The ground shows from afar how serious it is. A sign in the ring says the same without colour.
pub fn paints(state: State, is_dark: bool) -> Paints {
    let (ink, edge) = if is_dark { (solid(0xEE_F2F2), Color(255, 255, 255, 0.16)) } else { (solid(0x12_1719), Color(18, 23, 25, 0.12)) };
    let (body, ring, mark) = match (state, is_dark) {
        (State::Fine, false) => (0xFD_FDFD, 0x00_7D77, 0x00_7D77),
        (State::Fine, true) => (0x17_1B1D, 0x6B_E3D8, 0x6B_E3D8),
        (State::Changed, false) => (0xFD_FDFD, 0x35_ACA5, 0x12_1719),
        (State::Changed, true) => (0x17_1B1D, 0x2E_A69D, 0xEE_F2F2),
        (State::Warning, false) => (0xFB_F0D8, 0xB8_6E00, 0x8A_4F00),
        (State::Warning, true) => (0x3A_2C12, 0xF7_BE58, 0xF7_BE58),
        (State::Failing, false) => (0xFC_EBE7, 0x00_7D77, 0xB9_2E14),
        (State::Failing, true) => (0x3B_211C, 0x6B_E3D8, 0xFF_947D),
        (State::Unknown, false) => (0xEC_EDEE, 0x72_7D81, 0x53_5D61),
        (State::Unknown, true) => (0x26_2A2C, 0x98_A4A8, 0xA5_B0B3),
        (State::Nothing | State::Demo, false) => (0xFD_FDFD, 0x72_7D81, 0x53_5D61),
        (State::Nothing | State::Demo, true) => (0x17_1B1D, 0x98_A4A8, 0xA5_B0B3),
    };
    Paints { body: solid(body), edge, ink, ring: solid(ring), mark: solid(mark) }
}

/// What failed
pub fn bad(is_dark: bool) -> Color {
    solid(if is_dark { 0xFF_6F52 } else { 0xDD_3F22 })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(color: Color) -> f64 {
        let part = |value: u8| {
            let value = f64::from(value) / 255.0;
            if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(color.0) + 0.7152 * part(color.1) + 0.0722 * part(color.2)
    }

    fn contrast(one: Color, other: Color) -> f64 {
        let (one, other) = (light(one), light(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    #[test]
    fn words_and_signs_can_be_read_and_the_ring_can_be_seen_in_every_state() {
        for state in [State::Fine, State::Changed, State::Warning, State::Failing, State::Unknown, State::Nothing, State::Demo] {
            for is_dark in [false, true] {
                let paints = paints(state, is_dark);
                assert!(contrast(paints.ink, paints.body) >= 7.0, "{state:?} ink");
                assert!(contrast(paints.mark, paints.body) >= 4.5, "{state:?} sign");
                assert!(contrast(bad(is_dark), paints.body) >= 3.0, "{state:?} failure");
                // The paler ring of a change has a dark dot in it.
                assert!(contrast(paints.ring, paints.body) >= if state == State::Changed { 2.5 } else { 3.0 }, "{state:?} ring");
            }
        }
    }
}
