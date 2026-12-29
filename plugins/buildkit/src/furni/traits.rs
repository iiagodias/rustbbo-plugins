use std::ops::RangeInclusive;

use plugins::prelude::*;

const ROTATION: &str = "-122";
const ALTITUDE: &str = "-123";
const STATE: &str = "@state";
const HUNDREDTHS: f32 = 100.0;
const HIGHEST: i32 = 8_000;
const DIRECTIONS: f64 = 8.0;
pub const STEP: f64 = 0.1;
pub const SMALL_STEP: f64 = 0.01;

/// Something the information says about a furni.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trait {
    X,
    Y,
    Height,
    Rotation,
    State,
    Id,
}

/// The state the wired read and change, once the hotel has said it. It is not always the number of what the furni draws: a water, for
/// one, draws how it joins the others around it.
pub fn state_of(furni: &Furni) -> Option<i64> {
    furni.wired_values().into_iter().find(|known| known.name == STATE).map(|known| known.value)
}

/// The rotation of the wired: the place of its direction among those the furni has. One that looks to four sides goes from 0 to 3.
fn rotation_of(furni: &Furni) -> Option<i32> {
    let directions = furni.class.shape()?.directions;
    directions.iter().position(|&direction| direction == furni.direction).map(|place| place as i32)
}

/// The rotation to send for the number the player wrote. After the last one comes the first.
fn turned(furni: &Furni, number: f64) -> Option<i32> {
    let last = furni.class.shape()?.directions.len().checked_sub(1)? as i32;
    let place = match number as i32 {
        before if before < 0 => last,
        after if after > last => 0,
        place => place,
    };
    (rotation_of(furni) != Some(place)).then_some(place)
}

impl Trait {
    pub const ALL: [Self; 6] = [Self::X, Self::Rotation, Self::Y, Self::State, Self::Height, Self::Id];

    pub fn label(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Height => "Height",
            Self::Rotation => "Rotation",
            Self::State => "State",
            Self::Id => "ID",
        }
    }

    pub fn icon(self) -> Image {
        match self {
            Self::X => image!("x.png"),
            Self::Y => image!("y.png"),
            Self::Height => image!("z.png"),
            Self::Rotation => image!("rotation.png"),
            Self::State => image!("state.png"),
            Self::Id => image!("id.png"),
        }
    }

    pub fn text(self, furni: &Furni) -> String {
        let at = |read: fn(Tile) -> i32| furni.tile.map(|tile| read(tile).to_string()).unwrap_or_default();
        match self {
            Self::X => at(|tile| tile.x),
            Self::Y => at(|tile| tile.y),
            Self::Height => format!("{:.2}", furni.height),
            Self::Rotation => rotation_of(furni).unwrap_or(furni.direction as i32).to_string(),
            Self::State => state_of(furni).unwrap_or_else(|| furni.state.into()).to_string(),
            Self::Id => furni.id.to_string(),
        }
    }

    /// The variable of the wired to send. The numbers of the first two are the same in every room; the others are looked for among
    /// those the hotel says the room has.
    pub fn variable(self, known: &[WiredVariable]) -> Option<&str> {
        let name = match self {
            Self::Height => return Some(ALTITUDE),
            Self::Rotation => return Some(ROTATION),
            Self::Id => return None,
            Self::X => "@position.x",
            Self::Y => "@position.y",
            Self::State => STATE,
        };
        let is_one = |variable: &&WiredVariable| variable.holder == Holder::Furni && variable.name == name;
        known.iter().find(is_one).map(|variable| variable.name.as_str())
    }

    pub fn decimals(self) -> u32 {
        if self == Self::Height { 2 } else { 0 }
    }

    /// How much its arrows add. The height goes slower while Shift is held.
    pub fn step(self) -> f64 {
        match self {
            Self::Height if Modifier::Shift.is_held() => SMALL_STEP,
            Self::Height => STEP,
            _ => 1.0,
        }
    }

    pub fn number(self, furni: &Furni) -> f64 {
        self.text(furni).parse().unwrap_or_default()
    }

    /// What can be written in its field.
    pub fn range(self) -> Option<RangeInclusive<f64>> {
        let most = match self {
            Self::X => f64::from(Room.info()?.width - 1),
            Self::Y => f64::from(Room.info()?.length - 1),
            Self::Height => f64::from(HIGHEST) / f64::from(HUNDREDTHS),
            Self::Rotation => return Some(-1.0..=DIRECTIONS),
            Self::State => f64::from(i32::MAX),
            Self::Id => return None,
        };
        Some(0.0..=most)
    }

    /// The value to send for the number the player wrote. Nothing when it is the one it has.
    pub fn written(self, furni: &Furni, number: f64) -> Option<i32> {
        if number == self.number(furni) {
            return None;
        }
        match self {
            Self::Height => Some((number * f64::from(HUNDREDTHS)).round() as i32),
            Self::Rotation => turned(furni, number),
            Self::Id => None,
            Self::X | Self::Y | Self::State => Some(number as i32),
        }
    }
}
