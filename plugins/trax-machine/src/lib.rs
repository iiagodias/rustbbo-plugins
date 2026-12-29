mod look;
mod song;
mod table;

use std::collections::BTreeMap;

use plugins::prelude::*;

use song::{BAR_SECONDS, MOST_BARS, Note, Tune};
use table::{COLUMNS, HEIGHT, ROWS_OF_PACKS, Spot, WIDTH};

const JUMP: f32 = 10.0;
const STALE_AFTER: f32 = 8.0;
const LAST_FIRST_BAR: u32 = MOST_BARS - COLUMNS;
const LONGEST_CODE: u32 = 8000;

#[saved]
struct KeptSong {
    name: String,
    song: Tune,
}

#[plugin]
struct TraxMachine {
    song: Tune,
    #[default([Some(1), Some(2), Some(3), Some(4)])]
    decks: [Option<i32>; 4],
    bars: BTreeMap<i32, u32>,
    kept: Vec<KeptSong>,
    name: String,
    #[skip]
    chosen: Option<i32>,
    #[skip]
    first_bar: u32,
    #[skip]
    mark: f32,
    #[skip]
    page: usize,
    #[skip]
    search: String,
    #[skip]
    names: Vec<(i32, String)>,
    #[skip]
    code: Option<String>,
    #[skip]
    is_erasing: bool,
    #[skip]
    is_playing: bool,
    #[skip]
    is_heard: bool,
}

impl TraxMachine {
    fn learn_names(&mut self) {
        if self.names.is_empty() {
            let name = |pack: i32| FurniClass::named(format!("sound_set_{pack}")).map(|class| class.name).filter(|name| !name.is_empty());
            self.names = song::packs().map(|pack| (pack, name(pack).unwrap_or_else(|| format!("Trax {pack}")))).collect();
        }
    }

    fn name_of(&self, pack: i32) -> String {
        self.names.iter().find(|(number, _)| *number == pack).map(|(_, name)| name.clone()).unwrap_or_default()
    }

    fn found_packs(&self) -> Vec<i32> {
        let wanted = self.search.trim().to_lowercase();
        self.names.iter().filter(|(_, name)| name.to_lowercase().contains(&wanted)).map(|(pack, _)| *pack).collect()
    }

    fn pages(&self) -> usize {
        self.found_packs().len().div_ceil(ROWS_OF_PACKS).max(1)
    }

    fn shown_packs(&self) -> Vec<i32> {
        self.found_packs().into_iter().skip(self.page * ROWS_OF_PACKS).take(ROWS_OF_PACKS).collect()
    }

    fn load(&mut self, pack: i32) {
        if self.decks.contains(&Some(pack)) {
            return;
        }
        match self.decks.iter().position(Option::is_none) {
            Some(free) => self.decks[free] = Some(pack),
            None => Chat.notice("Empty a deck first: click its name"),
        }
    }

    fn learn_length(&mut self) {
        if let Some(sample) = self.chosen
            && !self.bars.contains_key(&sample)
            && let Some(seconds) = Sounds.sample_seconds(sample)
        {
            self.bars.insert(sample, song::bars_of(seconds));
        }
    }

    fn put(&mut self, channel: usize, bar: u32) {
        if self.is_erasing {
            self.song.erase(channel, bar);
        } else if let Some(sample) = self.chosen
            && let Some(&bars) = self.bars.get(&sample)
        {
            self.song.put(Note { channel, start: bar, bars, sample });
        }
    }

    fn scroll(&mut self, by: i32) {
        self.first_bar = self.first_bar.saturating_add_signed(by).min(LAST_FIRST_BAR);
    }

    fn touch(&mut self, touch: &CanvasTouch) {
        let spot = table::spot_at(touch.at);
        match (touch.gesture, spot) {
            (Gesture::Wheel(steps), Some(Spot::Bar(..) | Spot::Ruler(_))) => self.scroll(-steps * 2),
            (Gesture::Wheel(steps), Some(Spot::Pack(_))) if steps > 0 => self.page = self.page.saturating_sub(1),
            (Gesture::Wheel(_), Some(Spot::Pack(_))) | (Gesture::Pressed, Some(Spot::After)) => {
                self.page = (self.page + 1).min(self.pages() - 1);
            }
            (Gesture::Pressed, Some(Spot::Before)) => self.page = self.page.saturating_sub(1),
            (Gesture::Pressed, Some(Spot::Pack(row))) => {
                if let Some(&pack) = self.shown_packs().get(row) {
                    self.load(pack);
                }
            }
            (Gesture::Pressed, Some(Spot::Eject(deck))) => self.decks[deck] = None,
            (Gesture::Pressed, Some(Spot::Pad(deck, pad))) => {
                if let Some(pack) = self.decks[deck] {
                    let sample = song::sample_of(pack, pad);
                    self.chosen = Some(sample);
                    self.is_erasing = false;
                    Sounds.play_sample(sample);
                }
            }
            (Gesture::Pressed | Gesture::Dragged, Some(Spot::Bar(channel, column))) => self.put(channel, self.first_bar + column),
            (Gesture::RightClicked, Some(Spot::Bar(channel, column))) => self.song.erase(channel, self.first_bar + column),
            (Gesture::Pressed, Some(Spot::Ruler(column))) => self.jump_to((self.first_bar + column) as f32 * BAR_SECONDS),
            _ => {}
        }
    }

    fn show(&mut self, second: f32) {
        let bar = (second / BAR_SECONDS) as u32;
        if !(self.first_bar..self.first_bar + COLUMNS).contains(&bar) {
            self.first_bar = bar.min(LAST_FIRST_BAR);
        }
    }

    fn follow(&mut self) -> Option<f32> {
        if !self.is_playing {
            return None;
        }
        let is_new = |second: &f32| self.is_heard || (self.mark..self.mark + STALE_AFTER).contains(second);
        let second = Sounds.trax_second().filter(is_new);
        if let Some(second) = second {
            self.is_heard = true;
            self.show(second);
        } else if self.is_heard {
            self.is_playing = false;
            self.is_heard = false;
            self.mark = 0.0;
        }
        second
    }

    fn seconds(&self) -> f32 {
        self.song.bars() as f32 * BAR_SECONDS
    }

    fn play(&mut self) {
        if self.mark >= self.seconds() {
            self.mark = 0.0;
        }
        self.is_playing = true;
        self.is_heard = false;
        self.show(self.mark);
        Sounds.play_trax(self.song.write(), self.mark);
    }

    fn pause(&mut self, second: Option<f32>) {
        self.mark = second.unwrap_or(self.mark);
        self.is_playing = false;
        self.is_heard = false;
        Sounds.stop_trax();
    }

    fn stop(&mut self) {
        self.pause(None);
        self.mark = 0.0;
        self.first_bar = 0;
    }

    fn jump_to(&mut self, second: f32) {
        let last = if self.is_playing { self.seconds() } else { MOST_BARS as f32 * BAR_SECONDS } - BAR_SECONDS;
        self.mark = second.clamp(0.0, last.max(0.0));
        self.show(self.mark);
        if self.is_playing {
            self.play();
        }
    }

    fn change_song(&mut self, song: Tune) {
        self.stop();
        self.song = song;
        self.code = None;
    }

    fn draw_buttons(&mut self, ui: &mut Ui, second: Option<f32>) {
        ui.row(|ui| {
            let at = second.unwrap_or(self.mark);
            if ui.image(image!("back.png")).tip("Back 10 seconds").clicked() {
                self.jump_to(at - JUMP);
            }
            if self.is_playing {
                if ui.image(image!("pause.png")).tip("Pause").clicked() {
                    self.pause(second);
                }
            } else if ui.image(image!("play.png")).tip("Play").clicked() && !self.song.is_empty() {
                self.play();
            }
            if ui.image(image!("stop.png")).tip("Stop").clicked() {
                self.stop();
            }
            if ui.image(image!("next.png")).tip("Forward 10 seconds").clicked() {
                self.jump_to(at + JUMP);
            }
            if ui.button("Clear").confirm("Do you want to erase the whole song?").clicked() {
                self.change_song(Tune::default());
            }
            ui.toggle("Eraser", &mut self.is_erasing);
        });
        let is_measuring = self.chosen.is_some_and(|sample| !self.bars.contains_key(&sample));
        if is_measuring || self.is_playing && !self.is_heard {
            ui.text("Loading the sounds…").small();
        } else if self.chosen.is_none() {
            ui.text("Click a pad to hear it, and then the lines below to place it. The right button erases").small();
        }
    }

    fn draw_code(&mut self, ui: &mut Ui) {
        let mut code = self.code.clone().unwrap_or_else(|| self.song.write());
        if ui.input("Music in Habbo format", &mut code).longest(LONGEST_CODE).changed() {
            match Tune::read(&code) {
                Some(song) => self.change_song(song),
                None => self.code = Some(code),
            }
        }
        if self.code.is_some() {
            ui.text("This is not a whole song yet. It has to be as in 1:4,8:2:1,8").small().color(Color::RED);
        }
    }

    fn draw_kept(&mut self, ui: &mut Ui) {
        ui.row(|ui| {
            ui.input("Name", &mut self.name).longest(40);
            let can_keep = !self.name.trim().is_empty() && !self.song.is_empty();
            ui.enabled(can_keep, |ui| {
                if ui.button("Save the song").clicked() {
                    let name = self.name.trim().to_owned();
                    self.kept.retain(|kept| kept.name != name);
                    self.kept.push(KeptSong { name, song: self.song.clone() });
                }
            });
        });
        let (mut opened, mut gone) = (None, None);
        for (at, kept) in self.kept.iter().enumerate() {
            ui.id(&kept.name, |ui| {
                ui.row(|ui| {
                    ui.text(&kept.name);
                    if ui.link("Open").clicked() {
                        opened = Some((kept.name.clone(), kept.song.clone()));
                    }
                    if ui.link("Delete").clicked() {
                        gone = Some(at);
                    }
                });
            });
        }
        if let Some((name, song)) = opened {
            self.name = name;
            self.change_song(song);
        }
        if let Some(at) = gone {
            self.kept.remove(at);
        }
    }
}

#[events]
impl Events for TraxMachine {}

#[actions]
impl TraxMachine {
    /// Opens the Trax Machine.
    #[window("Trax Machine", width = 592)]
    #[command("trax")]
    fn machine(&mut self, ui: &mut Ui) {
        self.learn_names();
        self.learn_length();
        let second = self.follow();
        if ui.input("Search a pack", &mut self.search).longest(30).changed() {
            self.page = 0;
        }
        let touch = ui.canvas(WIDTH, HEIGHT, |draw| self.draw(draw, second)).follow_wheel().touched();
        if let Some(touch) = touch {
            let before = self.song.notes.len();
            self.touch(&touch);
            if self.song.notes.len() != before {
                self.code = None;
            }
        }
        self.draw_buttons(ui, second);
        self.draw_code(ui);
        self.draw_kept(ui);
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    const FIRST_PAD: (i32, i32) = (165, 40);

    fn machine(song: &str) -> Client<TraxMachine> {
        let song = Tune::read(song).unwrap_or_default();
        let mut client = Client::with(TraxMachine { song, ..Default::default() });
        for pack in song::packs() {
            client.when(|| FurniClass::named(format!("sound_set_{pack}")), None);
        }
        client.when(|| Sounds.sample_seconds(1), Some(4.0));
        client.when(|| Sounds.trax_second(), None);
        client
    }

    #[test]
    fn a_pad_is_heard_and_placed_with_its_length() {
        let mut client = machine("");
        client.open(TraxMachine::MACHINE).click_canvas(FIRST_PAD);
        assert!(client.did(|| Sounds.play_sample(1)));
        client.open(TraxMachine::MACHINE).click_canvas((30 + 22, 155)).click_canvas((30, 155 + 25));
        assert_eq!(client.plugin().song.write(), "1:0,1;1,2:2:1,2:3:0,1:4:0,1");
        client.open(TraxMachine::MACHINE).right_click_canvas((30 + 44, 155));
        assert_eq!(client.plugin().song.write(), "1:0,1:2:1,2:3:0,1:4:0,1");
    }

    #[test]
    fn it_plays_from_the_mark_and_ends_on_its_own() {
        let mut client = machine("1:1,8");
        client.open(TraxMachine::MACHINE).click_canvas((30 + 22 * 3, 255)).click("play.png");
        assert!(client.did(|| Sounds.play_trax("1:1,8:2:0,1:3:0,1:4:0,1", 6.0)));
        client.when(|| Sounds.trax_second(), Some(7.0));
        client.wait(Duration::from_secs(1));
        assert!(client.open(TraxMachine::MACHINE).shows("pause.png"));
        client.when(|| Sounds.trax_second(), None);
        client.wait(Duration::from_secs(1));
        assert!(!client.plugin().is_playing);
    }

    #[test]
    fn a_pause_keeps_the_place_and_a_stop_goes_back() {
        const SONG: &str = "1:1,20:2:0,1:3:0,1:4:0,1";
        let mut client = machine("1:1,20");
        client.open(TraxMachine::MACHINE).click("play.png");
        client.when(|| Sounds.trax_second(), Some(4.5));
        client.open(TraxMachine::MACHINE).click("pause.png");
        assert!(client.did(|| Sounds.stop_trax()));
        client.open(TraxMachine::MACHINE).click("play.png");
        assert!(client.did(|| Sounds.play_trax(SONG, 4.5)));
        client.open(TraxMachine::MACHINE).click("stop.png");
        assert_eq!((client.plugin().mark, client.plugin().is_playing), (0.0, false));
    }

    #[test]
    fn it_jumps_while_it_plays_and_never_out_of_the_song() {
        const SONG: &str = "1:1,20:2:0,1:3:0,1:4:0,1";
        let mut client = machine("1:1,20");
        client.open(TraxMachine::MACHINE).click("play.png");
        client.when(|| Sounds.trax_second(), Some(4.0));
        client.open(TraxMachine::MACHINE).click("next.png");
        assert!(client.did(|| Sounds.play_trax(SONG, 14.0)));
        client.wait(Duration::from_secs(1));
        assert!(client.plugin().is_playing && !client.plugin().is_heard, "the place of before is not the new one");
        client.when(|| Sounds.trax_second(), Some(14.0));
        client.wait(Duration::from_secs(1));
        client.when(|| Sounds.trax_second(), Some(35.0));
        client.open(TraxMachine::MACHINE).click("next.png");
        assert!(client.did(|| Sounds.play_trax(SONG, 38.0)));
        client.when(|| Sounds.trax_second(), None);
        client.open(TraxMachine::MACHINE).click("back.png");
        assert!(client.did(|| Sounds.play_trax(SONG, 28.0)));
    }

    #[test]
    fn a_pasted_song_is_opened_and_a_broken_one_changes_nothing() {
        let mut client = machine("");
        client.open(TraxMachine::MACHINE).write("Music in Habbo format", "1:4,8:2:1,8");
        assert_eq!(client.plugin().song.bars(), 8);
        client.open(TraxMachine::MACHINE).write("Music in Habbo format", "1:4,");
        assert_eq!(client.plugin().song.bars(), 8);
        assert!(client.open(TraxMachine::MACHINE).shows("not a whole song"));
    }

    #[test]
    fn a_song_is_kept_and_comes_back() {
        let mut client = machine("1:1,8");
        client.open(TraxMachine::MACHINE).write("Name", "Lobby").click("Save the song");
        client.restart();
        client.open(TraxMachine::MACHINE).write("Music in Habbo format", "1:2,1");
        client.open(TraxMachine::MACHINE).row("Lobby").click("Open");
        assert_eq!(client.plugin().song.bars(), 8);
    }

    #[test]
    fn a_pack_goes_to_the_free_deck() {
        let mut client = machine("");
        client.open(TraxMachine::MACHINE).click_canvas((260, 12)).click_canvas((120, 130)).click_canvas((20, 50));
        assert_eq!(client.plugin().decks, [Some(1), Some(5), Some(3), Some(4)]);
    }
}
