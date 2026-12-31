use std::collections::BTreeMap;

use plugins::prelude::*;

use crate::price::Price;

/// How long the same furni is left alone after asking for it.
pub const REST: Duration = Duration::from_secs(60);

/// A furni the player waits for.
#[saved]
pub struct Watch {
    pub code: String,
    pub name: String,
    /// The most the player would pay, in credits.
    pub most: i32,
}

/// What is known of the furni that were clicked or are watched, while the client is open.
#[derive(Debug, Default)]
pub struct Lookout {
    asked: BTreeMap<String, Duration>,
    prices: BTreeMap<String, Price>,
    /// The last price the player was told of each one.
    told: BTreeMap<String, i32>,
}

impl Lookout {
    pub fn price(&self, code: &str) -> Option<Price> {
        self.prices.get(code).copied()
    }

    pub fn learn(&mut self, code: &str, price: Price) {
        self.prices.insert(code.to_owned(), price);
    }

    /// How long ago the hotel was asked for it.
    pub fn waited(&self, code: &str, now: Duration) -> Option<Duration> {
        self.asked.get(code).map(|&since| now.saturating_sub(since))
    }

    /// Whether to ask for it again, when what is known is older than this. If so, it counts as asked from now on.
    pub fn is_old(&mut self, code: &str, age: Duration, now: Duration) -> bool {
        let is_old = self.waited(code, now).is_none_or(|waited| waited >= age);
        if is_old {
            self.asked.insert(code.to_owned(), now);
        }
        is_old
    }

    /// The furni that has waited longest, when its rest is over. It counts as asked from now on.
    pub fn next(&mut self, watches: &[Watch], now: Duration) -> Option<String> {
        let is_due =
            |since: Option<&Duration>| since.is_none_or(|&since| now.saturating_sub(since) >= REST);
        let waiting = watches
            .iter()
            .map(|watch| (self.asked.get(&watch.code), &watch.code))
            .filter(|(since, _)| is_due(*since));
        let code = waiting.min_by_key(|(since, _)| *since)?.1.clone();
        self.asked.insert(code.clone(), now);
        Some(code)
    }

    /// Gives the price back when the player has to know it.
    pub fn hear(&mut self, watch: &Watch, price: Price) -> Option<i32> {
        let Some(cheapest) = price.cheapest.filter(|_| price.is_up_to(watch.most)) else {
            self.told.remove(&watch.code);
            return None;
        };
        let before = self.told.insert(watch.code.clone(), cheapest);
        before
            .is_none_or(|before| cheapest < before)
            .then_some(cheapest)
    }

    /// Starts again with a furni: it is asked for soon, and its price is told again.
    pub fn forget(&mut self, code: &str) {
        self.asked.remove(code);
        self.told.remove(code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watch(code: &str, most: i32) -> Watch {
        Watch {
            code: code.into(),
            name: code.into(),
            most,
        }
    }

    fn at(cheapest: i32) -> Price {
        Price {
            cheapest: Some(cheapest),
            ..Default::default()
        }
    }

    #[test]
    fn each_price_is_told_once_and_a_cheaper_one_again() {
        let (mut lookout, throne) = (Lookout::default(), watch("throne", 100));
        let told: Vec<_> = [120, 100, 100, 100, 90, 95]
            .map(|price| lookout.hear(&throne, at(price)))
            .into();
        assert_eq!(told, [None, Some(100), None, None, Some(90), None]);
    }

    #[test]
    fn a_price_that_went_away_is_told_when_it_comes_back() {
        let (mut lookout, throne) = (Lookout::default(), watch("throne", 100));
        assert_eq!(lookout.hear(&throne, at(90)), Some(90));
        assert_eq!(lookout.hear(&throne, Price::default()), None);
        assert_eq!(lookout.hear(&throne, at(95)), Some(95));
    }

    #[test]
    fn they_take_turns_and_rest_a_minute() {
        let (mut lookout, watches) = (Lookout::default(), [watch("a", 1), watch("b", 1)]);
        let mut next = |second| lookout.next(&watches, Duration::from_secs(second));
        assert_eq!(next(0).as_deref(), Some("a"));
        assert_eq!(next(5).as_deref(), Some("b"));
        assert_eq!(next(59), None);
        assert_eq!(next(65).as_deref(), Some("a"));
        assert_eq!(next(70).as_deref(), Some("b"));
    }

    #[test]
    fn what_was_just_asked_is_not_asked_again() {
        let (mut lookout, watches) = (Lookout::default(), [watch("throne", 1)]);
        let at = Duration::from_secs;
        assert!(lookout.is_old("throne", REST, at(0)) && !lookout.is_old("throne", REST, at(59)));
        assert_eq!(lookout.next(&watches, at(59)), None);
        assert_eq!(lookout.next(&watches, at(60)).as_deref(), Some("throne"));
        assert!(!lookout.is_old("throne", REST, at(61)));
    }
}
