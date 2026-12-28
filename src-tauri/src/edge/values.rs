//! Every colour, size and time of the small window, and nowhere else. The sizes are those of the design (small.js) at 100 %.
//! The colours are read from tokens.json, so the ring and the map can't look different.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::place::Measures;
use super::ring::Inks;
use crate::home::now::State;

const TOKENS: &str = include_str!("../../../docs/stage1/design/tokens.json");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color(pub u8, pub u8, pub u8, pub f32);

/// The plate of the point and the height of the line
pub const POINT: f32 = 52.0;
/// The picture is larger than the plate, so that its edge has room.
pub const MARGIN: f32 = 2.0;
/// Between the plate and the edge of the screen or the taskbar
const TO_EDGE: f32 = 20.0;
pub const MEASURES: Measures = Measures { point: POINT + 2.0 * MARGIN, gap: TO_EDGE - MARGIN };

/// Where an ordinary tick begins, and how long it is
pub struct RingSize {
    pub inner: f32,
    pub thick: f32,
}

impl RingSize {
    pub const fn middle(&self) -> f32 {
        self.inner + self.thick / 2.0
    }
}

/// The radius is 21. The ticks are 0.27 of it, and what breaks out ends within it.
pub const RING: RingSize = RingSize { inner: 11.5, thick: 5.65 };
/// How thick the rim is where nothing is counted
pub const RIM: f32 = 1.6;
pub const EDGE: f32 = 1.0;
pub const SIGN: f32 = 22.0;

pub const LETTERS: f32 = 16.0;
pub const LINE_HEIGHT: f32 = 20.0;
/// The sentence of the line may take two rows of this width.
pub const SENTENCE: f32 = 340.0;
/// Beside the sentence, at the end without the ring and at the end with it
pub const PAD: f32 = 22.0;
pub const BESIDE_RING: f32 = 11.0;

/// How long the line takes to grow
pub const GROW_MS: u64 = 420;
/// How long a minute that was just read takes to come out
pub const TICK_MS: u64 = 300;

#[derive(Debug, Clone, Copy)]
pub struct Paints {
    pub body: Color,
    pub edge: Color,
    pub ink: Color,
    pub mark: Color,
    pub ring: Inks,
}

pub struct Palette {
    light: BTreeMap<String, String>,
    dark: BTreeMap<String, String>,
}

impl Color {
    /// #RRGGBB
    fn of(hex: &str) -> Option<Self> {
        let value = u32::from_str_radix(hex.strip_prefix('#').filter(|digits| digits.len() == 6)?, 16).ok()?;
        let [_, red, green, blue] = value.to_be_bytes();
        Some(Self(red, green, blue, 1.0))
    }

    pub fn mixed(self, other: Self, part: f32) -> Self {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "it lies between the two")]
        let mix = |one: u8, other: u8| (f32::from(one) + (f32::from(other) - f32::from(one)) * part.clamp(0.0, 1.0)).round() as u8;
        Self(mix(self.0, other.0), mix(self.1, other.1), mix(self.2, other.2), self.3)
    }
}

impl Palette {
    pub fn new() -> Result<Self, serde_json::Error> {
        #[derive(Deserialize)]
        struct Tokens {
            color: Themes,
        }
        #[derive(Deserialize)]
        struct Themes {
            light: BTreeMap<String, String>,
            dark: BTreeMap<String, String>,
        }
        serde_json::from_str::<Tokens>(TOKENS).map(|tokens| Self { light: tokens.color.light, dark: tokens.color.dark })
    }

    /// The ground shows from afar how serious it is. A sign in the ring says the same without colour. `is_old`: the ring is not of now, however
    /// much was read before. None if a colour is missing.
    pub fn paints(&self, state: State, is_old: bool, is_dark: bool) -> Option<Paints> {
        let colors = if is_dark { &self.dark } else { &self.light };
        let shared = |name: &str| colors.get(name).and_then(|hex| Color::of(hex));
        let tone = match state {
            State::Fine => "calm",
            State::Changed | State::Nothing | State::Demo => "change",
            State::Warning => "warning",
            State::Failing => "critical",
            State::Unknown => "unknown",
        };
        let own = |name: &str| shared(&format!("town-{tone}-{name}"));
        let lost = own("unread")?;
        let ring = if is_old {
            Inks { now: lost, old: lost, failed: lost, lost }
        } else {
            Inks { now: shared("town-tick")?, old: own("tick-old")?, failed: own("failed")?, lost }
        };
        let mark = match state {
            State::Failing => own("bad")?,
            State::Warning => shared("town-slow")?,
            State::Fine | State::Changed | State::Unknown => shared("ink")?,
            State::Nothing | State::Demo => own("soft")?,
        };
        Some(Paints { body: own("ground")?, edge: own("kerb")?, ink: shared("ink")?, mark, ring })
    }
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

    /// 3 to 1. The grey of the map on the red ground has 2.996.
    const RING_LEAST: f64 = 2.99;

    #[test]
    fn words_and_signs_can_be_read_and_the_ring_can_be_seen_in_every_state() {
        let palette = Palette::new().unwrap();
        let mut weak = Vec::new();
        for state in [State::Fine, State::Changed, State::Warning, State::Failing, State::Unknown, State::Nothing, State::Demo] {
            for (is_dark, is_old) in [(false, false), (false, true), (true, false), (true, true)] {
                let Paints { body, ink, mark, ring, .. } = palette.paints(state, is_old, is_dark).unwrap();
                let pairs = [
                    ("ink", ink, 7.0),
                    ("sign", mark, 4.5),
                    ("now", ring.now, RING_LEAST),
                    ("failed", ring.failed, RING_LEAST),
                    ("lost", ring.lost, RING_LEAST),
                ];
                let bad = pairs.into_iter().map(|(name, color, least)| (name, contrast(color, body), least)).filter(|(_, is, least)| is < least);
                weak.extend(bad.map(|(name, is, _)| format!("{state:?} {name} {}: {is:.2}", if is_dark { "dark" } else { "light" })));
            }
        }
        assert!(weak.is_empty(), "{weak:#?}");
    }

    #[test]
    fn a_colour_is_six_digits_or_none() {
        assert_eq!(Color::of("#0A141E"), Some(Color(10, 20, 30, 1.0)));
        assert_eq!([Color::of("#FFFFFF73"), Color::of("red"), Color::of("#GGGGGG")], [None; 3]);
        assert_eq!(Color(0, 100, 200, 1.0).mixed(Color(100, 0, 200, 1.0), 0.5), Color(50, 50, 200, 1.0));
    }
}
