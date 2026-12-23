//! What a player may choose about a house. Every choice has an automatic
//! value, so a drawing without any choices is still a finished house.
use super::interior::Material;

/// House style, in the order the desk lists them. The ids are saved.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Style {
    #[default]
    WarmModern,
    LightMarble,
    DarkClub,
    Classic,
}

impl Style {
    pub const ALL: [Self; 4] = [
        Self::WarmModern,
        Self::LightMarble,
        Self::DarkClub,
        Self::Classic,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::WarmModern => "warm_modern",
            Self::LightMarble => "light_marble",
            Self::DarkClub => "dark_club",
            Self::Classic => "classic",
        }
    }

    /// `auto` and an empty choice are the first style. None for an unknown id.
    pub fn from_id(id: &str) -> Option<Self> {
        if matches!(id, "" | "auto") {
            return Some(Self::default());
        }
        Self::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// How much of one outside wall is glass.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Windows {
    /// As much as the rooms behind the wall allow.
    #[default]
    Auto,
    None,
    Some,
    /// Also in walls which a room would rather keep closed.
    Most,
}

/// An outside wall as it stands in the drawing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Street,
    Garden,
    Left,
    Right,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::Street, Self::Garden, Self::Left, Self::Right];
}

/// Floors which have choices of their own, as many as a drawing can have. The
/// objects of a house are used up long before that.
pub(crate) const FLOORS: usize = 19;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Exterior {
    pub style: Style,
    /// Floor of the halls and under every room. None is the one of the style.
    pub floor: Option<Material>,
    /// By floor, then in the order of `Side::ALL`.
    windows: [[Windows; 4]; FLOORS],
    /// Floors of pale plaster, to compare them. Only the plan file of a survey
    /// asks for them.
    pub pale_floor: bool,
    /// The survey of this house ends with shots at its largest pane. That is
    /// asked for in the plan file as well.
    pub shoot: bool,
}

impl Exterior {
    pub fn styled(style: Style) -> Self {
        Self {
            style,
            ..Self::default()
        }
    }

    pub fn windows(&self, level: usize, side: Side) -> Windows {
        self.windows
            .get(level)
            .map_or(Windows::Auto, |w| w[side as usize])
    }

    pub fn set_windows(&mut self, level: usize, side: Side, to: Windows) {
        if let Some(w) = self.windows.get_mut(level) {
            w[side as usize] = to;
        }
    }

    /// The same choices for the mirrored drawing.
    pub fn mirrored(mut self) -> Self {
        for w in &mut self.windows {
            w.swap(Side::Left as usize, Side::Right as usize);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_has_an_id_and_auto_is_the_first() {
        for s in Style::ALL {
            assert_eq!(Style::from_id(s.id()), Some(s));
        }
        assert_eq!(Style::from_id("auto"), Some(Style::WarmModern));
        assert_eq!(Style::from_id("Warm"), None);
    }

    #[test]
    fn a_mirrored_house_swaps_only_its_left_and_right_walls() {
        let mut e = Exterior::default();
        e.set_windows(1, Side::Left, Windows::None);
        e.set_windows(1, Side::Street, Windows::Some);
        // No drawing has so many floors.
        e.set_windows(FLOORS, Side::Street, Windows::Some);
        let m = e.mirrored();
        assert_eq!(m.windows(1, Side::Right), Windows::None);
        assert_eq!(m.windows(1, Side::Left), Windows::Auto);
        assert_eq!(m.windows(1, Side::Street), Windows::Some);
        assert_eq!(m.windows(FLOORS, Side::Street), Windows::Auto);
        assert_eq!(m.mirrored(), e);
    }
}
