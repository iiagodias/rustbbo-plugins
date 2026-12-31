mod price;
mod watch;

use plugins::prelude::*;

use self::price::{Price, is_credits, is_lent};
use self::watch::{Lookout, REST, Watch};

/// How long a price is good for the information of a furni, and how long it can take to arrive.
const FRESH: Duration = Duration::from_secs(600);
const PATIENCE: Duration = Duration::from_secs(6);
const COIN: u32 = 16;

const MOST_WATCHES: usize = 20;
const DEAREST: i32 = 1_000_000;
const SHORTEST_SEARCH: usize = 2;
const MOST_FOUND: usize = 20;
const ROW: u32 = 64;
const BUTTON: u32 = 34;
const TALLEST: u32 = 256;

/// The text of the hotel with the name of its marketplace, and the name where there is no such text.
const MARKETPLACE: &str = "shop.marketplace.title";
const PLAIN_MARKETPLACE: &str = "marketplace";

/// How wide the name of a furni is in its card, so that the fields of all are in line.
const NAME: u32 = 158;

/// The colours of the card of an alert and of its border.
const WAITING: (u32, u32) = (0xFFFFFF, 0xB4B4B0);
const BARGAIN: (u32, u32) = (0xDDF3D3, 0x4C9A2A);

/// The sounds of the client that do for an alert.
#[derive(Clone, Copy, Debug, Default, PartialEq, Choice)]
enum Ring {
    #[default]
    Coins,
    Duckets,
    #[label("Cuckoo clock")]
    Cuckoo,
    Countdown,
    Victory,
    Message,
    Respect,
}

impl Ring {
    fn play(self) {
        match self {
            Self::Coins => Sound::Credits,
            Self::Duckets => Sound::Duckets,
            Self::Cuckoo => Sound::CuckooClock,
            Self::Countdown => Sound::GameCountdown,
            Self::Victory => Sound::GameWon,
            Self::Message => Sound::MessageReceived,
            Self::Respect => Sound::Respect,
        }
        .play();
    }
}

/// The alert the player is about to create.
struct Draft {
    class: FurniClass,
    /// The most the player would pay, as it is written. A field for numbers would not say it until it is left.
    most: String,
    price: Option<Price>,
}

impl Draft {
    fn most(&self) -> Option<i32> {
        self.most
            .trim()
            .parse()
            .ok()
            .filter(|most| (1..=DEAREST).contains(most))
    }

    /// Writes down its price, and offers it as the most to pay when nothing is written yet.
    fn hear(&mut self, price: Price) {
        self.price = Some(price);
        if self.most.is_empty()
            && let Some(first) = price.usual.or(price.cheapest)
        {
            self.most = first.to_string();
        }
    }
}

#[plugin]
struct MarketWatch {
    watches: Vec<Watch>,
    #[default(true)]
    rings: bool,
    ring: Ring,
    #[skip]
    lookout: Lookout,
    #[skip]
    words: String,
    #[skip]
    found: Vec<FurniClass>,
    #[skip]
    draft: Option<Draft>,
    /// The page of the shop with the marketplace, once it is known.
    #[skip]
    page: Option<i32>,
    /// Whether the page has to open when it is known.
    #[skip]
    is_page_asked: bool,
}

impl MarketWatch {
    /// Opens the marketplace of the client with the name of a furni ready to paste. The client gives what `Market.ask` finds only to
    /// the plugin, so the page cannot be searched from here.
    fn show_marketplace(&mut self, name: &str) {
        Clipboard.write(name);
        Notifications.show(format!("{name} copied. Paste it in Advanced"));
        match self.page {
            Some(page) => Shop.open(page),
            None => {
                self.is_page_asked = true;
                Shop.ask_pages();
            }
        }
    }

    /// Asks for a price, unless what is known is not that old.
    fn ask(&mut self, code: &str, age: Duration) {
        if self.lookout.is_old(code, age, Clock.open_for()) {
            Market.ask_prices(code);
        }
    }

    fn choose(&mut self, class: FurniClass) {
        self.ask(&class.code, REST);
        self.words.clear();
        self.found.clear();
        let watch = self.watches.iter().find(|watch| watch.code == class.code);
        let most = watch.map_or_else(String::new, |watch| watch.most.to_string());
        let price = self.lookout.price(&class.code);
        let mut draft = Draft {
            class,
            most,
            price: None,
        };
        if let Some(price) = price {
            draft.hear(price);
        }
        self.draft = Some(draft);
    }

    fn price_of(&mut self, ui: &mut Ui, code: &str) {
        self.ask(code, FRESH);
        let waited = self.lookout.waited(code, Clock.open_for());
        match self.lookout.price(code) {
            Some(price) => price_box(ui, price),
            None if waited.is_some_and(|waited| waited < PATIENCE) => {
                ui.text("Looking for its price…").small();
            }
            None => {
                ui.text("The marketplace does not say its price").small();
            }
        }
    }

    fn is_watched(&self, code: &str) -> bool {
        self.watches.iter().any(|watch| watch.code == code)
    }

    /// Adds the alert, or changes the price of the one there was.
    fn create(&mut self, class: FurniClass, most: i32) {
        self.lookout.forget(&class.code);
        self.watches.retain(|watch| watch.code != class.code);
        self.watches.push(Watch {
            code: class.code,
            name: class.name,
            most,
        });
    }

    fn bargains(&self) -> usize {
        let is_bargain = |watch: &&Watch| {
            self.lookout
                .price(&watch.code)
                .is_some_and(|price| price.is_up_to(watch.most))
        };
        self.watches.iter().filter(is_bargain).count()
    }

    fn search_box(&mut self, ui: &mut Ui) {
        if ui
            .input("Furni", &mut self.words)
            .placeholder("Look for a furni by its name")
            .changed()
        {
            let is_enough = self.words.trim().chars().count() >= SHORTEST_SEARCH;
            self.found = if is_enough {
                FurniClass::search(self.words.trim())
            } else {
                Vec::new()
            };
            self.found.truncate(MOST_FOUND);
        }
        if self.found.is_empty() {
            return;
        }
        let mut chosen = None;
        ui.list(height_of(self.found.len()), |ui| {
            for class in &self.found {
                ui.id(&class.code, |ui| {
                    ui.item(&class.name, |ui| {
                        if ui.button("Choose").clicked() {
                            chosen = Some(class.clone());
                        }
                    })
                    .icon(Icon::furni(&class.code));
                });
            }
        });
        if let Some(class) = chosen {
            self.choose(class);
        }
    }

    fn draft_box(&mut self, ui: &mut Ui) {
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let is_full = self.watches.len() >= MOST_WATCHES && !self.is_watched(&draft.class.code);
        let (mut is_done, mut is_left) = (false, false);
        ui.group("New alert", |ui| {
            ui.item(&draft.class.name, |_| ())
                .detail(told(draft.price))
                .icon(Icon::furni(&draft.class.code));
            let is_wrong = !draft.most.is_empty() && draft.most().is_none();
            ui.input("Tell me when it costs up to", &mut draft.most)
                .placeholder("Credits")
                .longest(7)
                .error_if(is_wrong, "Write a number from 1 to 1000000");
            if is_full {
                ui.alert(Tone::Warning, "You have 20 alerts. Remove one first");
            }
            ui.row(|ui| {
                ui.enabled(draft.most().is_some() && !is_full, |ui| {
                    is_done = ui.button("Create alert").main().clicked()
                });
                is_left = ui.button("Cancel").clicked();
            });
        });
        if let Some(most) = draft.most().filter(|_| is_done) {
            self.create(draft.class, most);
        } else if !is_left {
            self.draft = Some(draft);
        }
    }

    fn watch_list(&mut self, ui: &mut Ui) {
        let (mut gone, mut sought) = (None, None);
        let buttons = u32::try_from(self.bargains()).unwrap_or(0) * BUTTON;
        ui.list(
            (height_of(self.watches.len()) + buttons).min(TALLEST),
            |ui| {
                for watch in &mut self.watches {
                    let price = self.lookout.price(&watch.code);
                    let is_bargain = price.is_some_and(|price| price.is_up_to(watch.most));
                    let (color, border) = if is_bargain { BARGAIN } else { WAITING };
                    ui.id(watch.code.clone(), |ui| {
                        // The style of a `ui.item` with a field paints the field, so the card is a box.
                        ui.boxed(|ui| {
                            ui.row(|ui| {
                                ui.furni_icon(&watch.code);
                                ui.boxed(|ui| {
                                    ui.text(&watch.name).bold();
                                    ui.text(told(price)).small();
                                })
                                .color(Color::of(color))
                                .width(NAME)
                                .padding(0);
                                ui.number("", &mut watch.most, 1..=DEAREST)
                                    .tip("Tell me when it costs up to");
                                if ui.link("Remove").clicked() {
                                    gone = Some(watch.code.clone());
                                }
                            });
                            if is_bargain && ui.button("Look for it in the marketplace").clicked() {
                                sought = Some(watch.name.clone());
                            }
                        })
                        .color(Color::of(color))
                        .border(Color::of(border))
                        .round(6);
                    });
                }
            },
        );
        if let Some(code) = gone {
            self.watches.retain(|watch| watch.code != code);
            self.lookout.forget(&code);
        }
        if let Some(name) = sought {
            self.show_marketplace(&name);
        }
    }
}

fn coin(ui: &mut Ui) {
    ui.canvas(COIN, COIN, |draw| {
        draw.client_image("pursearea_credits_icon", (0, 0));
    });
}

fn price_box(ui: &mut Ui, price: Price) {
    if let Some(usual) = price.usual {
        ui.row(|ui| {
            coin(ui);
            ui.text(usual).bold();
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

/// The page of the marketplace: the one with its name, or the first of those inside when it is a whole section.
fn marketplace_of(pages: &ShopPages) -> Option<i32> {
    let name = Hotel.text(MARKETPLACE).unwrap_or_default();
    let named = |name: &str| pages.named(name).first().map(|page| page.id);
    let found = Some(name.trim())
        .filter(|name| !name.is_empty())
        .and_then(named)
        .or_else(|| named(PLAIN_MARKETPLACE))?;
    let inside = pages.pages.iter().find(|page| page.parent == Some(found));
    Some(inside.map_or(found, |page| page.id))
}

fn height_of(rows: usize) -> u32 {
    u32::try_from(rows)
        .unwrap_or(u32::MAX)
        .saturating_mul(ROW)
        .min(TALLEST)
}

fn told(price: Option<Price>) -> String {
    match price {
        None => "Looking for its price…".into(),
        Some(Price {
            cheapest: Some(cheapest),
            usual: Some(usual),
            ..
        }) => format!("Now {cheapest}c, usually {usual}c"),
        Some(Price {
            cheapest: Some(cheapest),
            usual: None,
            ..
        }) => format!("Now {cheapest}c"),
        Some(Price {
            cheapest: None,
            usual: Some(usual),
            ..
        }) => format!("None for sale, usually {usual}c"),
        Some(Price {
            cheapest: None,
            usual: None,
            ..
        }) => "None for sale".into(),
    }
}

#[events]
impl Events for MarketWatch {
    fn shop_pages(&mut self, pages: &ShopPages) {
        if !std::mem::take(&mut self.is_page_asked) {
            return;
        }
        self.page = marketplace_of(pages);
        match self.page {
            Some(page) => Shop.open(page),
            None => Notifications.show("The shop has no marketplace now"),
        }
    }

    fn market_prices(&mut self, prices: &MarketPrices) {
        let price = Price::of(prices);
        self.lookout.learn(&prices.class, price);
        if let Some(draft) = self
            .draft
            .as_mut()
            .filter(|draft| draft.class.code == prices.class)
        {
            draft.hear(price);
        }
        let Some(watch) = self.watches.iter().find(|watch| watch.code == prices.class) else {
            return;
        };
        if let Some(cheapest) = self.lookout.hear(watch, price) {
            let text = format!("{} for {cheapest}c in the marketplace", watch.name);
            Notifications.show_with(text, NotificationPicture::Image(image!("icon.png")));
            if self.rings {
                self.ring.play();
            }
        }
    }
}

#[actions]
impl MarketWatch {
    /// Looks at one furni each time, so that the hotel is never asked for many at once.
    #[every(Duration::from_secs(5))]
    fn look(&mut self) {
        if let Some(code) = self.lookout.next(&self.watches, Clock.open_for()) {
            Market.ask_prices(&code);
        }
    }

    /// What the furni that is selected is worth, and the bell of its alert. One of the Builders Club has no price, but the player can
    /// want one of their own.
    #[panel(Panel::Furni, "Marketplace", if !is_credits(&furni.class.code))]
    fn about(&mut self, ui: &mut Ui, furni: Furni) {
        if !is_lent(&furni) {
            self.price_of(ui, &furni.class.code);
        }
        let words = if self.is_watched(&furni.class.code) {
            "Change alert"
        } else {
            "Create alert"
        };
        if ui
            .button(words)
            .icon(image!("bell.png"))
            .tip("Tells you when somebody sells it for the price you want")
            .clicked()
        {
            self.choose(furni.class);
            Self::PANEL.open();
        }
    }

    /// Opens your alerts of the marketplace.
    #[window("Marketplace alert", width = 380)]
    #[toolbar("icon.png", "Marketplace alert", count = self.bargains())]
    #[command("market-alert")]
    #[command("alerta-feira")]
    #[command("alerta-mercadillo")]
    fn panel(&mut self, ui: &mut Ui) {
        if self.draft.is_some() {
            self.draft_box(ui);
        } else {
            self.search_box(ui);
        }
        ui.title("Your alerts");
        if self.watches.is_empty() {
            ui.text("None yet. Look for a furni to create the first one")
                .small();
        } else {
            self.watch_list(ui);
        }
        ui.toggle("Play a sound with each alert", &mut self.rings);
        if self.rings {
            ui.row(|ui| {
                let is_new = ui.choice("Sound", &mut self.ring).changed();
                if ui.button("Listen").clicked() || is_new {
                    self.ring.play();
                }
            });
        }
        if ui.button("Open the shop").clicked() {
            Page::Catalog.open();
        }
    }
}

#[cfg(test)]
mod tests;
