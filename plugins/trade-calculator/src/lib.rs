mod worth;

use std::collections::{BTreeMap, VecDeque};

use plugins::prelude::*;

use self::worth::{Price, Quote, Row, Side, Verdict, compare, is_credits};

const AT_ONCE: usize = 5;
const PATIENCE: Duration = Duration::from_secs(6);
const COIN: u32 = 16;
const ROW: u32 = 60;
const TALLEST: u32 = 180;

#[plugin]
struct TradeCalculator {
    opens_alone: bool,
    #[default(10)]
    margin: u8,
    #[skip]
    trade: Option<TradeState>,
    #[skip]
    prices: BTreeMap<String, Option<Price>>,
    #[skip]
    waiting: VecDeque<String>,
    #[skip]
    asked: Vec<(String, Duration)>,
}

impl TradeCalculator {
    fn follow(&mut self, trade: TradeState) {
        for furni in trade.mine.furni.iter().chain(&trade.theirs.furni) {
            let code = &furni.class.code;
            let is_asked = self.waiting.contains(code) || self.asked.iter().any(|(asked, _)| asked == code);
            if !is_credits(code) && !is_asked && !self.prices.contains_key(code) {
                self.waiting.push_back(code.clone());
            }
        }
        self.trade = Some(trade);
        self.ask_next();
    }

    fn ask_next(&mut self) {
        while self.asked.len() < AT_ONCE
            && let Some(code) = self.waiting.pop_front()
        {
            Market.ask_prices(&code);
            self.asked.push((code, Clock.open_for()));
        }
    }

    fn finish(&mut self) {
        self.trade = None;
        self.waiting.clear();
        Self::PANEL.close();
    }

    fn sides(&self) -> Option<[Side; 2]> {
        let trade = self.trade.as_ref()?;
        Some([&trade.mine, &trade.theirs].map(|side| Side::of(side, |code| self.quote(code))))
    }

    fn quote(&self, code: &str) -> Quote {
        match self.prices.get(code) {
            Some(Some(price)) => Quote::Known(*price),
            Some(None) => Quote::Unknown,
            None => Quote::Looking,
        }
    }
}

#[events]
impl Events for TradeCalculator {
    fn trade_opened(&mut self, _: &mut TradeOpened) {
        self.prices.clear();
        self.trade = Some(TradeState::default());
        if self.opens_alone {
            Self::PANEL.open();
        }
    }

    fn trade_changed(&mut self, changed: &TradeChanged) {
        self.follow(changed.trade.clone());
    }

    fn trade_completed(&mut self, _: &TradeCompleted) {
        self.finish();
    }

    fn trade_closed(&mut self, _: &TradeClosed) {
        self.finish();
    }

    fn market_prices(&mut self, prices: &MarketPrices) {
        self.asked.retain(|(code, _)| *code != prices.class);
        self.prices.insert(prices.class.clone(), Price::of(prices));
        self.ask_next();
    }
}

fn verdict_box(ui: &mut Ui, verdict: Verdict) {
    match verdict {
        Verdict::Empty => ui.alert(Tone::Info, "Add furni to see what each side is worth"),
        Verdict::Looking => ui.alert(Tone::Info, "Looking for the prices…"),
        Verdict::Incomplete(count) => {
            ui.alert(Tone::Warning, format!("{count} furni without recent sales. The totals leave them out"))
        }
        Verdict::Fair => ui.alert(Tone::Good, "Both sides are worth about the same"),
        Verdict::Gain(credits) => ui.alert(Tone::Good, format!("You get {credits} credits more than you give")),
        Verdict::Loss(credits) => ui.alert(Tone::Danger, format!("You give {credits} credits more than you get")),
    };
}

fn detail(row: &Row) -> String {
    match row.quote {
        Quote::Looking => "Looking for its price…".into(),
        Quote::Unknown => "Without recent sales".into(),
        Quote::Known(price) if price.has_few_sales() => format!("{} each, from few sales", price.each),
        Quote::Known(price) => format!("{} each", price.each),
    }
}

fn coin(ui: &mut Ui) {
    ui.canvas(COIN, COIN, |draw| {
        draw.client_image("pursearea_credits_icon", (0, 0));
    });
}

fn side_box(ui: &mut Ui, title: String, side: &Side) {
    ui.group(title, |ui| {
        if side.is_empty() {
            ui.text("Nothing yet").small();
        }
        if side.credits > 0 {
            ui.text(format!("Credits in coins and bars: {}", side.credits));
        }
        let rows = u32::try_from(side.rows.len()).unwrap_or(u32::MAX);
        if rows == 0 {
            return;
        }
        ui.list(rows.saturating_mul(ROW).min(TALLEST), |ui| {
            for row in &side.rows {
                let total = row.total().map_or_else(|| "?".to_owned(), |total| total.to_string());
                ui.id(&row.code, |ui| {
                    ui.item(format!("{} x {}", row.count, row.name), |ui| {
                        if row.total().is_some() {
                            coin(ui);
                        }
                        ui.text(total).bold();
                    })
                    .detail(detail(row))
                    .icon(Icon::furni(&row.code));
                });
            }
        });
    });
}

#[actions]
impl TradeCalculator {
    /// Gives up on the prices that never arrive.
    #[every(Duration::from_secs(1))]
    fn give_up(&mut self) {
        let now = Clock.open_for();
        let (late, on_time) = self.asked.drain(..).partition(|(_, since)| now.saturating_sub(*since) >= PATIENCE);
        self.asked = on_time;
        let late: Vec<_> = late;
        self.prices.extend(late.into_iter().map(|(code, _)| (code, None)));
        self.ask_next();
    }

    #[panel(Panel::Side, "Trade calculator", if self.trade.is_some())]
    fn summary(&mut self, ui: &mut Ui) {
        let Some([mine, theirs]) = self.sides() else { return };
        verdict_box(ui, compare(&mine, &theirs, self.margin));
        ui.text(format!("You give: {}", mine.total())).bold();
        ui.text(format!("You get: {}", theirs.total())).bold();
        if ui.button("See each furni").clicked() {
            Self::PANEL.open();
        }
    }

    /// Opens what each side of the trade is worth.
    #[window("Trade calculator", width = 340)]
    #[command("trade-value")]
    #[command("calculadora")]
    fn panel(&mut self, ui: &mut Ui) {
        if self.trade.is_none()
            && let Some(trade) = Trade.state()
        {
            self.follow(trade);
        }
        if let Some([mine, theirs]) = self.sides() {
            verdict_box(ui, compare(&mine, &theirs, self.margin));
            side_box(ui, format!("You give: {}", mine.total()), &mine);
            side_box(ui, format!("You get: {}", theirs.total()), &theirs);
            ui.text("In credits, by the average of the sales in the marketplace. For rare furni, ask around too").small();
        } else {
            ui.alert(Tone::Info, "Start a trade to see what each side is worth");
        }
        ui.fold("Options", |ui| {
            ui.toggle("Open this window with each trade", &mut self.opens_alone);
            ui.slider("Difference that is still fair, in %", &mut self.margin, 0..=50);
        });
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    fn offer(name: &str, codes: &[&str], credits: i32) -> TradeSide {
        let class = |code: &str| FurniClass { code: code.into(), name: code.into(), ..Default::default() };
        let furni = codes.iter().zip(1..).map(|(code, id)| TradedFurni { id, class: class(code) }).collect();
        TradeSide { name: name.into(), furni, credits, has_accepted: false }
    }

    fn trades(client: &mut Client<TradeCalculator>, mine: &[&str], theirs: &[&str], credits: i32) {
        let trade = TradeState { mine: offer("Me", mine, 0), theirs: offer("Pip", theirs, credits), is_confirming: false };
        client.happens(TradeChanged { trade });
    }

    fn opens(client: &mut Client<TradeCalculator>) {
        client.happens(TradeOpened::new("Pip".into(), true));
    }

    fn answers(client: &mut Client<TradeCalculator>, class: &str, average: i32) {
        let days = vec![MarketDay { ago: 1, average, sold: if average > 0 { 9 } else { 0 } }];
        client.happens(MarketPrices { name: class.into(), class: class.into(), average, lowest: 7777, offers: 1, days });
    }

    #[test]
    fn a_bad_trade_is_said_in_red_words() {
        let mut client = Client::with(TradeCalculator::default());
        opens(&mut client);
        trades(&mut client, &["throne", "throne"], &["chair"], 50);
        assert!(client.did(|| Market.ask_prices("throne")) && client.did(|| Market.ask_prices("chair")));
        assert!(client.open(TradeCalculator::PANEL).shows("Looking for the prices…"));
        answers(&mut client, "throne", 800);
        answers(&mut client, "chair", 3);
        let mut window = client.open(TradeCalculator::PANEL);
        assert!(window.shows("You give 1547 credits more than you get"));
        assert!(window.shows("You give: 1600") && window.shows("You get: 53") && window.shows("800 each"));
    }

    #[test]
    fn a_furni_without_sales_is_told_and_not_counted() {
        let mut client = Client::with(TradeCalculator::default());
        opens(&mut client);
        trades(&mut client, &["throne"], &["ghost"], 0);
        answers(&mut client, "throne", 800);
        answers(&mut client, "ghost", 0);
        let mut window = client.open(TradeCalculator::PANEL);
        assert!(window.shows("1 furni without recent sales. The totals leave it out") && !window.shows("7777"));
    }

    #[test]
    fn a_price_that_never_arrives_does_not_wait_for_ever() {
        let mut client = Client::with(TradeCalculator::default());
        opens(&mut client);
        trades(&mut client, &["ghost"], &[], 0);
        client.wait(Duration::from_secs(8));
        assert!(client.open(TradeCalculator::PANEL).shows("Without recent sales"));
    }

    #[test]
    fn many_furni_are_asked_a_few_at_a_time_and_only_once() {
        let mut client = Client::with(TradeCalculator::default());
        opens(&mut client);
        let codes = ["a", "b", "c", "d", "e", "f", "g"];
        trades(&mut client, &codes, &codes, 0);
        trades(&mut client, &codes, &codes, 0);
        assert_eq!((client.plugin().asked.len(), client.plugin().waiting.len()), (AT_ONCE, 2));
        for code in codes {
            answers(&mut client, code, 5);
        }
        let asked = client.done().iter().filter(|call| call.contains("ask_prices")).count();
        assert_eq!(asked, codes.len());
        assert!(client.open(TradeCalculator::PANEL).shows("Both sides are worth about the same"));
    }

    #[test]
    fn coins_are_never_asked_for() {
        let mut client = Client::with(TradeCalculator::default());
        opens(&mut client);
        trades(&mut client, &[], &["CF_50_goldbar"], 50);
        assert!(client.plugin().asked.is_empty());
        assert!(client.open(TradeCalculator::PANEL).shows("You get 50 credits more than you give"));
    }

    #[test]
    fn the_summary_is_there_while_the_trade_lasts() {
        let mut client = Client::with(TradeCalculator::default());
        opens(&mut client);
        trades(&mut client, &["throne"], &[], 0);
        answers(&mut client, "throne", 800);
        assert!(!client.is_open(TradeCalculator::PANEL));
        assert!(client.open(TradeCalculator::SUMMARY).shows("You give: 800"));
        client.open(TradeCalculator::SUMMARY).click("See each furni");
        assert!(client.is_open(TradeCalculator::PANEL));
        client.happens(TradeClosed { name: "Pip".into() });
        assert!(client.plugin().trade.is_none() && !client.is_open(TradeCalculator::PANEL));
    }

    #[test]
    fn the_window_opens_alone_only_when_asked() {
        let mut client = Client::with(TradeCalculator { opens_alone: true, ..Default::default() });
        opens(&mut client);
        assert!(client.is_open(TradeCalculator::PANEL));
        client.happens(TradeClosed { name: "Pip".into() });
        client.when(|| Trade.state(), None);
        assert!(client.open(TradeCalculator::PANEL).shows("Start a trade to see what each side is worth"));
    }

    #[test]
    fn a_trade_that_was_already_open_is_followed_too() {
        let mut client = Client::with(TradeCalculator::default());
        let trade = TradeState { mine: offer("Me", &["throne"], 0), ..Default::default() };
        client.when(|| Trade.state(), Some(trade));
        client.command("trade-value");
        assert!(client.did(|| Market.ask_prices("throne")));
        answers(&mut client, "throne", 800);
        assert!(client.open(TradeCalculator::PANEL).shows("You give 800 credits more than you get"));
    }
}
