use std::collections::BTreeMap;

use plugins::prelude::*;

const FEW_SALES: i32 = 5;

/// What one furni is worth in the marketplace, and how many sales say so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Price {
    pub each: i32,
    pub sold: i32,
}

impl Price {
    /// The asking prices are left out: anybody can ask for any price.
    pub fn of(prices: &MarketPrices) -> Option<Self> {
        let sold = prices.days.iter().map(|day| day.sold.max(0)).sum();
        let paid: i64 = prices.days.iter().map(|day| i64::from(day.average.max(0)) * i64::from(day.sold.max(0))).sum();
        let usual = paid.checked_div(i64::from(sold)).and_then(|each| i32::try_from(each).ok()).unwrap_or(0);
        let each = if prices.average > 0 { prices.average } else { usual };
        (each > 0).then_some(Self { each, sold })
    }

    pub fn has_few_sales(self) -> bool {
        self.sold < FEW_SALES
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quote {
    Looking,
    Unknown,
    Known(Price),
}

/// All the furni of one kind on one side.
#[derive(Debug, PartialEq)]
pub struct Row {
    pub code: String,
    pub name: String,
    pub count: i32,
    pub quote: Quote,
}

impl Row {
    pub fn total(&self) -> Option<i64> {
        match self.quote {
            Quote::Known(price) => Some(i64::from(price.each) * i64::from(self.count)),
            Quote::Looking | Quote::Unknown => None,
        }
    }
}

/// Coins, bars and sacks, which the hotel already counts as credits.
pub fn is_credits(code: &str) -> bool {
    let value = code.strip_prefix("CF_").or_else(|| code.strip_prefix("CFC_"));
    value.is_some_and(|value| value.starts_with(|letter: char| letter.is_ascii_digit()))
}

#[derive(Debug, Default, PartialEq)]
pub struct Side {
    pub rows: Vec<Row>,
    pub credits: i32,
}

impl Side {
    pub fn of(offer: &TradeSide, quote: impl Fn(&str) -> Quote) -> Self {
        let mut rows: BTreeMap<&str, Row> = BTreeMap::new();
        for class in offer.furni.iter().map(|furni| &furni.class).filter(|class| !is_credits(&class.code)) {
            let new = || Row { code: class.code.clone(), name: class.name.clone(), count: 0, quote: quote(&class.code) };
            rows.entry(&class.code).or_insert_with(new).count += 1;
        }
        let mut rows: Vec<Row> = rows.into_values().collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row.total()));
        Self { rows, credits: offer.credits }
    }

    pub fn total(&self) -> i64 {
        i64::from(self.credits) + self.rows.iter().filter_map(Row::total).sum::<i64>()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.credits == 0
    }

    fn count(&self, quote: Quote) -> i32 {
        self.rows.iter().filter(|row| row.quote == quote).map(|row| row.count).sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Empty,
    Looking,
    /// So many furni have no price, so the totals cannot be compared.
    Incomplete(i32),
    Fair,
    Gain(i64),
    Loss(i64),
}

/// `margin` is the difference that is still fair, in hundredths of the larger side.
pub fn compare(mine: &Side, theirs: &Side, margin: u8) -> Verdict {
    if mine.is_empty() && theirs.is_empty() {
        return Verdict::Empty;
    }
    if mine.count(Quote::Looking) + theirs.count(Quote::Looking) > 0 {
        return Verdict::Looking;
    }
    let unknown = mine.count(Quote::Unknown) + theirs.count(Quote::Unknown);
    if unknown > 0 {
        return Verdict::Incomplete(unknown);
    }
    let (given, received) = (mine.total(), theirs.total());
    let difference = received - given;
    if difference.abs() * 100 <= given.max(received) * i64::from(margin) {
        Verdict::Fair
    } else if difference > 0 {
        Verdict::Gain(difference)
    } else {
        Verdict::Loss(-difference)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prices(average: i32, days: &[(i32, i32)]) -> MarketPrices {
        let days = days.iter().map(|&(average, sold)| MarketDay { ago: 1, average, sold }).collect();
        MarketPrices { name: "Throne".into(), class: "throne".into(), average, lowest: 9000, offers: 1, days }
    }

    fn side(rows: &[(Quote, i32)], credits: i32) -> Side {
        let row = |&(quote, count): &(Quote, i32)| Row { code: "throne".into(), name: "Throne".into(), count, quote };
        Side { rows: rows.iter().map(row).collect(), credits }
    }

    fn known(each: i32) -> Quote {
        Quote::Known(Price { each, sold: 20 })
    }

    #[test]
    fn a_price_comes_from_sales_and_never_from_what_somebody_asks() {
        assert_eq!(Price::of(&prices(50, &[(40, 3), (60, 4)])), Some(Price { each: 50, sold: 7 }));
        assert_eq!(Price::of(&prices(0, &[(10, 1), (20, 3)])), Some(Price { each: 17, sold: 4 }));
        assert_eq!(Price::of(&prices(0, &[])), None);
        assert!(Price { each: 50, sold: 4 }.has_few_sales() && !Price { each: 50, sold: 5 }.has_few_sales());
    }

    #[test]
    fn credit_furni_are_not_looked_for() {
        assert!(is_credits("CF_50_goldbar") && is_credits("CFC_10_coin_bronze"));
        assert!(!is_credits("CF_diamond") && !is_credits("throne"));
    }

    #[test]
    fn equal_furni_are_one_row_and_the_dearest_goes_first() {
        let traded = |id, code: &str| TradedFurni { id, class: FurniClass { code: code.into(), ..Default::default() } };
        let furni = vec![traded(1, "chair"), traded(2, "throne"), traded(3, "chair"), traded(4, "CF_50_goldbar")];
        let offer = TradeSide { furni, credits: 50, ..Default::default() };
        let side = Side::of(&offer, |code| if code == "throne" { known(800) } else { known(3) });
        let rows: Vec<_> = side.rows.iter().map(|row| (row.code.as_str(), row.count)).collect();
        assert_eq!(rows, [("throne", 1), ("chair", 2)]);
        assert_eq!(side.total(), 856);
    }

    #[test]
    fn small_differences_are_fair() {
        assert_eq!(compare(&side(&[(known(100), 1)], 0), &side(&[], 90), 10), Verdict::Fair);
        assert_eq!(compare(&side(&[(known(100), 1)], 0), &side(&[], 89), 10), Verdict::Loss(11));
        assert_eq!(compare(&side(&[], 100), &side(&[(known(100), 2)], 0), 10), Verdict::Gain(100));
        assert_eq!(compare(&side(&[], 100), &side(&[], 101), 0), Verdict::Gain(1));
    }

    #[test]
    fn nothing_is_said_of_the_difference_without_every_price() {
        assert_eq!(compare(&side(&[], 0), &side(&[], 0), 10), Verdict::Empty);
        let waiting = side(&[(Quote::Looking, 1), (Quote::Unknown, 1)], 0);
        assert_eq!(compare(&waiting, &side(&[], 5), 10), Verdict::Looking);
        assert_eq!(compare(&side(&[(Quote::Unknown, 3)], 0), &side(&[], 5), 10), Verdict::Incomplete(3));
    }

    #[test]
    fn huge_trades_do_not_overflow() {
        let huge = side(&[(known(i32::MAX), 1500)], i32::MAX);
        assert_eq!(compare(&huge, &side(&[], 0), 10), Verdict::Loss(i64::from(i32::MAX) * 1501));
    }
}
