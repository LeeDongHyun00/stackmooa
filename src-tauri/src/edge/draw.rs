//! The pictures of the small window: what it shows goes in, pixels come out. Every scale is drawn anew, nothing is stretched.

use std::f32::consts::TAU;

use ab_glyph::{Font, FontRef, Glyph, PxScale, ScaleFont, point};

use super::place::px;
use super::ring::Ring;
use super::sign;
use super::values::{BESIDE_RING, Color, EDGE, LETTERS, LINE_HEIGHT, MARGIN, PAD, POINT, Paints, Palette, RING, SENTENCE, SIGN};
use crate::home::now::State;

/// One weight and only the usual letters (font/make.py). It stays in the file of the app; Windows brings in only the parts that are read.
static LETTER_FILE: &[u8] = include_bytes!("font/WantedSans-edge.ttf");

/// Rows of pixels, four bytes each (red, green, blue, alpha), the colours already multiplied by alpha
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub state: State,
    pub ring: Ring,
    /// How far the minutes that were just read have come out of the ring, 0 to 1
    pub grown: f32,
    /// The ring is not of now.
    pub is_old: bool,
    pub is_dark: bool,
}

/// How far the line has grown out of the point (0 to 1), and where it does so
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Growth {
    pub part: f32,
    pub is_ring_left: bool,
}

pub struct Pen {
    font: FontRef<'static>,
    palette: Palette,
}

struct Row {
    text: String,
    width: f32,
}

impl Pen {
    pub fn new() -> Option<Self> {
        let font = FontRef::try_from_slice(LETTER_FILE).inspect_err(|error| log::error!("the letters can't be read: {error}")).ok()?;
        let palette = Palette::new().inspect_err(|error| log::error!("the colours can't be read: {error}")).ok()?;
        Some(Self { font, palette })
    }

    pub fn point(&self, shown: &Shown, scale: f32) -> Picture {
        let side = POINT + 2.0 * MARGIN;
        let mut picture = Picture::new((side, side), scale);
        if let Some(paints) = self.palette.paints(shown.state, shown.is_old, shown.is_dark) {
            plate(&mut picture, shown, &paints, (MARGIN, MARGIN, POINT), side / 2.0, scale);
        }
        picture
    }

    /// Width and height at 100 %
    pub fn line_size(&self, sentence: &str) -> (f32, f32) {
        let widest = self.rows(sentence).iter().map(|row| row.width).fold(0.0, f32::max);
        ((PAD + widest + BESIDE_RING + POINT + 2.0 * MARGIN).ceil(), POINT + 2.0 * MARGIN)
    }

    /// The picture has the last size from the start. The plate grows inside of it and uncovers the words.
    pub fn line(&self, shown: &Shown, sentence: &str, growth: Growth, scale: f32) -> Picture {
        let size = self.line_size(sentence);
        let mut picture = Picture::new(size, scale);
        let Some(paints) = self.palette.paints(shown.state, shown.is_old, shown.is_dark) else { return picture };
        let width = POINT + (size.0 - 2.0 * MARGIN - POINT) * growth.part.clamp(0.0, 1.0);
        let half = size.1 / 2.0;
        let (left, ring) = if growth.is_ring_left { (MARGIN, half) } else { (size.0 - MARGIN - width, size.0 - half) };
        plate(&mut picture, shown, &paints, (left, MARGIN, width), ring, scale);
        let rows = self.rows(sentence);
        let start = if growth.is_ring_left { MARGIN + POINT + BESIDE_RING } else { MARGIN + PAD };
        let top = half - rows.len() as f32 * LINE_HEIGHT / 2.0;
        // Nothing is written outside of the plate, nor on its round end.
        let seen = (left + PAD / 2.0, left + width - PAD / 2.0);
        for (index, row) in rows.iter().enumerate() {
            let baseline = top + (index as f32 + 0.5) * LINE_HEIGHT + LETTERS * 0.35;
            self.write(&mut picture, &row.text, (start, baseline), LETTERS, paints.ink, seen, scale);
        }
        picture
    }

    /// At most two rows. What does not fit ends in three dots; people who can't see it get the whole sentence.
    fn rows(&self, sentence: &str) -> Vec<Row> {
        let mut rows = vec![String::new()];
        for word in sentence.split_whitespace() {
            let last = rows.last().cloned().unwrap_or_default();
            let longer = if last.is_empty() { word.to_owned() } else { format!("{last} {word}") };
            if last.is_empty() || self.width(&longer, LETTERS) <= SENTENCE {
                rows.pop();
                rows.push(longer);
            } else {
                rows.push(word.to_owned());
            }
        }
        if rows.len() == 2 {
            rows = self.evened(sentence, rows);
        }
        let is_cut = rows.len() > 2;
        rows.truncate(2);
        let last = rows.len() - 1;
        let fitted = rows.into_iter().enumerate().map(|(index, row)| self.fitted(row, is_cut && index == last));
        fitted.map(|text| Row { width: self.width(&text, LETTERS), text }).collect()
    }

    /// The same words in two rows that are as even as they can be, so that no word stands alone
    fn evened(&self, sentence: &str, rows: Vec<String>) -> Vec<String> {
        let words: Vec<&str> = sentence.split_whitespace().collect();
        let widest = |rows: &[String]| rows.iter().map(|row| self.width(row, LETTERS)).fold(0.0, f32::max);
        let splits = (1..words.len()).map(|at| vec![words[..at].join(" "), words[at..].join(" ")]);
        splits.fold(rows, |best, next| if widest(&next) < widest(&best) { next } else { best })
    }

    fn fitted(&self, row: String, is_cut: bool) -> String {
        if !is_cut && self.width(&row, LETTERS) <= SENTENCE {
            return row;
        }
        let letters: Vec<char> = row.chars().collect();
        let ends = (0..=letters.len()).rev().map(|count| format!("{}…", letters[..count].iter().collect::<String>().trim_end()));
        ends.into_iter().find(|text| self.width(text, LETTERS) <= SENTENCE).unwrap_or_default()
    }

    fn width(&self, text: &str, size: f32) -> f32 {
        self.glyphs(text, (0.0, 0.0), size).1
    }

    fn glyphs(&self, text: &str, (x, y): (f32, f32), size: f32) -> (Vec<Glyph>, f32) {
        // `size` is that of the em square, as on the page. The font counts from the lowest to the highest line.
        let em = self.font.units_per_em().unwrap_or(1000.0);
        let scale = PxScale::from(size * self.font.height_unscaled() / em);
        let sized = self.font.as_scaled(scale);
        let mut pen = x;
        let mut last = None;
        let mut glyphs = Vec::new();
        for letter in text.chars() {
            let id = self.font.glyph_id(letter);
            pen += last.map_or(0.0, |last| sized.kern(last, id));
            glyphs.push(id.with_scale_and_position(scale, point(pen, y)));
            pen += sized.h_advance(id);
            last = Some(id);
        }
        (glyphs, pen - x)
    }

    #[expect(clippy::too_many_arguments, reason = "all of them say where and how one row is written")]
    fn write(&self, picture: &mut Picture, text: &str, at: (f32, f32), size: f32, color: Color, seen: (f32, f32), scale: f32) {
        let (glyphs, _) = self.glyphs(text, (at.0 * scale, at.1 * scale), size * scale);
        let seen = (seen.0 * scale, seen.1 * scale);
        for outline in glyphs.into_iter().filter_map(|glyph| self.font.outline_glyph(glyph)) {
            let corner = outline.px_bounds().min;
            outline.draw(|dx, dy, cover| {
                let (x, y) = (corner.x + dx as f32, corner.y + dy as f32);
                if (seen.0..seen.1).contains(&x) {
                    picture.blend(px(x, 1.0), px(y, 1.0), color, cover);
                }
            });
        }
    }
}

fn plate(picture: &mut Picture, shown: &Shown, paints: &Paints, (left, top, width): (f32, f32, f32), ring_x: f32, scale: f32) {
    let (half_width, half) = (width / 2.0, POINT / 2.0);
    let (x, y) = (left + half_width, top + half);
    let outline = |at: (f32, f32)| rounded(at, (x, y), (half_width, half), half);
    picture.fill(paints.edge, scale, |at| outline(at) - EDGE);
    picture.clear(scale, outline);
    picture.fill(paints.body, scale, outline);
    ring(picture, shown, paints, (ring_x, y), scale);
    let to_sign = |at: (f32, f32)| ((at.0 - ring_x) * sign::BOX / SIGN + sign::BOX / 2.0, (at.1 - y) * sign::BOX / SIGN + sign::BOX / 2.0);
    if sign::outside(shown.state, (0.0, 0.0)).is_some() {
        let size = SIGN / sign::BOX;
        let far = |at| sign::outside(shown.state, to_sign(at)).map_or(f32::MAX, |far| (far.sign * size).max(-far.cut * size));
        picture.fill(paints.mark, scale, far);
    }
}

/// So many looks into a pixel, along each side. The pieces of the ring are small and have many edges.
const LOOKS: i32 = 4;

fn ring(picture: &mut Picture, shown: &Shown, paints: &Paints, middle: (f32, f32), scale: f32) {
    let from = |at: f32| px((at - POINT / 2.0) * scale, 1.0);
    let to = |at: f32| px((at + POINT / 2.0) * scale, 1.0);
    for y in from(middle.1)..to(middle.1) {
        for x in from(middle.0)..to(middle.0) {
            // A pixel is less than a unit wide at every scale.
            let far = distance(((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale), middle);
            if (RING.inner - 1.0..=POINT / 2.0).contains(&far) {
                let seen = (0..LOOKS * LOOKS).filter_map(|look| {
                    let part = |step: i32| (step as f32 + 0.5) / LOOKS as f32;
                    let at = ((x as f32 + part(look % LOOKS)) / scale, (y as f32 + part(look / LOOKS)) / scale);
                    let turn = (at.0 - middle.0).atan2(middle.1 - at.1) / TAU;
                    shown.ring.color_at(distance(at, middle), turn.rem_euclid(1.0), shown.grown, &paints.ring)
                });
                picture.blend_all(x, y, seen, LOOKS * LOOKS);
            }
        }
    }
}

impl Picture {
    fn new(size: (f32, f32), scale: f32) -> Self {
        let (width, height) = (px(size.0, scale), px(size.1, scale));
        Self { width, height, pixels: vec![0; usize::try_from(width * height * 4).unwrap_or(0)] }
    }

    /// `shape` says how far a point is outside of it, at 100 %. The edge is half see-through where it cuts a pixel.
    fn fill(&mut self, color: Color, scale: f32, shape: impl Fn((f32, f32)) -> f32) {
        for y in 0..self.height {
            for x in 0..self.width {
                self.blend(x, y, color, cover(&shape, x, y, scale));
            }
        }
    }

    /// Takes away what lies under a shape, so that nothing shines through its edge.
    fn clear(&mut self, scale: f32, shape: impl Fn((f32, f32)) -> f32) {
        for y in 0..self.height {
            for x in 0..self.width {
                let left = 1.0 - cover(&shape, x, y, scale);
                if let Some(pixel) = self.pixel(x, y) {
                    for value in pixel {
                        *value = byte(f32::from(*value) * left);
                    }
                }
            }
        }
    }

    fn pixel(&mut self, x: i32, y: i32) -> Option<&mut [u8]> {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&y) {
            return None;
        }
        let at = usize::try_from((y * self.width + x) * 4).ok()?;
        self.pixels.get_mut(at..at + 4)
    }

    /// The colours that were seen in one pixel, out of so many looks
    fn blend_all(&mut self, x: i32, y: i32, seen: impl Iterator<Item = Color>, looks: i32) {
        let (sum, count) = seen.fold(([0.0; 3], 0.0), |(sum, count): ([f32; 3], f32), color| {
            ([sum[0] + f32::from(color.0), sum[1] + f32::from(color.1), sum[2] + f32::from(color.2)], count + 1.0)
        });
        if count > 0.0 {
            let [red, green, blue] = sum.map(|value| byte(value / count));
            self.blend(x, y, Color(red, green, blue, 1.0), count / looks as f32);
        }
    }

    fn blend(&mut self, x: i32, y: i32, color: Color, cover: f32) {
        let alpha = color.3 * cover.clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return;
        }
        if let Some(pixel) = self.pixel(x, y) {
            for (value, new) in pixel.iter_mut().zip([color.0, color.1, color.2, 255]) {
                *value = byte(f32::from(new) * alpha + f32::from(*value) * (1.0 - alpha));
            }
        }
    }
}

fn byte(value: f32) -> u8 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "it is held between 0 and 255")]
    let whole = value.round().clamp(0.0, 255.0) as u8;
    whole
}

fn cover(shape: impl Fn((f32, f32)) -> f32, x: i32, y: i32, scale: f32) -> f32 {
    0.5 - shape(((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale)) * scale
}

fn distance(at: (f32, f32), from: (f32, f32)) -> f32 {
    (at.0 - from.0).hypot(at.1 - from.1)
}

fn rounded(at: (f32, f32), middle: (f32, f32), half: (f32, f32), radius: f32) -> f32 {
    let (x, y) = ((at.0 - middle.0).abs() - half.0 + radius, (at.1 - middle.1).abs() - half.1 + radius);
    x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) - radius
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::contracts::screen::CountedHour;
    use crate::demo::tests::first_screen;
    use crate::edge::ring::tests::{hour_of, minutes};

    const STATES: [State; 7] = [State::Fine, State::Changed, State::Warning, State::Failing, State::Unknown, State::Nothing, State::Demo];
    const SENTENCE_KO: &str = "지금은 괜찮아요";
    const LONG_KO: &str = "서버 함수에 실패가 보이지만 문제인지 가릴 규칙이 아직 없어요. 미리 챙길 일도 3개 있어요";
    const WHOLE: Growth = Growth { part: 1.0, is_ring_left: false };

    /// An hour as it often is in this state
    fn ring_in(state: State) -> Ring {
        let wave = |i: usize| 10 + u32::try_from((i * 7) % 5 + i / 6).unwrap();
        let mut hour = hour_of(minutes(|i| Some(wave(i))));
        match state {
            State::Nothing | State::Demo => return Ring::Dots,
            State::Failing => (49..60).for_each(|i| hour.failed[i] = Some(3)),
            State::Warning => (30..60).for_each(|i| hour.requests[i] = Some(3 * wave(i))),
            State::Unknown => (40..60).for_each(|i| hour.requests[i] = None),
            State::Fine | State::Changed => {}
        }
        ring_of(hour)
    }

    fn ring_of(hour: CountedHour) -> Ring {
        let mut snapshot = first_screen();
        snapshot.glance.ring = Some(hour.place.clone());
        snapshot.glance.hours = vec![hour];
        Ring::of(&snapshot, 0, &Ring::Dots)
    }

    fn shown(state: State, is_dark: bool) -> Shown {
        Shown { state, ring: ring_in(state), grown: 1.0, is_old: state == State::Unknown, is_dark }
    }

    fn file(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/edge/pictures").join(format!("{name}.png"))
    }

    /// Several pictures below each other, on a ground that is neither light nor dark
    fn sheet(pictures: &[Picture]) -> Picture {
        let ground = Color(110, 130, 150, 1.0);
        let (width, height): (i32, i32) = (pictures.iter().map(|one| one.width).max().unwrap(), pictures.iter().map(|one| one.height).sum());
        let mut sheet = Picture::new((width as f32, height as f32), 1.0);
        sheet.fill(ground, 1.0, |_| -1.0);
        let mut top = 0;
        for one in pictures {
            for (index, pixel) in one.pixels.as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = (i32::try_from(index).unwrap() % one.width, i32::try_from(index).unwrap() / one.width);
                let below = sheet.pixel(x, top + y).unwrap();
                for (value, new) in below.iter_mut().zip(pixel) {
                    *value = new + byte(f32::from(*value) * (1.0 - f32::from(pixel[3]) / 255.0));
                }
            }
            top += one.height;
        }
        sheet
    }

    /// `EDGE_PICTURES=new cargo test edge::draw` stores what is drawn now. Look at the pictures before you commit them.
    fn same_as_stored(name: &str, picture: &Picture) {
        if std::env::var("EDGE_PICTURES").is_ok_and(|value| value == "new") {
            let out = std::io::BufWriter::new(std::fs::File::create(file(name)).unwrap());
            let mut encoder = png::Encoder::new(out, picture.width.try_into().unwrap(), picture.height.try_into().unwrap());
            encoder.set_color(png::ColorType::Rgba);
            encoder.write_header().unwrap().write_image_data(&picture.pixels).unwrap();
            return;
        }
        let mut reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(file(name)).unwrap())).read_info().unwrap();
        let mut stored = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut stored).unwrap();
        assert_eq!((info.width, info.height), (picture.width.try_into().unwrap(), picture.height.try_into().unwrap()), "{name}");
        // Another processor may round the last digit another way.
        let far = stored.iter().zip(&picture.pixels).filter(|(old, new)| old.abs_diff(**new) > 2).count();
        assert_eq!(far, 0, "{name} looks different");
    }

    #[test]
    fn every_state_looks_as_stored_at_every_scale_light_and_dark() {
        let pen = Pen::new().unwrap();
        for is_dark in [false, true] {
            let scales = if is_dark { vec![1.0] } else { vec![1.0, 1.25, 1.5, 1.75, 2.0] };
            for scale in scales {
                let lines = STATES.map(|state| pen.line(&shown(state, is_dark), SENTENCE_KO, WHOLE, scale));
                let points = STATES.map(|state| pen.point(&shown(state, is_dark), scale));
                let name = format!("{}-{}", if is_dark { "dark" } else { "light" }, px(scale, 100.0));
                same_as_stored(&format!("line-{name}"), &sheet(&lines));
                same_as_stored(&format!("point-{name}"), &sheet(&points));
            }
        }
    }

    /// Few requests, a gap, failures now and then, five minutes in one, one value for the hour, nothing yet, nothing counted
    #[test]
    fn every_kind_of_hour_looks_as_stored() {
        let few = CountedHour { usual_per_minute: None, is_as_usual: false, ..hour_of(minutes(|i| Some(u32::from([5, 20, 21, 44].contains(&i))))) };
        let gap = hour_of(minutes(|i| (!(20..33).contains(&i)).then_some(10)));
        let late = CountedHour { requests: minutes(|i| (i < 45).then_some(10)), read_to: gap.start.clone(), ..gap.clone() };
        let failed = CountedHour { failed: minutes(|i| Some(if [10, 30, 31].contains(&i) { 10 } else { 0 })), ..hour_of(minutes(|_| Some(10))) };
        let fives = CountedHour { step_sec: 300, ..hour_of((0..12).map(|i| Some(30 + i * 5)).collect()) };
        let whole = CountedHour { step_sec: 3600, ..hour_of(vec![Some(600), None]) };
        let hours = [few, gap, late, failed, fives, whole].map(ring_of);
        let pen = Pen::new().unwrap();
        for is_dark in [false, true] {
            let rings = hours.iter().cloned().chain([Ring::Dots, Ring::Rim]);
            let points: Vec<_> = rings.map(|ring| pen.point(&Shown { ring, ..shown(State::Fine, is_dark) }, 2.0)).collect();
            same_as_stored(if is_dark { "hours-dark" } else { "hours-light" }, &sheet(&points));
        }
    }

    #[test]
    fn two_rows_are_about_as_long_as_each_other() {
        let rows = Pen::new().unwrap().rows("서버 함수의 요청 가운데 실패한 것이 평소보다 많이 늘었어요. 그 밖에 1개가");
        assert_eq!(rows.len(), 2);
        assert!((rows[0].width - rows[1].width).abs() < 80.0, "{} and {}", rows[0].width, rows[1].width);
    }

    #[test]
    fn grows_out_of_the_ring_and_looks_as_stored_on_the_way() {
        let pen = Pen::new().unwrap();
        for is_ring_left in [false, true] {
            let steps = [0.0, 0.3, 0.6, 1.0].map(|part| pen.line(&shown(State::Warning, false), LONG_KO, Growth { part, is_ring_left }, 1.0));
            same_as_stored(if is_ring_left { "grow-left" } else { "grow-right" }, &sheet(&steps));
        }
    }

    /// Without this the ring would jump when the window becomes the line.
    #[test]
    fn the_line_begins_as_exactly_the_point() {
        let pen = Pen::new().unwrap();
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let point = pen.point(&shown(State::Failing, false), scale);
            let line = pen.line(&shown(State::Failing, false), SENTENCE_KO, Growth { part: 0.0, is_ring_left: true }, scale);
            let far = (0..point.height).flat_map(|y| (0..point.width).map(move |x| (x, y))).filter(|(x, y)| {
                let at = |one: &Picture| one.pixels[usize::try_from((y * one.width + x) * 4).unwrap()..][..4].to_vec();
                at(&point).iter().zip(at(&line)).any(|(one, other)| one.abs_diff(other) > 3)
            });
            assert_eq!(far.count(), 0, "{scale}");
        }
    }

    #[test]
    fn a_click_beside_the_plate_meets_nothing() {
        let picture = Pen::new().unwrap().point(&shown(State::Fine, false), 1.5);
        let alpha = |x: i32, y: i32| picture.pixels[usize::try_from((y * picture.width + x) * 4 + 3).unwrap()];
        let last = picture.width - 1;
        assert_eq!([alpha(0, 0), alpha(last, 0), alpha(0, last), alpha(last, last), alpha(8, 8)], [0; 5]);
        assert_eq!(alpha(last / 2, last / 2), 255);
    }

    #[test]
    fn a_long_sentence_takes_two_rows_and_ends_in_dots() {
        let pen = Pen::new().unwrap();
        let texts = |sentence: &str| pen.rows(sentence).into_iter().map(|row| row.text).collect::<Vec<_>>();
        assert_eq!(texts(SENTENCE_KO), [SENTENCE_KO]);
        assert_eq!(texts(LONG_KO).len(), 2);
        assert!(texts(&LONG_KO.repeat(3))[1].ends_with('…'));
        assert!(texts(&"가".repeat(99))[0].ends_with('…'), "a word that is longer than the row");
        assert_eq!(texts(""), [""]);
        for sentence in [LONG_KO.repeat(3), "가".repeat(99), "가 ".repeat(99)] {
            assert!(pen.rows(&sentence).iter().all(|row| row.width <= SENTENCE));
        }
    }

    #[test]
    fn every_letter_of_the_texts_is_in_the_font() {
        let pen = Pen::new().unwrap();
        for language in ["ko", "en"] {
            let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../docs/stage1/locales/{language}.json"))).unwrap();
            let missing: std::collections::BTreeSet<char> = text.chars().filter(|one| !one.is_control() && pen.font.glyph_id(*one).0 == 0).collect();
            assert!(missing.is_empty(), "run src/edge/font/make.py: {missing:?}");
        }
    }
}
