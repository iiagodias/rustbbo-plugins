use plugins::testing::Client;

use super::*;

fn class(code: &str, name: &str) -> FurniClass {
    FurniClass {
        code: code.into(),
        name: name.into(),
        ..Default::default()
    }
}

fn answers(client: &mut Client<MarketWatch>, code: &str, lowest: i32, offers: i32) {
    client.happens(MarketPrices {
        name: code.into(),
        class: code.into(),
        average: 100,
        lowest,
        offers,
        days: Vec::new(),
    });
}

fn watching(most: i32) -> Client<MarketWatch> {
    let watches = vec![Watch {
        code: "throne".into(),
        name: "Throne".into(),
        most,
    }];
    Client::with(MarketWatch {
        watches,
        ..Default::default()
    })
}

fn notices(client: &Client<MarketWatch>) -> usize {
    client
        .done()
        .iter()
        .filter(|call| call.contains("Notifications.show_with"))
        .count()
}

#[test]
fn an_alert_is_created_from_a_search() {
    let mut client = Client::with(MarketWatch::default());
    client.when(
        || FurniClass::search("thr"),
        vec![class("throne", "Throne")],
    );
    client.command("market-alert");
    client
        .open(MarketWatch::PANEL)
        .write("Furni", "thr")
        .click("Choose");
    assert!(client.did(|| Market.ask_prices("throne")));
    answers(&mut client, "throne", 120, 2);
    let mut window = client.open(MarketWatch::PANEL);
    assert!(window.shows("Now 120c, usually 100c"));
    window.write("Tell me when it costs up to", "many");
    assert!(window.shows("Write a number from 1 to 1000000") && !window.is_enabled("Create alert"));
    window
        .write("Tell me when it costs up to", "80")
        .click("Create alert");
    let watches = &client.plugin().watches;
    assert_eq!(
        (watches.len(), watches[0].code.as_str(), watches[0].most),
        (1, "throne", 80)
    );
}

#[test]
fn a_bargain_is_told_once_with_a_sound() {
    let mut client = watching(100);
    answers(&mut client, "throne", 120, 2);
    assert_eq!(notices(&client), 0);
    answers(&mut client, "throne", 90, 2);
    answers(&mut client, "throne", 90, 2);
    assert_eq!((notices(&client), client.plugin().bargains()), (1, 1));
    assert!(client.did(|| Sound::Credits.play()));
}

#[test]
fn without_the_sound_only_the_notification_is_shown() {
    let watches = vec![Watch {
        code: "throne".into(),
        name: "Throne".into(),
        most: 100,
    }];
    let mut client = Client::with(MarketWatch {
        watches,
        rings: false,
        ..Default::default()
    });
    answers(&mut client, "throne", 90, 2);
    assert_eq!(notices(&client), 1);
    assert!(!client.did(|| Sound::Credits.play()));
}

#[test]
fn the_hotel_is_asked_once_a_minute_for_each_furni() {
    let mut client = watching(100);
    client.wait(Duration::from_secs(50));
    let asked = |client: &Client<MarketWatch>| {
        client
            .done()
            .iter()
            .filter(|call| call.contains("ask_prices"))
            .count()
    };
    assert_eq!(asked(&client), 1);
    client.wait(Duration::from_secs(20));
    assert_eq!(asked(&client), 2);
}

#[test]
fn an_alert_is_removed_and_the_others_stay_after_a_restart() {
    let mut client = watching(100);
    client.restart();
    assert_eq!(client.plugin().watches.len(), 1);
    client.open(MarketWatch::PANEL).click("Remove");
    assert!(client.plugin().watches.is_empty());
    assert!(
        client
            .open(MarketWatch::PANEL)
            .shows("None yet. Look for a furni to create the first one")
    );
}

#[test]
fn the_same_furni_has_only_one_alert_with_the_last_price() {
    let mut client = watching(70);
    client.when(
        || FurniClass::search("thr"),
        vec![class("throne", "Throne")],
    );
    client
        .open(MarketWatch::PANEL)
        .write("Furni", "thr")
        .click("Choose");
    answers(&mut client, "throne", 120, 2);
    client
        .open(MarketWatch::PANEL)
        .write("Tell me when it costs up to", "100")
        .click("Create alert");
    assert_eq!(
        (
            client.plugin().watches.len(),
            client.plugin().watches[0].most
        ),
        (1, 100)
    );
}

#[test]
fn the_player_chooses_the_sound_and_hears_it() {
    let mut client = watching(100);
    client
        .open(MarketWatch::PANEL)
        .pick("Sound", "Cuckoo clock");
    assert!(client.did(|| Sound::CuckooClock.play()));
    client.forget();
    answers(&mut client, "throne", 90, 2);
    assert!(client.did(|| Sound::CuckooClock.play()) && !client.did(|| Sound::Credits.play()));
}

fn page(id: i32, name: &str, parent: Option<i32>) -> ShopPage {
    ShopPage {
        id,
        name: name.into(),
        parent,
        offers: 0,
    }
}

const LOOK: &str = "Look for it in the marketplace";

#[test]
fn a_bargain_is_looked_for_in_the_marketplace_of_the_client() {
    let mut client = watching(100);
    client.when(|| Hotel.text(MARKETPLACE), Some("Feira Livre".to_owned()));
    answers(&mut client, "throne", 120, 2);
    assert!(!client.open(MarketWatch::PANEL).shows(LOOK));
    answers(&mut client, "throne", 90, 2);
    client.open(MarketWatch::PANEL).click(LOOK);
    assert!(client.did(|| Shop.ask_pages()) && client.did(|| Clipboard.write("Throne")));
    let pages = vec![
        page(3, "Mobis", None),
        page(7, "Feira Livre", None),
        page(8, "Ofertas", Some(7)),
    ];
    client.happens(ShopPages { pages });
    assert!(client.did(|| Shop.open(8)));
    client.forget();
    client.open(MarketWatch::PANEL).click(LOOK);
    assert!(client.did(|| Shop.open(8)) && !client.did(|| Shop.ask_pages()));
}

#[test]
fn a_shop_without_marketplace_is_told() {
    let mut client = watching(100);
    client.when(|| Hotel.text(MARKETPLACE), None);
    answers(&mut client, "throne", 90, 2);
    client.open(MarketWatch::PANEL).click(LOOK);
    let pages = vec![page(3, "Beds", None)];
    client.happens(ShopPages { pages });
    assert!(client.did(|| Notifications.show("The shop has no marketplace now")));
}

#[test]
fn the_bell_of_a_furni_opens_its_alert() {
    let mut client = watching(70);
    for (code, words, most) in [
        ("lamp", "Create alert", "100"),
        ("throne", "Change alert", "70"),
    ] {
        let furni = Furni {
            class: class(code, code),
            ..Default::default()
        };
        client.open_on(MarketWatch::ABOUT, &furni).click(words);
        assert!(client.did(|| MarketWatch::PANEL.open()));
        answers(&mut client, code, 120, 2);
        let draft = client.plugin().draft.as_ref().expect("a new alert");
        assert_eq!(
            (draft.class.code.as_str(), draft.most.as_str()),
            (code, most)
        );
    }
}

fn furni(code: &str, number: i32) -> Furni {
    Furni {
        id: number.into(),
        class: class(code, code),
        ..Default::default()
    }
}

fn asked(client: &Client<MarketWatch>) -> usize {
    let is_question = |call: &&String| call.contains("ask_prices");
    client.done().iter().filter(is_question).count()
}

#[test]
fn the_information_of_a_furni_says_its_price() {
    let (mut client, throne) = (Client::with(MarketWatch::default()), furni("throne", 7));
    let mut panel = client.open_on(MarketWatch::ABOUT, &throne);
    assert!(panel.shows("Looking for its price…") && panel.shows("Create alert"));
    answers(&mut client, "throne", 70, 3);
    let mut panel = client.open_on(MarketWatch::ABOUT, &throne);
    assert!(panel.shows("100") && panel.shows("3 for sale, from 70"));
    assert!(panel.shows("From few sales"));
    answers(&mut client, "throne", 0, 0);
    let mut panel = client.open_on(MarketWatch::ABOUT, &throne);
    assert!(panel.shows("None for sale now"));
}

#[test]
fn the_price_and_the_alert_ask_the_hotel_only_once() {
    let (mut client, throne) = (Client::with(MarketWatch::default()), furni("throne", 7));
    client.open_on(MarketWatch::ABOUT, &throne);
    answers(&mut client, "throne", 120, 3);
    client
        .open_on(MarketWatch::ABOUT, &throne)
        .click("Create alert");
    assert_eq!(asked(&client), 1);
    let draft = client.plugin().draft.as_ref().expect("a new alert");
    assert_eq!(draft.most, "100");
    client.wait(FRESH);
    client.open_on(MarketWatch::ABOUT, &throne);
    assert_eq!(asked(&client), 2);
}

#[test]
fn a_price_that_never_arrives_does_not_wait_for_ever() {
    let (mut client, poster) = (Client::with(MarketWatch::default()), furni("poster5", 7));
    client.open_on(MarketWatch::ABOUT, &poster);
    client.wait(PATIENCE);
    let mut panel = client.open_on(MarketWatch::ABOUT, &poster);
    assert!(panel.shows("The marketplace does not say its price"));
    assert_eq!(asked(&client), 1);
}

#[test]
fn what_the_builders_club_lends_only_has_the_bell() {
    let mut client = Client::with(MarketWatch::default());
    let mut panel = client.open_on(MarketWatch::ABOUT, &furni("throne", i32::MAX));
    assert!(panel.shows("Create alert") && !panel.shows("Looking for its price…"));
    assert_eq!(asked(&client), 0);
}
