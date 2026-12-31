mod price;

use std::collections::BTreeMap;

use plugins::prelude::*;

use self::price::{Price, is_sold};

const PATIENCE: Duration = Duration::from_secs(6);
const FRESH: Duration = Duration::from_secs(600);
const COIN: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Answer {
    Asked,
    Told(Price),
}

#[plugin]
struct FurniPrices {
    /// What is known of each kind of furni, and since when.
    #[skip]
    known: BTreeMap<String, (Answer, Duration)>,
}

impl FurniPrices {
    /// What is known now. It asks the hotel the first time, and again when the price is old.
    fn look_up(&mut self, code: &str) -> (Answer, Duration) {
        let now = Clock.open_for();
        if let Some(&(answer, since)) = self.known.get(code)
            && now.saturating_sub(since) < FRESH
        {
            return (answer, now.saturating_sub(since));
        }
        Market.ask_prices(code);
        self.known.insert(code.to_owned(), (Answer::Asked, now));
        (Answer::Asked, Duration::ZERO)
    }
}

#[events]
impl Events for FurniPrices {
    fn market_prices(&mut self, prices: &MarketPrices) {
        self.known.insert(
            prices.class.clone(),
            (Answer::Told(Price::of(prices)), Clock.open_for()),
        );
    }
}

fn coin(ui: &mut Ui) {
    ui.canvas(COIN, COIN, |draw| {
        draw.client_image("pursearea_credits_icon", (0, 0));
    });
}

fn price_box(ui: &mut Ui, price: Price) {
    if let Some(paid) = price.paid {
        ui.row(|ui| {
            coin(ui);
            ui.text(paid).bold();
        });
        if price.has_few_sales() {
            ui.text("From few sales").small();
        }
    } else {
        ui.text("Without recent sales");
    }
    match price.cheapest {
        Some(cheapest) => ui
            .text(format!("{} for sale, from {cheapest}", price.offers))
            .small(),
        None => ui.text("None for sale now").small(),
    };
}

#[actions]
impl FurniPrices {
    #[panel(Panel::Furni, "Marketplace", if is_sold(&furni))]
    fn price(&mut self, ui: &mut Ui, furni: Furni) {
        match self.look_up(&furni.class.code) {
            (Answer::Told(price), _) => price_box(ui, price),
            (Answer::Asked, waited) if waited < PATIENCE => {
                ui.text("Looking for its price…").small();
            }
            (Answer::Asked, _) => {
                ui.text("The marketplace does not say its price").small();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    fn furni(code: &str, number: i32) -> Furni {
        let class = FurniClass {
            code: code.into(),
            name: code.into(),
            ..Default::default()
        };
        Furni {
            id: number.into(),
            class,
            ..Default::default()
        }
    }

    fn answers(client: &mut Client<FurniPrices>, class: &str, average: i32, offers: i32) {
        let days = vec![MarketDay {
            ago: 1,
            average,
            sold: if average > 0 { 9 } else { 0 },
        }];
        client.happens(MarketPrices {
            name: class.into(),
            class: class.into(),
            average,
            lowest: 700,
            offers,
            days,
        });
    }

    fn asked(client: &Client<FurniPrices>) -> usize {
        client
            .done()
            .iter()
            .filter(|call| call.contains("ask_prices"))
            .count()
    }

    #[test]
    fn the_information_of_a_furni_says_its_price() {
        let mut client = Client::with(FurniPrices::default());
        assert!(
            client
                .open_on(FurniPrices::PRICE, &furni("throne", 7))
                .shows("Looking for its price…")
        );
        assert!(client.did(|| Market.ask_prices("throne")));
        answers(&mut client, "throne", 800, 3);
        let mut panel = client.open_on(FurniPrices::PRICE, &furni("throne", 7));
        assert!(
            panel.shows("800")
                && panel.shows("3 for sale, from 700")
                && !panel.shows("From few sales")
        );
    }

    #[test]
    fn a_furni_nobody_buys_or_sells_says_so() {
        let mut client = Client::with(FurniPrices::default());
        client.open_on(FurniPrices::PRICE, &furni("ghost", 7));
        answers(&mut client, "ghost", 0, 0);
        let mut panel = client.open_on(FurniPrices::PRICE, &furni("ghost", 7));
        assert!(
            panel.shows("Without recent sales")
                && panel.shows("None for sale now")
                && !panel.shows("700")
        );
    }

    #[test]
    fn a_price_is_asked_once_until_it_is_old() {
        let mut client = Client::with(FurniPrices::default());
        client.open_on(FurniPrices::PRICE, &furni("throne", 7));
        answers(&mut client, "throne", 800, 3);
        client.open_on(FurniPrices::PRICE, &furni("throne", 8));
        assert_eq!(asked(&client), 1);
        client.wait(FRESH);
        client.open_on(FurniPrices::PRICE, &furni("throne", 8));
        assert_eq!(asked(&client), 2);
    }

    #[test]
    fn a_price_that_never_arrives_does_not_wait_for_ever() {
        let mut client = Client::with(FurniPrices::default());
        client.open_on(FurniPrices::PRICE, &furni("poster5", 7));
        client.wait(PATIENCE);
        assert!(
            client
                .open_on(FurniPrices::PRICE, &furni("poster5", 7))
                .shows("The marketplace does not say its price")
        );
        assert_eq!(asked(&client), 1);
    }
}
