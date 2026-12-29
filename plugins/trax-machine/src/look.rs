use plugins::prelude::*;

pub const MODULE: i32 = 21;
const FRAME: &str = "traxeditor_module";
const SYMBOLS: &str = "traxeditor_module_icons";
const SYMBOL: i32 = 19;
const FILLS: [((i32, i32), (u32, u32)); 3] = [((4, 0), (13, 21)), ((0, 4), (21, 13)), ((2, 2), (17, 17))];
const LIGHTER: f32 = 1.4;
const LIT_BLACK: Color = Color::of(0x444444);
const SPECIAL_PACKS: u32 = 0x67CCD0;
const NUMBERED_PACKS: [u32; 72] = [
    0xCC9900, 0x66CC99, 0xFF6666, 0x6699CC, 0x444444, 0xBBBBBB, 0xFFCC33, 0xFF99FF, 0x880000, 0x555555, 0x996633, 0xCC6633, 0xCCCC66,
    0x6699FF, 0x666633, 0xCC3333, 0xFF3333, 0x66CC00, 0x6699FF, 0x339933, 0x444444, 0x66CCFF, 0x666666, 0x333333, 0xFFCC66, 0xCC33CC,
    0xFFCC00, 0xFF3300, 0x003366, 0xFFCCFF, 0x663300, 0x000000, 0x666666, 0x444444, 0x99CC66, 0xFFCC66, 0xEEEEEE, 0x444444, 0x99CCCC,
    0x006633, 0x444444, 0x444444, 0x333333, 0x333333, 0x777777, 0x333366, 0x444444, 0xFF9900, 0xFFCC00, 0x444444, 0xEEEEEE, 0x9900FF,
    0x666699, 0x333366, 0xFFCC33, 0xFF00FF, 0xCC6600, 0x00CCCC, 0x00BB00, 0xCC9900, 0x66CCFF, 0xCCCC66, 0x333300, 0x669966, 0x669900,
    0x996633, 0x669900, 0x99CC33, 0xEEEEEE, 0xDD0000, 0x1263C7, 0x67CCD0,
];

pub fn color_of(pack: i32) -> Color {
    let numbered = usize::try_from(pack - 1).ok().and_then(|at| NUMBERED_PACKS.get(at));
    Color::of(numbered.copied().unwrap_or(SPECIAL_PACKS))
}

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

pub fn draw_symbol(draw: &mut Sketch, pad: i32, (x, y): (i32, i32)) {
    draw.client_image_part(SYMBOLS, ((pad * SYMBOL, 0), (SYMBOL as u32, SYMBOL as u32)), (x + 1, y + 1));
}

pub fn draw_module(draw: &mut Sketch, pad: i32, color: Color, (x, y): (i32, i32)) {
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
    fn each_pack_has_the_colour_of_its_cartridge() {
        assert_eq!([1, 2, 72, 80, 81].map(color_of).map(Color::number), [0xCC9900, 0x66CC99, 0x67CCD0, 0x67CCD0, 0x67CCD0]);
    }

    #[test]
    fn the_chosen_one_is_lighter() {
        assert_eq!(lit(Color::of(0x808080)), Color::of(0xB3B3B3));
        assert_eq!(lit(Color::of(0xCC9900)), Color::of(0xFFC71F));
        assert_eq!([Color::BLACK, Color::WHITE].map(lit), [LIT_BLACK, Color::WHITE]);
    }
}
