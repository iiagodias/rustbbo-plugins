use std::ops::Range;

use plugins::prelude::*;

const MOST: usize = 30;
const QUIET: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, Default, PartialEq, Choice)]
enum Highlight {
    #[default]
    #[label("Colour the whole text")]
    WholeText,
    #[label("Underline only the word")]
    OnlyTheWord,
}

struct Mention {
    number: u32,
    time: String,
    name: String,
    text: String,
}

#[plugin]
struct WordAlert {
    #[default(true)]
    is_on: bool,
    #[default(true)]
    my_name: bool,
    words: String,
    #[default(true)]
    rings: bool,
    #[default(Sound::MessageReceived)]
    sound: Sound,
    #[default(true)]
    highlights: bool,
    highlight: Highlight,
    #[default(Color::RED)]
    color: Color,
    #[skip]
    mentions: Vec<Mention>,
    #[skip]
    heard: u32,
    #[skip]
    rang_at: Option<Duration>,
}

fn without_accent(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

fn split_words(text: &str) -> Vec<(Range<usize>, String)> {
    let start = |word: &str| word.as_ptr() as usize - text.as_ptr() as usize;
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let plain = word.to_lowercase().chars().map(without_accent).collect();
            (start(word)..start(word) + word.len(), plain)
        })
        .collect()
}

fn find_phrase(said: &[(Range<usize>, String)], phrase: &str) -> Vec<Range<usize>> {
    let wanted = split_words(phrase);
    if wanted.is_empty() {
        return Vec::new();
    }
    said.windows(wanted.len())
        .filter(|part| part.iter().zip(&wanted).all(|((_, word), (_, other))| word == other))
        .map(|part| part[0].0.start..part[part.len() - 1].0.end)
        .collect()
}

impl WordAlert {
    fn find_calls(&self, text: &str) -> Vec<Range<usize>> {
        let said = split_words(text);
        let mut found: Vec<_> = self.words.split(',').flat_map(|phrase| find_phrase(&said, phrase)).collect();
        if self.my_name
            && let Some(me) = Me.user()
        {
            found.extend(find_phrase(&said, &me.name));
        }
        found.sort_by_key(|part| (part.start, part.end));
        let mut apart: Vec<Range<usize>> = Vec::new();
        for part in found {
            match apart.last_mut() {
                Some(last) if part.start < last.end => last.end = last.end.max(part.end),
                _ => apart.push(part),
            }
        }
        apart
    }

    fn ring(&mut self) {
        let now = Clock.open_for();
        if self.rings && self.rang_at.is_none_or(|before| now.saturating_sub(before) >= QUIET) {
            self.rang_at = Some(now);
            self.sound.play();
        }
    }

    fn remember(&mut self, line: &Line) {
        if self.mentions.len() == MOST {
            self.mentions.remove(0);
        }
        self.heard += 1;
        let now = Clock.now();
        self.mentions.push(Mention {
            number: self.heard,
            time: format!("{:02}:{:02}", now.hour, now.minute),
            name: line.name.clone(),
            text: line.text.clone(),
        });
    }
}

#[events]
impl Events for WordAlert {
    fn chat(&mut self, line: &mut Line) {
        if !self.is_on || line.is_mine || line.speaker != Speaker::User {
            return;
        }
        let mut plain = line.clone();
        plain.forget_color();
        if self.find_calls(&plain.text).is_empty() {
            return;
        }
        self.ring();
        self.remember(&plain);
        if self.highlights && self.highlight == Highlight::WholeText {
            line.forget_color();
            line.text_color = Some(self.color);
        }
    }

    fn text_shown(&mut self, text: &mut ShownText) {
        let is_chat = matches!(text.place, TextPlace::Bubble | TextPlace::History);
        let is_word = self.highlights && self.highlight == Highlight::OnlyTheWord;
        if !self.is_on || !is_word || !is_chat || text.is_mine || text.user_id.is_none() {
            return;
        }
        for part in self.find_calls(&text.text) {
            text.make_clickable(part, WordLook::Underlined).color(self.color);
        }
    }

    fn words_clicked(&mut self) {
        Self::PANEL.open();
    }
}

#[actions]
impl WordAlert {
    /// Opens the words, the sound and the last mentions.
    #[window("Word alert", width = 320)]
    #[command("alert-words")]
    #[command("alerta")]
    fn panel(&mut self, ui: &mut Ui) {
        ui.toggle("Alerts on", &mut self.is_on);
        ui.toggle("When they say my name", &mut self.my_name);
        ui.input("Other words, with commas between them", &mut self.words).placeholder("trade, throne").longest(300);
        ui.separator();
        ui.toggle("Play a sound", &mut self.rings);
        if self.rings && ui.choice("Sound", &mut self.sound).changed() {
            self.sound.play();
        }
        ui.toggle("Highlight the message", &mut self.highlights);
        if self.highlights {
            ui.choice("How", &mut self.highlight);
            ui.color("Colour", &mut self.color);
        }
        ui.separator();
        ui.title("Last mentions");
        if self.mentions.is_empty() {
            ui.text("Nobody has said your words yet");
            return;
        }
        ui.list(120, |ui| {
            for mention in self.mentions.iter().rev() {
                ui.id(mention.number, |ui| ui.text(format!("{} {}: {}", mention.time, mention.name, mention.text)));
            }
        });
        if ui.button("Clear the list").clicked() {
            self.mentions.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    fn listening_for(words: &str) -> Client<WordAlert> {
        Client::with(WordAlert { words: words.into(), ..Default::default() })
    }

    #[test]
    fn a_word_rings_and_is_coloured_and_remembered() {
        let mut client = listening_for("trade, blue throne");
        let line = client.says("Pip", "Who wants a TRADE?");
        assert_eq!(line.text_color, Some(Color::RED));
        assert!(client.did(|| Sound::MessageReceived.play()));
        assert!(client.open(WordAlert::PANEL).shows("Pip: Who wants a TRADE?"));
        assert!(client.says("Pip", "a blue throne!").text_color.is_some());
        assert!(client.says("Pip", "a blue sofa").text_color.is_none());
    }

    #[test]
    fn only_whole_words_count_and_accents_do_not() {
        let mut client = listening_for("ana, promoção");
        assert!(client.says("Pip", "banana").text_color.is_none());
        assert!(client.says("Pip", "oi, Ana!").text_color.is_some());
        assert!(client.says("Pip", "tem PROMOCAO hoje").text_color.is_some());
    }

    #[test]
    fn my_name_counts_only_when_i_want() {
        let mut client = listening_for("");
        let call = format!("hi {}", client.me().name);
        assert!(client.says("Pip", &call).text_color.is_some());
        client.open(WordAlert::PANEL).toggle("When they say my name");
        assert!(client.says("Pip", &call).text_color.is_none());
    }

    #[test]
    fn no_words_and_empty_commas_never_match() {
        let mut client = listening_for(" , ,");
        client.says("Pip", "hello, there");
        assert!(client.plugin().mentions.is_empty());
    }

    #[test]
    fn the_sound_waits_but_every_mention_is_kept() {
        let mut client = listening_for("trade");
        let rings = |client: &mut Client<WordAlert>| {
            client.says("Pip", "trade");
            client.plugin().rang_at
        };
        let first = rings(&mut client);
        assert_eq!(rings(&mut client), first);
        client.wait(Duration::from_secs(4));
        assert_ne!(rings(&mut client), first);
        assert_eq!(client.plugin().mentions.len(), 3);
    }

    #[test]
    fn the_list_has_a_limit() {
        let mut client = listening_for("trade");
        for _ in 0..MOST + 5 {
            client.says("Pip", "trade");
        }
        assert_eq!(client.plugin().mentions.len(), MOST);
    }

    #[test]
    fn turned_off_it_does_nothing() {
        let mut client = listening_for("trade");
        client.open(WordAlert::PANEL).toggle("Alerts on");
        assert!(client.says("Pip", "trade").text_color.is_none());
        assert!(client.plugin().mentions.is_empty());
    }

    fn underlining(words: &str) -> Client<WordAlert> {
        Client::with(WordAlert { words: words.into(), highlight: Highlight::OnlyTheWord, ..Default::default() })
    }

    fn shown_by_pip(text: &str) -> ShownText {
        let mut shown = ShownText::said("Pip", text);
        shown.user_id = Some(7);
        shown
    }

    fn underlined(client: &mut Client<WordAlert>, text: &str) -> Vec<String> {
        let shown = client.reads(shown_by_pip(text));
        assert!(shown.clickable.iter().all(|part| part.color == Some(Color::RED)));
        shown.clickable.iter().map(|part| shown.text[part.start..part.end].to_owned()).collect()
    }

    #[test]
    fn only_the_word_is_underlined_when_i_choose_it() {
        assert!(underlined(&mut listening_for("throne"), "a throne").is_empty());
        let mut client = underlining("promoção, blue throne, throne");
        assert_eq!(underlined(&mut client, "é PROMOÇÃO! a Blue throne, a throne"), ["PROMOÇÃO", "Blue throne", "throne"]);
        assert!(underlined(&mut client, "thrones").is_empty());
        assert!(client.says("Pip", "a throne").text_color.is_none());
        assert_eq!(client.plugin().mentions.len(), 1);
    }

    #[test]
    fn my_lines_and_other_texts_are_not_underlined() {
        let mut client = underlining("throne");
        let mut mine = shown_by_pip("throne");
        mine.is_mine = true;
        let mut motto = shown_by_pip("throne");
        motto.place = TextPlace::Motto;
        assert!(client.reads(mine).clickable.is_empty());
        assert!(client.reads(motto).clickable.is_empty());
    }

    #[test]
    fn the_colour_of_the_line_is_not_a_word() {
        let mut client = listening_for("red");
        assert!(client.says("Pip", "@red@hello").text_color.is_none());
    }
}
