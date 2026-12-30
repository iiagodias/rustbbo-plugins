use plugins::prelude::*;

pub const CHANNELS: usize = 4;
pub const MOST_BARS: u32 = 150;
pub const BAR_SECONDS: f32 = 2.0;
const SILENCE: i32 = 0;
const ROUND_UP: f32 = 0.875;

pub fn place_of(packs: &[TraxPack], sample: i32) -> Option<(&TraxPack, usize)> {
    packs.iter().find_map(|pack| Some((pack, pack.samples.iter().position(|own| *own == sample)?)))
}

pub fn bars_of(seconds: f32) -> u32 {
    ((seconds / BAR_SECONDS + ROUND_UP) as u32).max(1)
}

#[saved]
pub struct Note {
    pub channel: usize,
    pub start: u32,
    pub bars: u32,
    pub sample: i32,
}

impl Note {
    pub fn end(&self) -> u32 {
        self.start + self.bars
    }
}

#[saved]
pub struct Tune {
    pub notes: Vec<Note>,
}

impl Tune {
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    pub fn bars(&self) -> u32 {
        self.notes.iter().map(Note::end).max().unwrap_or(0)
    }

    pub fn put(&mut self, note: Note) -> bool {
        let is_free =
            self.notes.iter().all(|other| other.channel != note.channel || note.end() <= other.start || other.end() <= note.start);
        let fits = is_free && note.channel < CHANNELS && note.end() <= MOST_BARS;
        if fits {
            self.notes.push(note);
        }
        fits
    }

    pub fn erase(&mut self, channel: usize, bar: u32) {
        self.notes.retain(|note| note.channel != channel || !(note.start..note.end()).contains(&bar));
    }

    pub fn write(&self) -> String {
        let channel = |number: usize| {
            let mut notes: Vec<_> = self.notes.iter().filter(|note| note.channel == number).collect();
            notes.sort_by_key(|note| note.start);
            let (mut items, mut at) = (Vec::new(), 0);
            for note in notes {
                if note.start > at {
                    items.push(format!("{SILENCE},{}", note.start - at));
                }
                items.push(format!("{},{}", note.sample, note.bars));
                at = note.end();
            }
            if items.is_empty() {
                items.push(format!("{SILENCE},1"));
            }
            format!("{}:{}", number + 1, items.join(";"))
        };
        (0..CHANNELS).map(channel).collect::<Vec<_>>().join(":")
    }

    pub fn read(text: &str, packs: &[TraxPack]) -> Option<Self> {
        let parts: Vec<_> = text.trim().trim_end_matches(':').split(':').collect();
        let mut song = Self::default();
        for pair in parts.chunks(2) {
            let [number, items] = pair else { return None };
            let channel = number.trim().parse::<usize>().ok()?.checked_sub(1)?;
            let mut start = 0u32;
            for item in items.split(';') {
                let (sample, bars) = item.split_once(',')?;
                let (sample, bars) = (sample.trim().parse::<i32>().ok()?, bars.trim().parse::<u32>().ok()?);
                if channel >= CHANNELS || bars > MOST_BARS || start + bars > MOST_BARS {
                    return None;
                }
                if sample != SILENCE {
                    place_of(packs, sample)?;
                    if bars == 0 || !song.put(Note { channel, start, bars, sample }) {
                        return None;
                    }
                }
                start += bars;
            }
        }
        Some(song)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn packs() -> Vec<TraxPack> {
        let pack = |(id, first): (i32, i32)| TraxPack {
            id,
            name: format!("Pack {id}"),
            code: format!("sound_set_{id}"),
            color: Color::GREEN,
            samples: (first..first + 9).collect(),
        };
        [(81, 746), (1, 1), (2, 10), (3, 19), (4, 28), (5, 37)].map(pack).into()
    }

    fn note(channel: usize, start: u32, bars: u32, sample: i32) -> Note {
        Note { channel, start, bars, sample }
    }

    #[test]
    fn a_song_is_read_as_it_was_written() {
        let song = Tune { notes: vec![note(0, 0, 4, 10), note(0, 6, 2, 11), note(3, 1, 1, 754)] };
        let text = song.write();
        assert_eq!(text, "1:10,4;0,2;11,2:2:0,1:3:0,1:4:0,1;754,1");
        assert_eq!(Tune::read(&text, &packs()), Some(song));
    }

    #[test]
    fn what_is_not_a_song_is_refused() {
        for text in
            ["", "hello", "1", "1:4", "5:1,1", "0:1,1", "1:700,1", "1:-1,1", "1:1,0", "1:1,4294967295", "1:0,150;1,1", "1:1,2:1:1,2"]
        {
            assert_eq!(Tune::read(text, &packs()), None, "{text}");
        }
    }

    #[test]
    fn notes_never_overlap_and_are_erased_whole() {
        let mut song = Tune::default();
        assert!(song.put(note(0, 2, 4, 1)) && song.put(note(0, 6, 1, 2)) && song.put(note(1, 3, 1, 3)));
        assert!(!song.put(note(0, 5, 1, 4)) && !song.put(note(0, 0, 3, 4)) && !song.put(note(0, MOST_BARS - 1, 2, 4)));
        assert_eq!(song.bars(), 7);
        song.erase(0, 4);
        assert_eq!(song.notes.len(), 2);
    }

    #[test]
    fn a_sample_is_found_in_its_pack() {
        let packs = packs();
        let place = |sample| place_of(&packs, sample).map(|(pack, pad)| (pack.id, pad));
        assert_eq!([1, 18, 746, 700].map(place), [Some((1, 0)), Some((2, 8)), Some((81, 0)), None]);
    }

    #[test]
    fn a_sample_takes_whole_bars() {
        assert_eq!([0.3, 2.0, 2.1, 3.9, 8.0].map(bars_of), [1, 1, 1, 2, 4]);
    }
}
