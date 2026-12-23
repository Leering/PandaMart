//! The light mood which a player may choose for a house. It changes the colour
//! and the power of the lamps, but not their number, places or reach.
use super::lights::Color;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Warm,
    Neutral,
    Bright,
}

/// What a mood does to a lamp.
struct Tone {
    color: [f32; 3],
    /// How far each lamp goes from its own colour to `color`, up to 1. A lamp
    /// over a painting stays a little different from one over a table.
    share: f32,
    /// Power of a lamp over its own. The light which gets through a deck grows
    /// with that of the storey it reaches, so it shows no more than before.
    power: f32,
}

/// Not seen in the game yet. Light bulbs of about 2700 K, white ones of 4000 K
/// and daylight of 5500 K.
const WARM: Tone = Tone {
    color: [255., 180., 107.],
    share: 0.7,
    power: 1.,
};
const NEUTRAL: Tone = Tone {
    color: [255., 224., 196.],
    share: 0.8,
    power: 1.,
};
const BRIGHT: Tone = Tone {
    color: [255., 243., 232.],
    share: 1.,
    power: 1.3,
};

impl Mood {
    pub const ALL: [Self; 3] = [Self::Warm, Self::Neutral, Self::Bright];

    /// Its name in saves and in the surveys.
    pub fn id(self) -> &'static str {
        match self {
            Self::Warm => "warm",
            Self::Neutral => "neutral",
            Self::Bright => "bright",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    fn tone(self) -> &'static Tone {
        match self {
            Self::Warm => &WARM,
            Self::Neutral => &NEUTRAL,
            Self::Bright => &BRIGHT,
        }
    }

    /// Colour and power of a lamp in this mood.
    pub(super) fn of(self, color: Color, power: f32) -> (Color, f32) {
        let t = self.tone();
        let mix = |i: usize| {
            let own = color[i] as f32;
            (own + (t.color[i] - own) * t.share).round() as u64
        };
        (std::array::from_fn(mix), power * t.power)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_mood_is_found_by_its_id() {
        for m in Mood::ALL {
            assert_eq!(Mood::from_id(m.id()), Some(m));
        }
        assert_eq!(Mood::from_id("auto"), None);
    }

    #[test]
    fn each_mood_can_be_told_from_the_others() {
        // The usual lamp of a room and that of a hall.
        for own in [[255, 213, 164], [255, 232, 205]] {
            let [warm, neutral, bright] = Mood::ALL.map(|m| m.of(own, 1000.));
            let blue = [warm, neutral, bright].map(|(c, _)| c[2]);
            // Blue over red, the part of a white light which differs most.
            assert!(blue[0] + 40 < blue[1] && blue[1] + 25 < blue[2], "{blue:?}");
            assert_eq!([warm.1, neutral.1, bright.1], [1000., 1000., 1300.]);
            for (c, _) in [warm, neutral, bright] {
                assert!(c[0] == 255 && c[1] >= c[2]);
            }
        }
    }
}
