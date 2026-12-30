use plugins::prelude::*;

pub const MODULE: i32 = 21;
const FRAME: &str = "traxeditor_module";
const SYMBOLS: &str = "traxeditor_module_icons";
const SYMBOL: i32 = 19;
const FILLS: [((i32, i32), (u32, u32)); 3] = [((4, 0), (13, 21)), ((0, 4), (21, 13)), ((2, 2), (17, 17))];
const LIGHTER: f32 = 1.4;
const LIT_BLACK: Color = Color::of(0x444444);

pub fn lit(color: Color) -> Color {
    if color == Color::BLACK {
        return LIT_BLACK;
    }
    let parts = [16, 8, 0].map(|shift| (color.number() >> shift & 0xFF) as f32 / 255.0);
    let (most, least) = (parts.into_iter().fold(0.0, f32::max), parts.into_iter().fold(1.0, f32::min));
    let light = (most + least) / 2.0;
    let lighter = (light * LIGHTER).min(1.0);
    let room = |light: f32| 1.0 - (2.0 * light - 1.0).abs();
    let strength = if most > least { room(lighter) / room(light) } else { 0.0 };
    let [red, green, blue] = parts.map(|part| ((lighter + (part - light) * strength) * 255.0).round() as u8);
    Color::rgb(red, green, blue)
}

pub fn draw_symbol(draw: &mut Sketch, pad: usize, (x, y): (i32, i32)) {
    draw.client_image(SYMBOLS, (x + 1, y + 1)).part((pad as i32 * SYMBOL, 0), (SYMBOL as u32, SYMBOL as u32));
}

pub fn draw_module(draw: &mut Sketch, pad: usize, color: Color, (x, y): (i32, i32)) {
    for ((left, top), size) in FILLS {
        draw.rect((x + left, y + top), size).color(color);
    }
    draw.client_image(FRAME, (x, y));
    draw_symbol(draw, pad, (x, y));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_one_is_lighter() {
        assert_eq!(lit(Color::of(0x808080)), Color::of(0xB3B3B3));
        assert_eq!(lit(Color::of(0xCC9900)), Color::of(0xFFC71F));
        assert_eq!([Color::BLACK, Color::WHITE].map(lit), [LIT_BLACK, Color::WHITE]);
    }
}
