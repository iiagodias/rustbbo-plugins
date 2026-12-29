use plugins::prelude::*;

use crate::TraxMachine;
use crate::song::{BAR_SECONDS, CHANNELS, MOST_BARS, place_of};

pub const WIDTH: u32 = 560;
pub const HEIGHT: u32 = 268;
pub const COLUMNS: u32 = 24;
pub const ROWS_OF_PACKS: usize = 3;
const PACK: (i32, i32, i32, i32) = (8, 10, 136, 36);
const PAGER: (i32, i32) = (10, 126);
const DECK: (i32, i32, i32, i32) = (152, 8, 101, 114);
const DECK_WIDTH: i32 = 97;
const PADS_AT: (i32, i32) = (10, 28);
const PAD: i32 = 26;
const LINE: (i32, i32) = (24, 150);
const CELL: i32 = 22;
const ROW: i32 = 25;
const RULER: i32 = LINE.1 + ROW * CHANNELS as i32;
const LETTERS: usize = 17;
const FACE: Color = Color::of(0x567080);
const PANEL: Color = Color::of(0x4A6272);
const HOLE: Color = Color::of(0x33505E);
const EDGE: Color = Color::of(0x1B2A33);
const DARK: Color = Color::of(0x30363A);
const PALE: Color = Color::of(0xC9D8E0);
const DECK_COLORS: [Color; 4] = [Color::of(0x8FD14F), Color::of(0xF5B335), Color::of(0xF06EB0), Color::of(0x4FC3E8)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Pack(usize),
    Before,
    After,
    Eject(usize),
    Pad(usize, i32),
    Bar(usize, u32),
    Ruler(u32),
}

fn cell_of(at: i32, first: i32, size: i32, count: i32) -> Option<i32> {
    let index = (at - first).div_euclid(size);
    (0..count).contains(&index).then_some(index)
}

pub fn spot_at(at: Point) -> Option<Spot> {
    if at.y >= LINE.1 {
        let column = cell_of(at.x, LINE.0, CELL, COLUMNS as i32)? as u32;
        return Some(match cell_of(at.y, LINE.1, ROW, CHANNELS as i32) {
            Some(channel) => Spot::Bar(channel as usize, column),
            None => Spot::Ruler(column),
        });
    }
    if at.x < DECK.0 {
        if at.y >= PAGER.1 {
            return Some(if at.x < PACK.0 + PACK.2 / 2 { Spot::Before } else { Spot::After });
        }
        return cell_of(at.y, PACK.1, PACK.3, ROWS_OF_PACKS as i32).map(|row| Spot::Pack(row as usize));
    }
    let deck = cell_of(at.x, DECK.0, DECK.2, CHANNELS as i32)?;
    if at.y < DECK.1 + PADS_AT.1 {
        return Some(Spot::Eject(deck as usize));
    }
    let column = cell_of(at.x, DECK.0 + deck * DECK.2 + PADS_AT.0, PAD, 3)?;
    let row = cell_of(at.y, DECK.1 + PADS_AT.1, PAD, 3)?;
    Some(Spot::Pad(deck as usize, row * 3 + column))
}

pub fn lines_of(name: &str) -> [String; 2] {
    let mut lines = [String::new(), String::new()];
    let mut line = 0;
    for word in name.split_whitespace() {
        if line == 0 && !lines[0].is_empty() && lines[0].chars().count() + 1 + word.chars().count() > LETTERS {
            line = 1;
        }
        if !lines[line].is_empty() {
            lines[line].push(' ');
        }
        lines[line].push_str(word);
    }
    lines.map(|line| shortened(&line, LETTERS))
}

fn shortened(text: &str, letters: usize) -> String {
    if text.chars().count() <= letters { text.to_owned() } else { text.chars().take(letters - 1).chain(['…']).collect() }
}

fn time_of(bar: u32) -> String {
    let seconds = bar * BAR_SECONDS as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn panel(draw: &mut Sketch, corner: (i32, i32), size: (u32, u32), color: Color) {
    draw.rect(corner, size).color(color).border(EDGE).round(5);
}

impl TraxMachine {
    fn color_of(&self, sample: i32) -> Color {
        let pack = place_of(sample).map_or(0, |(pack, _)| pack);
        let deck = self.decks.iter().position(|deck| *deck == Some(pack)).unwrap_or(pack as usize % DECK_COLORS.len());
        DECK_COLORS[deck]
    }

    pub fn draw(&self, draw: &mut Sketch, second: Option<f32>) {
        panel(draw, (0, 0), (WIDTH, HEIGHT), FACE);
        self.draw_packs(draw);
        for deck in 0..CHANNELS {
            self.draw_deck(draw, deck);
        }
        self.draw_line(draw);
        let bar = second.unwrap_or(self.mark) / BAR_SECONDS - self.first_bar as f32;
        if (0.0..=COLUMNS as f32).contains(&bar) {
            let x = LINE.0 + (bar * CELL as f32) as i32;
            let color = if second.is_some() { Color::WHITE } else { PALE };
            draw.rect((x, LINE.1 - 3), (2, (RULER - LINE.1 + 6) as u32)).color(color).id(1).glide();
        }
    }

    fn draw_packs(&self, draw: &mut Sketch) {
        panel(draw, (PACK.0 - 2, PACK.1 - 4), (PACK.2 as u32 + 4, 114), DARK);
        for (row, pack) in self.shown_packs().into_iter().enumerate() {
            let y = PACK.1 + row as i32 * PACK.3;
            draw.furni_icon(format!("sound_set_{pack}"), (PACK.0 + 16, y + 16));
            let [first, second] = lines_of(&self.name_of(pack));
            draw.text(first, (PACK.0 + 34, y + 3)).size(10).color(Color::WHITE);
            draw.text(second, (PACK.0 + 34, y + 15)).size(10).color(Color::WHITE);
        }
        let middle = PACK.0 + PACK.2 / 2;
        let y = PAGER.1 + 8;
        draw.polygon([(middle - 34, y), (middle - 26, y - 6), (middle - 26, y + 6)]).color(DECK_COLORS[1]);
        draw.polygon([(middle + 34, y), (middle + 26, y - 6), (middle + 26, y + 6)]).color(DECK_COLORS[1]);
        draw.text(format!("{}/{}", self.page + 1, self.pages()), (middle, y)).size(11).centred().color(Color::WHITE);
    }

    fn draw_deck(&self, draw: &mut Sketch, deck: usize) {
        let x = DECK.0 + deck as i32 * DECK.2;
        panel(draw, (x, DECK.1), (DECK_WIDTH as u32, DECK.3 as u32), PANEL);
        panel(draw, (x + 3, DECK.1 + 3), (DECK_WIDTH as u32 - 6, 20), HOLE);
        let pack = self.decks[deck];
        if let Some(pack) = pack {
            draw.text(shortened(&self.name_of(pack), 13), (x + 7, DECK.1 + 7)).size(10).color(Color::WHITE);
        }
        for pad in 0..9 {
            let corner = (x + PADS_AT.0 + pad % 3 * PAD, DECK.1 + PADS_AT.1 + pad / 3 * PAD);
            let sample = pack.map(|pack| crate::song::sample_of(pack, pad));
            let is_chosen = sample.is_some() && sample == self.chosen;
            let color = if pack.is_some() { DECK_COLORS[deck] } else { HOLE };
            draw.rect(corner, (24, 24)).color(color).border(if is_chosen { Color::WHITE } else { EDGE }).round(4);
            if pack.is_some() {
                draw.text(pad + 1, (corner.0 + 12, corner.1 + 12)).size(11).bold().centred().color(EDGE);
            }
        }
    }

    fn draw_line(&self, draw: &mut Sketch) {
        panel(draw, (4, LINE.1 - 6), (WIDTH - 8, HEIGHT - LINE.1 as u32 + 2), PANEL);
        for channel in 0..CHANNELS as i32 {
            let y = LINE.1 + channel * ROW;
            draw.text(channel + 1, (14, y + 11)).size(11).bold().centred().color(Color::WHITE);
            for column in 0..COLUMNS as i32 {
                draw.rect((LINE.0 + column * CELL, y), (CELL as u32 - 1, ROW as u32 - 3)).color(HOLE).border(EDGE).round(3);
            }
        }
        let shown = self.first_bar..self.first_bar + COLUMNS;
        for note in self.song.notes.iter().filter(|note| note.start < shown.end && note.end() > shown.start) {
            let (start, end) = (note.start.max(shown.start) - shown.start, note.end().min(shown.end) - shown.start);
            let corner = (LINE.0 + start as i32 * CELL, LINE.1 + note.channel as i32 * ROW);
            draw.rect(corner, ((end - start) * CELL as u32 - 1, ROW as u32 - 3)).color(self.color_of(note.sample)).border(EDGE).round(3);
            let pad = place_of(note.sample).map_or(0, |(_, pad)| pad + 1);
            draw.text(pad, (corner.0 + 11, corner.1 + 11)).size(11).bold().centred().color(EDGE);
        }
        for bar in shown.filter(|bar| bar % 5 == 0 && *bar < MOST_BARS) {
            draw.text(time_of(bar), (LINE.0 + (bar - self.first_bar) as i32 * CELL, RULER + 2)).size(10).color(PALE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_place_of_the_table_is_told_apart() {
        let at = |x, y| spot_at(Point { x, y });
        assert_eq!(at(20, 50), Some(Spot::Pack(1)));
        assert_eq!([at(20, 130), at(120, 130)], [Some(Spot::Before), Some(Spot::After)]);
        assert_eq!(at(260, 12), Some(Spot::Eject(1)));
        assert_eq!([at(165, 40), at(165 + 101 + 52, 40 + 52)], [Some(Spot::Pad(0, 0)), Some(Spot::Pad(1, 8))]);
        assert_eq!([at(30, 155), at(30 + 22 * 3, 155 + 75)], [Some(Spot::Bar(0, 0)), Some(Spot::Bar(3, 3))]);
        assert_eq!([at(30, 255), at(5, 160)], [Some(Spot::Ruler(0)), None]);
    }

    #[test]
    fn a_long_name_takes_two_lines() {
        assert_eq!(lines_of("DJ Fuse's Habbo Theme"), ["DJ Fuse's Habbo", "Theme"]);
        assert_eq!(lines_of("Pianissimo"), ["Pianissimo", ""]);
    }
}
