use std::collections::BTreeMap;

use plugins::prelude::*;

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

/// What the marketplace says of a furni.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Price {
    /// What it has cost these last days, when somebody bought one.
    pub usual: Option<i32>,
    /// The cheapest one now, when there is one.
    pub cheapest: Option<i32>,
}

impl Price {
    pub fn of(prices: &MarketPrices) -> Self {
        Self {
            usual: (prices.average > 0).then_some(prices.average),
            cheapest: (prices.offers > 0 && prices.lowest > 0).then_some(prices.lowest),
        }
    }

    pub fn is_up_to(self, most: i32) -> bool {
        self.cheapest.is_some_and(|cheapest| cheapest <= most)
    }
}

/// What is known of the furni that are watched, while the client is open.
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

    /// Writes down a price, and gives it back when the player has to know it.
    pub fn hear(&mut self, watch: &Watch, price: Price) -> Option<i32> {
        self.prices.insert(watch.code.clone(), price);
        let Some(cheapest) = price.cheapest.filter(|_| price.is_up_to(watch.most)) else {
            self.told.remove(&watch.code);
            return None;
        };
        let before = self.told.insert(watch.code.clone(), cheapest);
        before
            .is_none_or(|before| cheapest < before)
            .then_some(cheapest)
    }

    pub fn forget(&mut self, code: &str) {
        self.asked.remove(code);
        self.prices.remove(code);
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
            usual: None,
            cheapest: Some(cheapest),
        }
    }

    #[test]
    fn the_cheapest_only_counts_while_there_are_offers() {
        let prices = |average, lowest, offers| MarketPrices {
            name: "Throne".into(),
            class: "throne".into(),
            average,
            lowest,
            offers,
            days: Vec::new(),
        };
        assert_eq!(
            Price::of(&prices(50, 40, 2)),
            Price {
                usual: Some(50),
                cheapest: Some(40)
            }
        );
        assert_eq!(Price::of(&prices(0, 40, 0)), Price::default());
        assert!(at(40).is_up_to(40) && !at(41).is_up_to(40) && !Price::default().is_up_to(40));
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
}
