//! What a player may choose about the rooms, and how those choices share the
//! objects and lamps of a house. Every choice has an automatic value.
use super::super::mansionplan::{Finish, Plan, Rect, Room, RoomKind, edit::Edge, reef, walls};
use super::budget::{Group, Terms, Want};
use super::choice::{FLOORS, Side, Style};
use super::collection::Collection;
use super::furnish::{self, Piece};
use super::garden::Garden;
use super::lights::{self, Light};
use super::mood::Mood;
use super::rooms::{self, Fitted, Rooms, Step};
use super::sheet::Stone;
use super::{Shell, WALL_HEIGHT, cloth, paint, refit, salon, world};

/// What a floor is laid with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Material {
    Stone,
    Marble,
}

impl Material {
    pub(super) fn stone(self) -> Stone {
        match self {
            Self::Stone => Stone::Grey,
            Self::Marble => Stone::Pale,
        }
    }
}

impl Style {
    /// Stone of the walls around a room or a hall.
    pub(super) fn wall(self) -> Stone {
        match self {
            Self::DarkClub => Stone::Grey,
            _ => Stone::Pale,
        }
    }

    /// Stone which the whole house has underfoot. The only wood with a known
    /// size is a chopping board, which looks like a chessboard on a floor.
    pub(super) fn ground(self) -> Material {
        match self {
            Self::DarkClub => Material::Stone,
            _ => Material::Marble,
        }
    }

    /// Colour of the one lamp a room gets when there are no more.
    pub fn light(self) -> [u64; 3] {
        match self {
            Self::WarmModern => [255, 213, 164],
            Self::LightMarble => [255, 232, 205],
            Self::DarkClub => [255, 207, 154],
            Self::Classic => [255, 222, 189],
        }
    }
}

/// How much furniture a room gets.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Furniture {
    /// The full set where it fits, otherwise the small one. A room drawn
    /// empty stays empty.
    #[default]
    Auto,
    /// In an empty room, a small gallery.
    Small,
    /// In an empty room, a gallery.
    Full,
    None,
}

/// The wall which the furniture is arranged for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Feature {
    #[default]
    Auto,
    /// A wall as it stands in the drawing.
    On(Edge),
    /// Nothing hangs there except the screen of a cinema, and an aquarium
    /// keeps to its table.
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct RoomChoice {
    /// None follows the house.
    pub style: Option<Style>,
    pub furniture: Furniture,
    pub feature: Feature,
    /// None leaves it to the style.
    pub floor: Option<Material>,
    /// Furniture of another style than the walls.
    pub collection: Option<Collection>,
    /// The second look of its set, see `sets::set_with`. The desk offers the one
    /// of a dining room, `collection::DARK_TABLE`. Only a plan file asks for the
    /// other one.
    pub second: bool,
}

impl RoomChoice {
    /// Whether the player chose the furniture of this room.
    pub fn own_set(&self) -> bool {
        self.furniture != Furniture::Auto || self.collection.is_some() || self.second
    }
}

/// Rooms on a floor which can have choices of their own, as many as the desk
/// allows.
const ROOMS: usize = 16;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) struct Interior {
    /// None is automatic.
    pub style: Option<Style>,
    /// Style of the outside, which automatic rooms take on.
    pub house: Style,
    /// Floor of the whole house in place of the one of its style.
    pub floor: Option<Material>,
    rooms: [[RoomChoice; ROOMS]; FLOORS],
    /// Outside walls which the house closes for the cases of a room, because
    /// they have no place beside the windows.
    closed: [[Option<Side>; ROOMS]; FLOORS],
    /// None is automatic.
    pub garden: Option<Garden>,
    /// None leaves every lamp as its room has it.
    pub mood: Option<Mood>,
    /// The furniture of the surveys before there were styles, for a
    /// comparison with their records.
    pub surveyed: bool,
    /// Only the plan file of a survey asks for it.
    pub glow: lights::Glow,
}

/// First word of a line with choices. A drawing reads only the lines of its
/// own, so files without these and programs without this load as before.
const TAG: &str = "pm_interior";

impl Interior {
    #[cfg(test)]
    pub const SURVEYED: Self = Self {
        style: None,
        house: Style::WarmModern,
        floor: None,
        rooms: [[RoomChoice {
            style: None,
            furniture: Furniture::Auto,
            feature: Feature::Auto,
            floor: None,
            collection: None,
            second: false,
        }; ROOMS]; FLOORS],
        closed: [[None; ROOMS]; FLOORS],
        garden: None,
        mood: None,
        surveyed: true,
        glow: lights::Glow {
            pale: false,
            blue: false,
        },
    };

    pub fn room(&self, level: usize, room: usize) -> RoomChoice {
        let found = self.rooms.get(level).and_then(|r| r.get(room));
        found.copied().unwrap_or_default()
    }

    pub fn set_room(&mut self, level: usize, room: usize, to: RoomChoice) -> bool {
        let found = self.rooms.get_mut(level).and_then(|r| r.get_mut(room));
        found.map(|r| *r = to).is_some()
    }

    /// A drawn empty room stays empty, unless its set was chosen.
    pub fn furnishes(&self, level: usize, room: usize, drawn: &Room) -> bool {
        match self.room(level, room).furniture {
            Furniture::None => false,
            Furniture::Auto => drawn.spec.kind != RoomKind::Empty,
            Furniture::Small | Furniture::Full => true,
        }
    }

    pub fn style_of(&self, level: usize, room: usize) -> Style {
        let own = self.room(level, room).style.or(self.style);
        own.unwrap_or(self.house)
    }

    /// The floor which the shell lays in the halls and under every room.
    pub fn ground(&self) -> Material {
        self.floor.unwrap_or(self.house.ground())
    }

    /// The floor of a room. What the player chose for it goes first, then its
    /// own style, the floor of the house and the style of the house. Without
    /// any of them a room of the first drawings has the stone it always had.
    pub fn floor_of(&self, level: usize, room: usize, drawn: Finish) -> Material {
        let own = self.room(level, room);
        let styled = own.style.map(Style::ground).or(self.floor);
        match own.floor.or(styled).or(self.style.map(Style::ground)) {
            Some(floor) => floor,
            None if drawn == Finish::Limestone => Material::Stone,
            None => Material::Marble,
        }
    }

    /// Rooms whose walls differ from the ones of the house.
    pub fn walls(&self, plans: &[Plan]) -> Vec<(usize, Rect, Stone)> {
        let mut out = Vec::new();
        for (level, plan) in plans.iter().enumerate() {
            for (i, room) in plan.rooms.iter().enumerate() {
                let stone = self.style_of(level, i).wall();
                if stone != self.house.wall() {
                    out.push((level, room.floor, stone));
                }
            }
        }
        out
    }

    /// The walls which the player chose for the cases of a room, for its
    /// sideboard or for its units, and those which the house closes for them.
    pub fn cases(&self, plans: &[Plan]) -> Vec<(usize, Rect, Side)> {
        let mut out = Vec::new();
        for (level, plan) in plans.iter().enumerate() {
            for (i, room) in plan.rooms.iter().enumerate() {
                if !self.has_cases(level, i, room) {
                    continue;
                }
                let chosen = match self.room(level, i).feature {
                    Feature::On(Edge::Front) => Some(Side::Street),
                    Feature::On(Edge::Rear) => Some(Side::Garden),
                    Feature::On(Edge::Left) => Some(Side::Left),
                    Feature::On(Edge::Right) => Some(Side::Right),
                    Feature::Auto | Feature::Off => None,
                };
                let own = self.closed.get(level).and_then(|c| *c.get(i)?);
                let sides = chosen.into_iter().chain(own);
                out.extend(sides.map(|side| (level, room.floor, side)));
            }
        }
        out
    }

    /// Whether the furniture of a room needs a wall as high as a person.
    pub fn has_cases(&self, level: usize, i: usize, room: &Room) -> bool {
        let kinds = [RoomKind::Library, RoomKind::Dining, RoomKind::Kitchen];
        kinds.contains(&room.spec.kind) && self.furnishes(level, i, room)
    }

    /// The same with that outside wall closed for the cases of a room.
    pub fn closing(mut self, level: usize, i: usize, side: Side) -> Self {
        if let Some(own) = self.closed.get_mut(level).and_then(|c| c.get_mut(i)) {
            *own = Some(side);
        }
        self
    }

    /// The same choices for the mirrored drawing.
    pub fn mirrored(mut self) -> Self {
        for r in self.rooms.iter_mut().flatten() {
            r.feature = match r.feature {
                Feature::On(Edge::Left) => Feature::On(Edge::Right),
                Feature::On(Edge::Right) => Feature::On(Edge::Left),
                other => other,
            };
        }
        self
    }

    /// Read the lines with choices out of a plan file, and leave the rest.
    ///
    /// ```text
    /// pm_interior 1 house light_marble
    /// pm_interior 1 room 1 0 style dark_club set full wall left look second
    /// ```
    ///
    /// Floors count from 0 as in the drawing, and rooms in the order they
    /// have there. Every word may be `auto`.
    pub fn read<'a>(lines: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut out = Self::default();
        for line in lines {
            let words: Vec<_> = line.split_whitespace().collect();
            if words.first() == Some(&TAG) {
                out.apply(&words[1..])
                    .ok_or_else(|| format!("unknown room choice: {line}"))?;
            }
        }
        Ok(out)
    }

    /// The choices in a plan file. One without any gets the automatic ones.
    pub fn from_file(path: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("plan file {path}: {e}"))?;
        Self::read(text.lines())
    }

    fn apply(&mut self, words: &[&str]) -> Option<()> {
        let style = |id: &str| match id {
            "auto" => Some(None),
            _ => Style::from_id(id).map(Some),
        };
        match words {
            ["1", "house", id] => self.style = style(id)?,
            ["1", "room", level, room, rest @ ..] if rest.len().is_multiple_of(2) => {
                let [level, room] = [level, room].map(|n| n.parse().unwrap_or(usize::MAX));
                let mut to = self.room(level, room);
                for pair in rest.chunks_exact(2) {
                    match (pair[0], pair[1]) {
                        ("style", id) => to.style = style(id)?,
                        ("collection", id) => to.collection = style(id)?.map(Collection),
                        ("set", "auto") => to.furniture = Furniture::Auto,
                        ("set", "small") => to.furniture = Furniture::Small,
                        ("set", "full") => to.furniture = Furniture::Full,
                        ("set", "none") => to.furniture = Furniture::None,
                        ("wall", "auto") => to.feature = Feature::Auto,
                        ("wall", "front") => to.feature = Feature::On(Edge::Front),
                        ("wall", "rear") => to.feature = Feature::On(Edge::Rear),
                        ("wall", "left") => to.feature = Feature::On(Edge::Left),
                        ("wall", "right") => to.feature = Feature::On(Edge::Right),
                        ("wall", "off") => to.feature = Feature::Off,
                        ("floor", "auto") => to.floor = None,
                        ("floor", "stone") => to.floor = Some(Material::Stone),
                        ("floor", "marble") => to.floor = Some(Material::Marble),
                        ("look", "auto") => to.second = false,
                        ("look", "second") => to.second = true,
                        _ => return None,
                    }
                }
                self.set_room(level, room, to).then_some(())?;
            }
            _ => return None,
        }
        Some(())
    }
}

/// Boxes of the furniture which stops the player, by floor.
pub(super) fn solid(s: &Shell) -> Vec<(usize, [[f32; 3]; 2])> {
    let solid = s.furnishings.iter().flatten().filter(|p| p.prop.collision);
    solid
        .filter_map(|p| Some((p.level, rooms::bounds(&p.prop)?)))
        .collect()
}

/// Groups of the surveyed rooms which the sets take the place of.
pub(super) fn replaced(want: Want) -> bool {
    matches!(
        want,
        Want::Oak(..)
            | Want::Bowls
            | Want::Sideboards
            | Want::Lounge
            | Want::Tapestry
            | Want::Hall(Group::Seats | Group::Console)
    )
}

impl Fitted {
    pub fn tank(&self, terms: &Terms) -> reef::Size {
        if self.table_only {
            reef::Size::Table
        } else {
            terms.tank(self.level, self.room)
        }
    }

    /// The largest step which this house can carry.
    pub fn step(&self, terms: &Terms) -> Step {
        let carried = |n: &usize| *n == 0 || terms.takes(Want::Step(self.level, self.room, *n));
        let n = (0..self.steps.len()).rev().find(carried).unwrap_or(0);
        self.steps[n]
    }
}

/// Aquarium and furniture of one room as far as the terms allow.
pub(super) fn furnish(
    rooms: &Rooms,
    plans: &[Plan],
    terms: &Terms,
    [level, i]: [usize; 2],
    panels: &[walls::Panel],
) -> (Option<reef::Display>, Vec<Vec<Piece>>) {
    let Some(f) = rooms.of(level, i) else {
        return (None, Vec::new());
    };
    let (plan, size) = (&plans[level], f.tank(terms));
    let room = &plan.rooms[i];
    let mut sets = Vec::new();
    let mut tank = None;
    if f.steps[0] == Step::Tank {
        tank = furnish::fitted_tank(plan, room, panels, size);
        let mut set = furnish::sized_set(plan, room, panels, level, tank);
        if let Some(set) = &mut set {
            match &tank {
                Some(d) => {
                    let whole = size == reef::Size::Full;
                    let walls = (f.style.wall(), refit::ends(plan, d));
                    let high = cloth::over(&rooms.ceilings, level);
                    furnish::quiet_tank(set, d, (level, high), whole, walls);
                }
                None => furnish::quiet_table(set),
            }
        }
        sets.extend(set);
    }
    let on = paint::underfoot(plans, rooms, terms, level, i);
    let lamp = terms.takes(Want::Lamp(level, i));
    sets.push(f.pieces(f.step(terms), size, on, lamp));
    if lamp && !f.has_lamp(f.step(terms), size) {
        let own = rooms.bare.iter().find(|b| (b.0, b.1) == (level, i));
        sets.extend(own.map(|(.., [_, spot])| spot.pieces(on)));
    }
    sets.retain(|s| !s.is_empty());
    (tank, sets)
}

/// Put the rooms in among the other groups of a house. The smallest set of
/// every room goes first, the fewest objects before more, so a larger budget
/// can only add to them. Then every room gets its lamp and every hall one
/// chandelier. Then comes what the player chose: the garden, the furniture and
/// floors of single rooms, and one case for every tank. All else is an addition
/// of the house, and the last of these gives way first: the middle of the
/// halls, the entrance hall before the ones upstairs, their other chandeliers,
/// one full set for every room, the whole tanks and the extras.
pub(super) fn order(mut base: Vec<Want>, plans: &[Plan], rooms: &Rooms) -> Vec<Want> {
    let terrace = Want::Hall(Group::Terrace);
    let garden = rooms.interior.garden;
    let (last, chosen) = (base.contains(&terrace), garden.is_some());
    // An empty garden is no group.
    let last = last && garden != Some(Garden::Bare);
    base.retain(|w| !replaced(*w) && !matches!(w, Want::Room(..)) && *w != terrace);
    let mut first: Vec<_> = rooms.fitted.iter().collect();
    first.sort_by_key(|f| {
        let tank = usize::from(f.steps[0] == Step::Tank) * 5;
        let set = f.set(f.steps[0], reef::Size::Table);
        tank + set.map_or(0, |(s, least)| s.with(least, false).len())
    });
    let mut out: Vec<_> = first.iter().map(|f| Want::Room(f.level, f.room)).collect();
    out.extend(rooms.bare.iter().map(|b| Want::Lamp(b.0, b.1)));
    // The seats before a tank are its only furniture. After that a bare
    // bedroom shows the most.
    let mut seen: Vec<_> = rooms.fitted.iter().collect();
    seen.sort_by_key(|f| match plans[f.level].rooms[f.room].spec.kind {
        RoomKind::Aquarium => 0,
        RoomKind::Bedroom | RoomKind::Living => 1,
        _ => 2,
    });
    // The rooms take turns, up to their full sets or from there on.
    let most = rooms.fitted.iter().map(|f| f.steps.len()).max();
    let steps = |whole: bool| {
        let seen = &seen;
        (1..most.unwrap_or(0)).flat_map(move |n| {
            let more = seen.iter().filter(move |f| n < f.steps.len());
            let more = more.filter(move |f| (n <= f.whole()) == whole);
            more.map(move |f| Want::Step(f.level, f.room, n))
        })
    };
    let salon = |rank: u8| {
        let all = rooms.halls.iter().enumerate();
        let mut mine: Vec<_> = all.filter(|(_, h)| h.rank == rank).collect();
        // What fills bare floor first. The upper floors have no rug at a front
        // door yet, but the extras begin where people come in.
        mine.sort_by_key(|(_, h)| {
            let small = match h.kind {
                salon::Kind::Light | salon::Kind::Ends => 1,
                salon::Kind::Console | salon::Kind::Plant => 2,
                _ => 0,
            };
            // Everything of the entrance hall comes before a group upstairs.
            match rank {
                0 => (0, small, plans.len() - h.level),
                _ => (h.level.min(1), small, h.level),
            }
        });
        mine.into_iter().map(|(n, h)| Want::Salon(h.level, n))
    };
    const FEW: usize = 3;
    let asked = |f: &(usize, usize, usize)| rooms.interior.room(f.0, f.1).floor.is_some();
    let (asked, mut floors): (Vec<_>, Vec<_>) =
        paint::floors(plans, rooms).into_iter().partition(asked);
    // Where people walk barefoot or sit for long comes first.
    floors.sort_by_key(|&(level, i, _)| match plans[level].rooms[i].spec.kind {
        RoomKind::Bedroom => 0,
        RoomKind::Living | RoomKind::Library => 1,
        _ => 2,
    });
    let floors = |few: bool| {
        let some = floors.iter().filter(move |f| (f.2 <= FEW) == few);
        some.map(|&(level, i, _)| Want::Floor(level, i))
    };

    let hall = base.iter().position(|w| matches!(w, Want::Hall(_)));
    let hall = hall.unwrap_or(base.len());
    let main = |w: &Want| matches!(*w, Want::Salon(_, n) if rooms.halls[n].is_main());
    let light =
        |w: &Want| matches!(*w, Want::Salon(_, n) if rooms.halls[n].kind == salon::Kind::Light);
    let whole = |w: &Want| matches!(w, Want::Tank(.., reef::Size::Full));
    let own = |w: &Want| match *w {
        Want::Step(level, i, _) => rooms.interior.room(level, i).own_set(),
        _ => false,
    };
    // One chandelier for the hall of every floor, like the lamp of a room.
    let mut lights: Vec<_> = salon(0).filter(light).collect();
    lights.sort_by_key(|w| w.level());
    let mut before = None;
    let (first, more): (Vec<_>, Vec<_>) = lights
        .into_iter()
        .partition(|w| before.replace(w.level()) != Some(w.level()));
    out.extend(first);
    out.extend((last && chosen).then_some(terrace));
    out.extend(steps(true).filter(own));
    out.extend(asked.iter().map(|&(level, i, _)| Want::Floor(level, i)));
    out.extend(base[..hall].iter().filter(|w| !whole(w)));
    // Nobody asked for the rest one by one.
    out.extend(salon(0).filter(|w| main(w) && w.level() == 0));
    out.extend(salon(0).filter(|w| main(w) && w.level() > 0));
    out.extend(more);
    out.extend(steps(true).filter(|w| !own(w)));
    // The seats before a tank come before its last corals.
    out.extend(base[..hall].iter().filter(|w| whole(w)));
    out.extend(salon(0).filter(|w| !main(w) && !light(w)));
    let outside = Want::Hall(Group::Plants);
    out.extend(base[hall..].iter().filter(|w| **w != outside));
    out.extend(salon(1));
    out.extend(base[hall..].iter().filter(|w| **w == outside));
    out.extend(floors(true));
    out.extend(floors(false));
    let ranks = rooms.halls.iter().map(|h| h.rank).max();
    out.extend((2..=ranks.unwrap_or(0)).flat_map(salon));
    out.extend(steps(false));
    out.extend((last && !chosen).then_some(terrace));
    out
}

/// Whether group `n` of the halls went in.
pub(super) fn stands(terms: &Terms, rooms: &Rooms, n: usize) -> bool {
    let takes = |n: usize| terms.takes(Want::Salon(rooms.halls[n].level, n));
    let h = &rooms.halls[n];
    // The plants behind a sofa come after it in the list.
    let ends = h.kind == salon::Kind::Ends;
    takes(n) && (!ends || takes(n - 1)) && !(h.instead && takes(n - 1))
}

/// Whether a room gets any furniture.
pub(super) fn is_furnished(terms: &Terms, rooms: &Rooms, level: usize, room: usize) -> bool {
    rooms.of(level, room).is_some() && terms.takes(Want::Room(level, room))
}

/// The lamps of a house, `most` of them. Every room gets its main one, then the chandeliers
/// which leave no part of a hall dark. The other fixtures of a room come next,
/// all of them or none, then the rest of the halls and a second wide lamp for
/// every room, the largest room first.
pub(super) fn share_lights(plans: &[Plan], s: &Shell, rooms: &Rooms, most: usize) -> Vec<Light> {
    let light = |level: usize, g: &rooms::Glow| {
        let [x, y, z] = g.at;
        let at = world([x, y, level as f32 * WALL_HEIGHT + z]);
        Light::new(at, g.color, g.range, g.power)
    };
    // Lower goes first.
    let mut all: Vec<(usize, Vec<Light>)> = Vec::new();
    let mut second: Vec<(f32, Light)> = Vec::new();
    let mut cases = Vec::new();
    for f in &rooms.fitted {
        let floor = plans[f.level].rooms[f.room].floor;
        let mut pieces = s.furnishings.iter().flatten();
        if !pieces.any(|p| p.level == f.level && p.within(floor)) {
            continue;
        }
        // One of the four alone leaves most of the water dark.
        let mut table = None;
        let tank = s.tanks.iter().find(|t| (t.0, t.1) == (f.level, f.room));
        if let Some(t) = tank {
            let mut lamps = lights::tank(f.level, &t.2);
            for l in &mut lamps {
                rooms.interior.glow.reach(l);
            }
            all.push((0, lamps));
        } else {
            let mut here = s.furnishings.iter().flatten();
            table = here.find_map(|p| {
                let own = p.level == f.level && p.within(floor);
                own.then(|| furnish::small_tank(p)).flatten()
            });
        }
        let set = f.set(f.step(&s.terms), f.tank(&s.terms));
        let lamp = s.terms.takes(Want::Lamp(f.level, f.room));
        let lit = set.map_or(Vec::new(), |(set, least)| set.lit(least, lamp));
        let (more, own): (Vec<_>, Vec<_>) = lit.iter().partition(|g| g.second);
        let mut own: Vec<_> = own.into_iter().map(|g| light(f.level, g)).collect();
        if let Some((at, yaw)) = table {
            cases.push((f.level, floor, at, yaw));
            // One of the three alone leaves both ends of the case dark.
            all.push((1, lights::small_tank(at, yaw).to_vec()));
        }
        // Its main lamp lights the whole room.
        let main = match own.iter().position(Light::is_wide) {
            Some(n) => own.remove(n),
            None => {
                // Under the spot in the middle. A weak one before the case on
                // its table, so that the pane stays clear.
                let [x, y] = floor.center();
                let at = world([x, y, f.level as f32 * WALL_HEIGHT + 2.05]);
                let (range, power) = if table.is_some() {
                    (4., 3000.)
                } else {
                    (10., 9000. * rooms::BRIGHT)
                };
                Light::new(at, f.style.light(), range, power)
            }
        };
        all.push((0, vec![main]));
        all.push((2, own));
        let area = (floor.max[0] - floor.min[0]) * (floor.max[1] - floor.min[1]);
        second.extend(more.into_iter().map(|g| (area, light(f.level, g))));
    }
    for (level, i, b) in &rooms.bare {
        if !is_furnished(&s.terms, rooms, *level, *i) {
            all.push((0, b[0].lamps.iter().map(|g| light(*level, g)).collect()));
        }
    }
    second.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.extend(second.into_iter().map(|(_, l)| (4, vec![l])));
    all.extend(lights::porch(plans, 0).map(|l| (1, vec![l])));
    for (n, h) in rooms.halls.iter().enumerate() {
        let first = h.kind == salon::Kind::Light && h.rank == 0;
        // A dark hall is worse than a lamp which nobody can see.
        if !first && !stands(&s.terms, rooms, n) {
            continue;
        }
        let turn = if first { 1 } else { 3 };
        let lamps = h.lamps.iter().map(|g| (turn, vec![light(h.level, g)]));
        all.extend(lamps);
    }
    all.sort_by_key(|l| l.0);
    let mut out = Vec::new();
    for (_, own) in all {
        if out.len() + own.len() <= most {
            out.extend(own);
        }
    }
    // No pane of a tank shows a lamp of this storey as a bright point.
    for (level, _, d) in &s.tanks {
        for l in &mut out {
            *l = lights::before(*l, *level, d);
        }
    }
    lights::calm(&mut out, plans, &faces(plans, s, rooms));
    for (level, floor, at, yaw) in cases {
        lights::clear_pane(&mut out, level, floor, at, yaw);
    }
    out
}

/// The walls and floors on which the lamps shine.
pub(super) fn faces(plans: &[Plan], s: &Shell, rooms: &Rooms) -> lights::Faces {
    let stone = |floor| match floor {
        Material::Stone => Stone::Grey,
        Material::Marble => Stone::Pale,
    };
    let own = |level: usize, i: usize, r: &Room| {
        let floor = rooms.interior.floor_of(level, i, r.spec.finish);
        let laid = s.terms.takes(Want::Floor(level, i));
        let floor = if laid {
            floor
        } else {
            rooms.interior.house.ground()
        };
        [rooms.interior.style_of(level, i).wall(), stone(floor)]
    };
    let level = |(n, p): (usize, &Plan)| {
        let all = p.rooms.iter().enumerate();
        all.map(|(i, r)| own(n, i, r)).collect()
    };
    let house = rooms.interior.house;
    lights::Faces {
        halls: [house.wall(), stone(house.ground())],
        rooms: plans.iter().enumerate().map(level).collect(),
        // White posts stand between the windows of a classic house.
        posts: house == Style::Classic,
    }
}

/// Made to shine, so it needs a lamp.
pub(super) fn is_fixture(name: &str) -> bool {
    name.contains("_light_")
}

/// A lamp under the fixture or beside its shade. The one of a flat ceiling lamp
/// is far below it, where it does not burn out the ceiling.
pub(super) fn is_lit(p: &Piece, lights: &[Light]) -> bool {
    const BESIDE: f32 = 0.6;
    // It is 2.05 m over the floor under every ceiling.
    const BELOW: [f32; 2] = [0.75, super::envelope::HIGHEST - 2.05];
    let Some([low, high]) = rooms::bounds(&p.prop) else {
        return false;
    };
    let over = low[2] - p.level as f32 * WALL_HEIGHT;
    let under = BELOW[usize::from(over > WALL_HEIGHT * 0.5)];
    lights.iter().any(|l| {
        let at: [f32; 3] = std::array::from_fn(|i| l.position()[i] - super::ORIGIN[i]);
        let away = [0, 1].map(|i| at[i] - (low[i] + high[i]) * 0.5);
        away[0].hypot(away[1]) < BESIDE && low[2] - under < at[2] && at[2] < high[2]
    })
}

/// The rooms by floor and number, and `None` for the hall of a floor, which
/// have light and no fixture it could come from.
pub(super) fn without_fixture(
    plans: &[Plan],
    s: &Shell,
    lights: &[Light],
) -> Vec<(usize, Option<usize>)> {
    let all = s.furnishings.iter().flatten();
    let lit: Vec<&Piece> = all
        .filter(|p| is_fixture(p.name) && is_lit(p, lights))
        .collect();
    let places = plans.iter().enumerate().flat_map(|(level, plan)| {
        let rooms = (0..plan.rooms.len()).map(Some);
        rooms.chain([None]).map(move |room| (level, room))
    });
    let bare = places.filter(|&(level, room)| {
        let rooms = &plans[level].rooms;
        !lit.iter().any(|p| {
            let within = |i: usize| p.within(rooms[i].floor);
            p.level == level && (0..rooms.len()).find(|&i| within(i)) == room
        })
    });
    bare.collect()
}

/// The same for the log, and every lamp of a hall which has none, for lack of
/// objects.
pub(super) fn unseen(plans: &[Plan], s: &Shell, lights: &[Light]) -> Vec<String> {
    let bare = without_fixture(plans, s, lights).into_iter();
    let rooms = bare.filter_map(|(level, room)| {
        let kind = plans[level].rooms[room?].spec.kind;
        let floor = level + 1;
        Some(format!(
            "level {floor} {kind:?}: light without a lamp to see, no objects left for one"
        ))
    });
    let mut out: Vec<_> = rooms.collect();
    let all = s.furnishings.iter().flatten();
    let fixtures: Vec<&Piece> = all.filter(|p| is_fixture(p.name)).collect();
    for l in lights.iter().filter(|l| l.needs_fixture()) {
        let [x, y, z] = std::array::from_fn(|i| l.position()[i] - super::ORIGIN[i]);
        let level = (z / WALL_HEIGHT) as usize;
        let mut rooms = plans.get(level).into_iter().flat_map(|p| &p.rooms);
        let hall = !rooms.any(|r| l.within(level, r.floor));
        if hall && !fixtures.iter().any(|p| is_lit(p, std::slice::from_ref(l))) {
            let floor = level + 1;
            out.push(format!(
                "level {floor} hall: the lamp at {x:.1}, {y:.1} has no fixture, no objects left for it"
            ));
        }
    }
    out
}

/// What every room was given, for the log and the record.
pub(super) fn report(plans: &[Plan], s: &Shell, rooms: &Rooms) -> Vec<String> {
    let mut out = Vec::new();
    for f in &rooms.fitted {
        let kind = plans[f.level].rooms[f.room].spec.kind;
        let name = format!(
            "room {} {} {kind:?} {}",
            f.level + 1,
            f.room + 1,
            f.style.id()
        );
        let line = if !s.terms.takes(Want::Room(f.level, f.room)) {
            format!("{name}: no objects left for it")
        } else if let Some((set, least)) = f.set(f.step(&s.terms), f.tank(&s.terms)) {
            let floor = plans[f.level].rooms[f.room].floor;
            let here = |p: &&Piece| p.level == f.level && p.within(floor);
            let n = s.furnishings.iter().flatten().filter(here).count();
            format!(
                "{name}: {} set for the {:?} wall, {n} objects, {} of {} pieces fit, order {least} and up",
                if set.full { "full" } else { "small" },
                set.feature,
                set.items.len(),
                set.whole,
            )
        } else {
            format!("{name}: aquarium only")
        };
        out.push(line);
    }
    out
}
