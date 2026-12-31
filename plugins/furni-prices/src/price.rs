use plugins::prelude::*;

const FEW_SALES: i32 = 5;
/// The hotel numbers the furni of the Builders Club from here, on the floor and on the walls.
const FIRST_LENT: i32 = i32::MAX - 0xFFFF;

/// What the marketplace says of a kind of furni.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Price {
    /// The average of what was paid, when somebody bought one.
    pub paid: Option<i32>,
    pub sold: i32,
    /// The cheapest one for sale, when there is one.
    pub cheapest: Option<i32>,
    pub offers: i32,
}

impl Price {
    pub fn of(prices: &MarketPrices) -> Self {
        let sold: i64 = prices
            .days
            .iter()
            .map(|day| i64::from(day.sold.max(0)))
            .sum();
        let spent: i64 = prices
            .days
            .iter()
            .map(|day| i64::from(day.average.max(0)) * i64::from(day.sold.max(0)))
            .sum();
        let usual = spent
            .checked_div(sold)
            .and_then(|each| i32::try_from(each).ok())
            .unwrap_or(0);
        let paid = if prices.average > 0 {
            prices.average
        } else {
            usual
        };
        Self {
            paid: (paid > 0).then_some(paid),
            sold: i32::try_from(sold).unwrap_or(i32::MAX),
            cheapest: (prices.offers > 0 && prices.lowest > 0).then_some(prices.lowest),
            offers: prices.offers.max(0),
        }
    }

    pub fn has_few_sales(self) -> bool {
        self.sold < FEW_SALES
    }
}

/// Whether the marketplace can have it: not what the Builders Club lends, nor the coins and bars, which are credits.
pub fn is_sold(furni: &Furni) -> bool {
    furni.id.number < FIRST_LENT && !is_credits(&furni.class.code)
}

fn is_credits(code: &str) -> bool {
    let value = code
        .strip_prefix("CF_")
        .or_else(|| code.strip_prefix("CFC_"));
    value.is_some_and(|value| value.starts_with(|letter: char| letter.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prices(average: i32, (lowest, offers): (i32, i32), days: &[(i32, i32)]) -> MarketPrices {
        let days = days
            .iter()
            .map(|&(average, sold)| MarketDay {
                ago: 1,
                average,
                sold,
            })
            .collect();
        MarketPrices {
            name: "Throne".into(),
            class: "throne".into(),
            average,
            lowest,
            offers,
            days,
        }
    }

    fn furni(number: i32, on_wall: bool, code: &str) -> Furni {
        let class = FurniClass {
            code: code.into(),
            on_wall,
            ..Default::default()
        };
        Furni {
            id: FurniId { number, on_wall },
            class,
            ..Default::default()
        }
    }

    #[test]
    fn the_price_is_what_was_paid_and_not_what_is_asked() {
        let price = Price::of(&prices(50, (900, 2), &[(40, 3), (60, 4)]));
        assert_eq!(
            price,
            Price {
                paid: Some(50),
                sold: 7,
                cheapest: Some(900),
                offers: 2
            }
        );
        assert_eq!(
            Price::of(&prices(0, (0, 0), &[(10, 1), (20, 3)])).paid,
            Some(17)
        );
        assert_eq!(Price::of(&prices(0, (30, 0), &[])), Price::default());
    }

    #[test]
    fn few_sales_are_less_than_five() {
        assert!(
            Price {
                sold: 4,
                ..Default::default()
            }
            .has_few_sales()
        );
        assert!(
            !Price {
                sold: 5,
                ..Default::default()
            }
            .has_few_sales()
        );
    }

    #[test]
    fn what_the_builders_club_lends_is_not_sold() {
        assert!(
            is_sold(&furni(7, false, "throne")) && is_sold(&furni(FIRST_LENT - 1, true, "poster"))
        );
        assert!(
            !is_sold(&furni(FIRST_LENT, false, "throne"))
                && !is_sold(&furni(FIRST_LENT, true, "poster"))
        );
    }

    #[test]
    fn coins_and_bars_are_not_sold() {
        assert!(
            !is_sold(&furni(7, false, "CF_50_goldbar"))
                && !is_sold(&furni(7, false, "CFC_10_coin_bronze"))
        );
        assert!(is_sold(&furni(7, false, "CF_diamond")));
    }
}
