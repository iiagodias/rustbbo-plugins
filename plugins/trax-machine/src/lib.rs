mod look;
mod song;
mod table;

use std::collections::BTreeMap;

use plugins::prelude::*;

use song::{BAR_SECONDS, MOST_BARS, Note, Tune};
use table::{COLUMNS, HEIGHT, ROWS_OF_PACKS, Spot, WIDTH};

const JUMP: f32 = 10.0;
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
    packs: Vec<TraxPack>,
    #[skip]
    code: Option<String>,
    #[skip]
    is_erasing: bool,
    #[skip]
    is_playing: bool,
    #[skip]
    is_loading: bool,
    #[skip]
    has_failed: bool,
}

impl TraxMachine {
    fn learn_packs(&mut self) {
        if self.packs.is_empty() {
            self.packs = Sounds.trax_packs();
        }
    }

    fn pack(&self, id: i32) -> Option<&TraxPack> {
        self.packs.iter().find(|pack| pack.id == id)
    }

    fn found_packs(&self) -> Vec<&TraxPack> {
        let wanted = self.search.trim().to_lowercase();
        self.packs.iter().filter(|pack| pack.name.to_lowercase().contains(&wanted)).collect()
    }

    fn pages(&self) -> usize {
        self.found_packs().len().div_ceil(ROWS_OF_PACKS).max(1)
    }

    fn shown_packs(&self) -> Vec<&TraxPack> {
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
                if let Some(pack) = self.shown_packs().get(row).map(|pack| pack.id) {
                    self.load(pack);
                }
            }
            (Gesture::Pressed, Some(Spot::Eject(deck))) => self.decks[deck] = None,
            (Gesture::Pressed, Some(Spot::Pad(deck, pad))) => {
                if let Some(sample) = self.decks[deck].and_then(|pack| self.pack(pack)?.samples.get(pad).copied()) {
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
        let state = Sounds.trax();
        self.is_loading = state == Some(TraxState::Loading);
        self.has_failed = state == Some(TraxState::Failed);
        match state {
            Some(TraxState::Playing(second)) => {
                self.show(second);
                return Some(second);
            }
            Some(TraxState::Loading) => {}
            Some(TraxState::Over | TraxState::Failed) | None => {
                self.is_playing = false;
                self.mark = 0.0;
            }
        }
        None
    }

    fn seconds(&self) -> f32 {
        self.song.bars() as f32 * BAR_SECONDS
    }

    fn play(&mut self) {
        if self.mark >= self.seconds() {
            self.mark = 0.0;
        }
        self.is_playing = true;
        self.is_loading = true;
        self.show(self.mark);
        Sounds.play_trax(self.song.write(), self.mark);
    }

    fn pause(&mut self, second: Option<f32>) {
        self.mark = second.unwrap_or(self.mark);
        self.is_playing = false;
        self.is_loading = false;
        self.has_failed = false;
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
        if is_measuring || self.is_loading {
            ui.text("Loading the sounds…").small();
        } else if self.has_failed {
            ui.text("One of the sounds did not arrive. Play it again").small().color(Color::RED);
        } else if self.chosen.is_none() {
            ui.text("Click a pad to hear it, and then the lines below to place it. The right button erases").small();
        }
    }

    fn draw_code(&mut self, ui: &mut Ui) {
        let mut code = self.code.clone().unwrap_or_else(|| self.song.write());
        if ui.input("Music in Habbo format", &mut code).longest(LONGEST_CODE).changed() {
            match Tune::read(&code, &self.packs) {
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
        self.learn_packs();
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
        let packs = song::tests::packs();
        let song = Tune::read(song, &packs).unwrap_or_default();
        let mut client = Client::with(TraxMachine { song, ..Default::default() });
        client.when(|| Sounds.trax_packs(), packs);
        client.when(|| Sounds.sample_seconds(1), Some(4.0));
        client.when(|| Sounds.trax(), Some(TraxState::Loading));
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
        client.when(|| Sounds.trax(), Some(TraxState::Playing(7.0)));
        client.wait(Duration::from_secs(1));
        assert!(client.open(TraxMachine::MACHINE).shows("pause.png"));
        client.when(|| Sounds.trax(), Some(TraxState::Over));
        client.wait(Duration::from_secs(1));
        assert!(!client.plugin().is_playing);
    }

    #[test]
    fn a_pause_keeps_the_place_and_a_stop_goes_back() {
        const SONG: &str = "1:1,20:2:0,1:3:0,1:4:0,1";
        let mut client = machine("1:1,20");
        client.open(TraxMachine::MACHINE).click("play.png");
        client.when(|| Sounds.trax(), Some(TraxState::Playing(4.5)));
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
        client.when(|| Sounds.trax(), Some(TraxState::Playing(4.0)));
        client.open(TraxMachine::MACHINE).click("next.png");
        assert!(client.did(|| Sounds.play_trax(SONG, 14.0)));
        client.when(|| Sounds.trax(), Some(TraxState::Loading));
        client.wait(Duration::from_secs(1));
        assert!(client.open(TraxMachine::MACHINE).shows("Loading the sounds"));
        client.when(|| Sounds.trax(), Some(TraxState::Playing(14.0)));
        client.wait(Duration::from_secs(1));
        client.when(|| Sounds.trax(), Some(TraxState::Playing(35.0)));
        client.open(TraxMachine::MACHINE).click("next.png");
        assert!(client.did(|| Sounds.play_trax(SONG, 38.0)));
        client.when(|| Sounds.trax(), Some(TraxState::Loading));
        client.open(TraxMachine::MACHINE).click("back.png");
        assert!(client.did(|| Sounds.play_trax(SONG, 28.0)));
    }

    #[test]
    fn a_song_that_cannot_be_heard_says_so() {
        let mut client = machine("1:1,8");
        client.open(TraxMachine::MACHINE).click("play.png");
        client.when(|| Sounds.trax(), Some(TraxState::Failed));
        client.wait(Duration::from_secs(1));
        assert!(!client.plugin().is_playing);
        assert!(client.open(TraxMachine::MACHINE).shows("did not arrive"));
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
        client.open(TraxMachine::MACHINE).click_canvas((260, 12)).click_canvas((120, 130)).click_canvas((20, 86));
        assert_eq!(client.plugin().decks, [Some(1), Some(5), Some(3), Some(4)]);
    }
}
