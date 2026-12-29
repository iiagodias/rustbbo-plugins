use plugins::prelude::*;

pub const CHANNELS: usize = 4;
pub const MOST_BARS: u32 = 150;
pub const BAR_SECONDS: f32 = 2.0;
const PADS: i32 = 9;
const NUMBERED_PACKS: i32 = 72;
const SPECIAL_PACKS: [(i32, i32); 2] = [(80, 737), (81, 746)];
const SILENCE: i32 = 0;
const ROUND_UP: f32 = 0.875;

pub fn packs() -> impl Iterator<Item = i32> {
    (1..=NUMBERED_PACKS).chain(SPECIAL_PACKS.map(|(pack, _)| pack))
}

pub fn sample_of(pack: i32, pad: i32) -> i32 {
    let first = SPECIAL_PACKS.iter().find(|(special, _)| *special == pack).map_or((pack - 1) * PADS + 1, |(_, first)| *first);
    first + pad
}

pub fn place_of(sample: i32) -> Option<(i32, i32)> {
    let special = SPECIAL_PACKS.iter().find(|(_, first)| (*first..first + PADS).contains(&sample));
    match special {
        Some((pack, first)) => Some((*pack, sample - first)),
        None if (1..=NUMBERED_PACKS * PADS).contains(&sample) => Some(((sample - 1) / PADS + 1, (sample - 1) % PADS)),
        None => None,
    }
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

    pub fn read(text: &str) -> Option<Self> {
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
                    place_of(sample)?;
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
mod tests {
    use super::*;

    fn note(channel: usize, start: u32, bars: u32, sample: i32) -> Note {
        Note { channel, start, bars, sample }
    }

    #[test]
    fn a_song_is_read_as_it_was_written() {
        let song = Tune { notes: vec![note(0, 0, 4, 10), note(0, 6, 2, 11), note(3, 1, 1, 754)] };
        let text = song.write();
        assert_eq!(text, "1:10,4;0,2;11,2:2:0,1:3:0,1:4:0,1;754,1");
        assert_eq!(Tune::read(&text), Some(song));
    }

    #[test]
    fn what_is_not_a_song_is_refused() {
        for text in
            ["", "hello", "1", "1:4", "5:1,1", "0:1,1", "1:700,1", "1:-1,1", "1:1,0", "1:1,4294967295", "1:0,150;1,1", "1:1,2:1:1,2"]
        {
            assert_eq!(Tune::read(text), None, "{text}");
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
    fn every_pad_has_its_own_sample() {
        for pack in packs() {
            for pad in 0..PADS {
                assert_eq!(place_of(sample_of(pack, pad)), Some((pack, pad)));
            }
        }
        assert_eq!([sample_of(1, 0), sample_of(72, 8), sample_of(80, 1)], [1, 648, 738]);
        assert_eq!(place_of(700), None);
    }

    #[test]
    fn a_sample_takes_whole_bars() {
        assert_eq!([0.3, 2.0, 2.1, 3.9, 8.0].map(bars_of), [1, 1, 1, 2, 4]);
    }
}
