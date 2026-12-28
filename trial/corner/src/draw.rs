//! Pictures of the ring and the card, made without a page.
use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, PremultipliedColorU8, Rect, Stroke, Transform};

pub const RING: u32 = 64;
pub const CARD: (u32, u32) = (380, 240);
const TEAL: (u8, u8, u8) = (0x1d, 0x9a, 0x8f);

pub fn px(size: u32, scale: f32) -> u32 { (size as f32 * scale).round() as u32 }

fn paint(red: u8, green: u8, blue: u8) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color(Color::from_rgba8(red, green, blue, 255));
    paint
}

fn dial(picture: &mut Pixmap, x: f32, y: f32, turn: f32, scale: f32) {
    let stroke = Stroke { width: 5.0, ..Stroke::default() };
    if let Some(circle) = PathBuilder::from_circle(x, y, 17.0) {
        picture.stroke_path(&circle, &paint(TEAL.0, TEAL.1, TEAL.2), &stroke, Transform::from_scale(scale, scale), None);
    }
    if let Some(hand) = Rect::from_xywh(x - 1.5, y - 20.0, 3.0, 9.0) {
        picture.fill_path(&PathBuilder::from_rect(hand), &paint(0x0b, 0x4f, 0x4a), FillRule::Winding, Transform::from_rotate_at(turn, x, y).post_scale(scale, scale), None);
    }
}

/// `scale` is that of the screen: everything is drawn anew and nothing stretched.
pub fn ring(turn: f32, scale: f32) -> Option<Pixmap> {
    let mut picture = Pixmap::new(px(RING, scale), px(RING, scale))?;
    let plate = PathBuilder::from_circle(32.0, 32.0, 28.0)?;
    picture.fill_path(&plate, &paint(255, 255, 255), FillRule::Winding, Transform::from_scale(scale, scale), None);
    dial(&mut picture, 32.0, 32.0, turn, scale);
    Some(picture)
}

/// The card on its way from the ring (0) to its full size (1). The picture always has the full size.
pub fn card(font: Option<&FontVec>, part: f32, scale: f32) -> Option<Pixmap> {
    let mut picture = Pixmap::new(px(CARD.0, scale), px(CARD.1, scale))?;
    let (width, height) = (56.0 + (372.0 - 56.0) * part, 56.0 + (232.0 - 56.0) * part);
    let (right, bottom, round) = (CARD.0 as f32 - 4.0, CARD.1 as f32 - 4.0, 28.0 - 14.0 * part);
    let (left, top) = (right - width, bottom - height);
    let mut path = PathBuilder::new();
    let bend = round * 0.4477;
    path.move_to(left + round, top);
    path.line_to(right - round, top);
    path.cubic_to(right - bend, top, right, top + bend, right, top + round);
    path.line_to(right, bottom - round);
    path.cubic_to(right, bottom - bend, right - bend, bottom, right - round, bottom);
    path.line_to(left + round, bottom);
    path.cubic_to(left + bend, bottom, left, bottom - bend, left, bottom - round);
    path.line_to(left, top + round);
    path.cubic_to(left, top + bend, left + bend, top, left + round, top);
    path.close();
    picture.fill_path(&path.finish()?, &paint(255, 255, 255), FillRule::Winding, Transform::from_scale(scale, scale), None);
    dial(&mut picture, right - 28.0, bottom - 28.0, 0.0, scale);
    if let Some(font) = font {
        write(&mut picture, font, "All is well", 28.0 * scale, 28.0 * scale, 30.0 * scale, left * scale);
        write(&mut picture, font, "Orders   36 saved, the last 2 minutes ago", 28.0 * scale, 84.0 * scale, 20.0 * scale, left * scale);
        write(&mut picture, font, "Deployed   10:15, nothing wrong since", 28.0 * scale, 114.0 * scale, 20.0 * scale, left * scale);
        write(&mut picture, font, "지금은 괜찮아요. 마지막 주문은 2분 전", 28.0 * scale, 144.0 * scale, 20.0 * scale, left * scale);
    }
    Some(picture)
}

/// Black letters on what is already white; only inside the plate.
fn write(picture: &mut Pixmap, font: &FontVec, text: &str, x: f32, y: f32, size: f32, from: f32) {
    let scale = PxScale::from(size);
    let sized = font.as_scaled(scale);
    let mut pen = x;
    for letter in text.chars() {
        let id = font.glyph_id(letter);
        let glyph = id.with_scale_and_position(scale, ab_glyph::point(pen, y + sized.ascent()));
        pen += sized.h_advance(id);
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let bounds = outline.px_bounds();
        let width = picture.width();
        outline.draw(|dx, dy, cover| {
            let (px, py) = (bounds.min.x as u32 + dx, bounds.min.y as u32 + dy);
            if (px as f32) < from + 4.0 || px >= width { return; }
            let Some(pixel) = picture.pixels_mut().get_mut((py * width + px) as usize) else { return };
            let light = |value: u8| (f32::from(value) * (1.0 - cover.min(1.0))) as u8;
            if let Some(mixed) = PremultipliedColorU8::from_rgba(light(pixel.red()), light(pixel.green()), light(pixel.blue()), pixel.alpha()) {
                *pixel = mixed;
            }
        });
    }
}
