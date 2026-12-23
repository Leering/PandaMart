//! A drawing as the design desk has it and the house the builder makes of it.
//! The board and the table model both take their picture from here, so they
//! can only show what will be built. No game calls here.
use super::super::Role;
use super::super::architect::SOLD_FLOORS;
use super::super::mansionplan::edit::{HouseChoice, Layout, Placement};
use super::super::mansionplan::{
    self, Attachment, Axis, Plan, Rect, RoomKind, WALL_HEIGHT,
    reef::{self, Unfit},
    walls,
};
use super::super::onemodel;
use super::super::plots::{PLOTS, Refusal as NoPlot};
use super::budget::{Group, Want};
use super::choice::{Side, Style};
use super::house::{self, Bar, Caps, Choices, FULL, House, NO_STAIRS};
use super::interior::{Feature, Furniture, Interior, Material};
use super::rooms::KEEP;
use super::sheet::{self, Field, Look, Plate, Stone};
use super::site::{Site, Staged, Stand, turned};
use super::way::{self, Blocked, Way};
use super::{
    Extra, ORIGIN, collection, facade, finish, furnish, jamb, mm3, oak, paint, plot, rooms, salon,
    sets, ship, tread, world,
};

/// The choices of a drawing, ground floor first, in the builder's own form.
pub(super) fn choices(layouts: &[Layout]) -> Choices {
    let style = layouts.first().and_then(|l| l.choice.style);
    let mut out = Choices::styled(style, Interior::default());
    out.exterior.floor = layouts.first().and_then(|l| l.choice.floor);
    out.interior.mood = layouts.first().and_then(|l| l.choice.light);
    out.interior.garden = layouts.first().and_then(|l| l.choice.garden);
    for (level, layout) in layouts.iter().enumerate() {
        for (side, amount) in Side::ALL.into_iter().zip(layout.windows) {
            out.exterior.set_windows(level, side, amount);
        }
        for (i, p) in layout.rooms.iter().enumerate() {
            out.interior.set_room(level, i, p.choice);
        }
    }
    out.stair = layouts.first().and_then(|l| l.choice.stair).into();
    out
}

/// The choices for a survey. Lines about the rooms in its plan file take the
/// place of the ones in the drawing, and `style` that of the house style.
pub(super) fn surveyed(
    layouts: &[Layout],
    file: Option<&str>,
    style: Option<Style>,
) -> Result<Choices, String> {
    let drawn = choices(layouts);
    let interior = match file.map(Interior::from_file).transpose()? {
        Some(i) if i != Interior::default() => i,
        _ => drawn.interior,
    };
    let mut out = Choices::styled(style, interior);
    let style = out.exterior.style;
    out.exterior = drawn.exterior;
    out.exterior.style = style;
    out.stair = drawn.stair;
    let lines = file.and_then(|f| std::fs::read_to_string(f).ok());
    let has = |line: &str| lines.iter().any(|t| t.lines().any(|l| l == line));
    out.exterior.pale_floor = has("pm_survey 1 floor plaster");
    out.exterior.shoot = has("pm_survey 1 glass shoot");
    out.interior.glow.pale = has("pm_survey 1 tank glow pale");
    out.interior.glow.blue = has("pm_survey 1 tank glow blue");
    Ok(out)
}

/// Walls and floors of a style in the words of the desk. `floor` is the one
/// the player chose.
pub(crate) fn materials(style: Style, floor: Option<Material>) -> [&'static str; 2] {
    [
        match style.wall() {
            Stone::Grey => "Grey walls",
            _ => "Pale walls",
        },
        match floor.unwrap_or(style.ground()) {
            Material::Stone => "Stone floors",
            Material::Marble => "Marble floors",
        },
    ]
}

/// The floor of a room of this house.
pub(crate) fn floor_of(house: &HouseChoice, p: &Placement) -> Material {
    let mut interior = Choices::styled(house.style, Interior::default()).interior;
    interior.floor = house.floor;
    interior.set_room(0, 0, p.choice);
    interior.floor_of(0, 0, p.room.spec.finish)
}

/// Whether rooms of this type have anything on the wall of the main piece
/// which goes away without a feature wall.
pub(crate) fn hangs_art(kind: RoomKind) -> bool {
    use super::rooms::{Pose, Wall};
    let all = Style::ALL
        .into_iter()
        .flat_map(|s| [false, true].map(|full| sets::set(kind, s, full)));
    let mut parts = all.flat_map(|s| s.parts);
    parts.any(|p| p.is_hung() && p.wall == Wall::Feature && p.pose != Pose::Screen)
}

/// What a piece of the house is to someone who looks at a model of it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum Kind {
    /// Walls, piers and frames which face the outside.
    Outside,
    Roof,
    Glass,
    Floor,
    /// Treads and what they stand on.
    Stair,
    /// Wood which fills the hollow of a pier. See `cores`.
    Core,
    /// Walls between the rooms and the linings of the outside walls.
    Inside,
    Furniture,
    Ceiling,
    /// What hangs from a ceiling.
    Hung,
}

/// Which models of a house show a piece.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Seen {
    Always,
    /// Only the model of its floor.
    Floor,
    /// Only the model of the whole house.
    House,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Part {
    pub level: usize,
    pub kind: Kind,
    pub seen: Seen,
    /// Place of a piece of furniture among the others, from 0 for the bed of
    /// a bedroom or the sofa of a hall.
    pub turn: u8,
    /// Pose in metres about the middle of the front wall, as drawn.
    pub prop: Extra,
}

impl Part {
    /// Of a house with too many pieces a model keeps the lowest ones. What a
    /// room is for shows more than the walls between the rooms.
    pub(crate) fn order(&self) -> (Kind, u8) {
        match self.kind {
            Kind::Furniture if self.turn == 0 => (Kind::Floor, 1),
            kind => (kind, self.turn),
        }
    }
}

impl Part {
    /// The outside, the roof, the glass and the floors.
    pub(crate) fn plain(&self) -> bool {
        self.order() < (Kind::Floor, 1)
    }

    /// Its box, in metres about the middle of the front wall.
    pub(crate) fn bounds(&self) -> Option<[[f32; 3]; 2]> {
        let mut p = self.prop;
        p.at = std::array::from_fn(|i| p.at[i] + ORIGIN[i]);
        Some(facade::around_pose(&p)?.1)
    }
}

/// A flight as one floor sees it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Stair {
    pub area: [f32; 4],
    /// The way somebody walks to the other floor, one metre long.
    pub walk: [f32; 2],
    /// Treads within the area.
    pub steps: usize,
    pub side: super::super::mansionplan::Side,
}

/// One floor as the board draws it, in the metres of the drawing. Boxes are
/// [low x, low y, high x, high y].
#[derive(Clone, Default, PartialEq, Debug)]
pub(crate) struct Storey {
    pub glass: Vec<[f32; 4]>,
    pub furniture: Vec<[f32; 4]>,
    pub water: Vec<[f32; 4]>,
    /// What lies in the middle of each room.
    pub floors: Vec<Option<Ground>>,
    /// To the next floor and to the one below.
    pub up: Option<Stair>,
    pub down: Option<Stair>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Ground {
    Oak,
    Stone,
    Marble,
}

/// A part of the house which the builder leaves out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Missing {
    /// All furniture of a room, by floor and index. The objects ran out.
    Room(usize, usize),
    /// No arrangement fits this room.
    Space(usize, usize),
    /// A larger set or a larger aquarium.
    Upgrade(usize, usize),
    /// The floor of the style or of the player.
    Floor(usize, usize),
    /// The room is too large for the floor which the player chose.
    Wide(usize, usize),
    /// Only the small set has a place in this room.
    Tight(usize, usize),
    /// The main piece has no place at the wall which the player chose.
    Wall(usize, usize),
    /// The tank along the wall. A table carries a small one instead. Without a
    /// reason in the room the objects ran out.
    Tank {
        level: usize,
        room: usize,
        why: Option<Unfit>,
    },
    Hall,
    /// The room has light, and the objects did not reach for a lamp.
    Lamp(usize, usize),
    /// No road leads to the plot.
    Garage,
    /// All furniture in the middle of the entrance hall, for want of objects or
    /// of space.
    Entrance {
        full: bool,
    },
    /// The garden which the player chose, for want of objects or of space.
    Garden {
        full: bool,
    },
}

impl Missing {
    /// All furniture of a room or of the entrance hall. The objects ran out.
    pub(crate) fn whole_room(&self) -> bool {
        matches!(self, Self::Room(..) | Self::Entrance { full: true })
    }
}

/// A lamp of the house, for the model.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Lamp {
    pub level: usize,
    /// In metres about the middle of the front wall, as drawn.
    pub at: [f32; 3],
    pub color: [u64; 3],
    pub range: f32,
    pub power: f32,
    /// What the mood which the player chose does to the power.
    pub tone: f32,
}

/// Why no house can go up.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Refusal {
    pub level: Option<usize>,
    /// What the player can do about it.
    pub advice: String,
    /// In the words of the builder, for the log.
    pub why: String,
}

/// The builder's own answer for the stairs of a drawing. None if they fit.
fn no_way(layouts: &[Layout]) -> Option<Blocked> {
    let plans: Option<Vec<_>> = layouts.iter().map(|l| l.plan().ok()).collect();
    way::refused(&plans?, choices(layouts))
}

/// Most drawings which `in_the_way` tries, for a player waits for the answer.
const TRIES: usize = 160;

/// The smallest room, or else two, without which the stairs of a drawing find a
/// place, by floor and room. None if they have one, or if that is not enough.
fn in_the_way(layouts: &[Layout]) -> Option<Vec<(usize, usize)>> {
    no_way(layouts)?;
    let clear = |gone: &[(usize, usize)]| {
        let mut left = layouts.to_vec();
        for (level, l) in left.iter_mut().enumerate() {
            let mut i = 0..;
            l.rooms
                .retain(|_| !gone.contains(&(level, i.next().unwrap())));
        }
        left.iter().all(|l| l.plan().is_ok()) && no_way(&left).is_none()
    };
    let area = |&(level, i): &(usize, usize)| {
        let r = layouts[level].rooms[i].room.floor;
        (r.max[0] - r.min[0]) * (r.max[1] - r.min[1])
    };
    let floors = layouts.iter().enumerate();
    let mut rooms: Vec<_> = floors
        .flat_map(|(level, l)| (0..l.rooms.len()).map(move |i| (level, i)))
        .collect();
    if !clear(&rooms) {
        return None;
    }
    rooms.sort_by(|a, b| area(a).total_cmp(&area(b)));
    if let Some(&one) = rooms.iter().find(|&&r| clear(&[r])) {
        return Some(vec![one]);
    }
    let pairs = (1..rooms.len()).flat_map(|b| (0..b).map(move |a| [a, b]));
    let mut pairs = pairs.map(|p| p.map(|i| rooms[i])).take(TRIES);
    pairs.find(|p| clear(p)).map(|mut p| {
        p.sort_unstable();
        p.to_vec()
    })
}

/// What the player can do about stairs without a place, in two lines. `floors`
/// are the ones drawn.
fn make_way(layouts: &[Layout], floors: usize) -> Option<String> {
    let rooms = in_the_way(layouts)?;
    // The kind of the room, or its number on the board where another one on
    // its floor has the same or the line would get too long.
    let name = |&(level, i): &(usize, usize), short: bool| {
        let all = &layouts[level].rooms;
        let kind = all[i].room.spec.kind;
        let alone = all.iter().filter(|p| p.room.spec.kind == kind).count() == 1;
        let label = super::super::architect::room_label(kind);
        match (floors > 1, alone && !short) {
            (true, true) => format!("Floor {} {label}", level + 1),
            (true, false) => format!("Floor {} room {}", level + 1, i + 1),
            (false, true) => label.into(),
            (false, false) => format!("Room {}", i + 1),
        }
    };
    Some(match rooms.as_slice() {
        [a, b] => {
            let [a, b] = [a, b].map(|r| name(r, true));
            format!(
                "{a} and {} block the stairs.\nMove or shrink them.",
                b.to_lowercase()
            )
        }
        rooms => format!(
            "{} blocks the stairs.\nMove or shrink it.",
            name(&rooms[0], false)
        ),
    })
}

impl Refusal {
    pub(crate) fn of(plans: &[Plan], layouts: &[Layout], why: String) -> Self {
        let bad = plans.iter().zip(0..).find_map(|(p, level)| {
            let e = walls::panels(p).err()?;
            Some((level, e.reason()))
        });
        let floor = |s: &str| s.split(':').next()?.parse::<usize>().ok()?.checked_sub(1);
        if let Some(level) = why.strip_prefix("floor ").map(floor) {
            let stairs = why.contains(NO_STAIRS).then(|| no_way(layouts)).flatten();
            let advice = match (&stairs, level) {
                (Some(b), _) => match make_way(layouts, plans.len()) {
                    Some(way) => way.replace('\n', " "),
                    None => b.advice(),
                },
                (None, Some(1..)) => "Remove it or make the house smaller.".into(),
                (None, _) => "Make the house smaller.".into(),
            };
            return Self {
                level: stairs.map_or(level, |b| Some(b.level)),
                advice,
                why,
            };
        }
        if let Some((level, reason)) = bad {
            return Self {
                level: Some(level),
                advice: reason.into(),
                why,
            };
        }
        if house::is_full(&why) {
            return Self {
                level: None,
                advice: "Make the house smaller.".into(),
                why,
            };
        }
        // The look around the house ends with the place of the first fault.
        let height = why.rsplit(' ').next().and_then(|z| z.parse::<f32>().ok());
        let level = height.map(|z| (z.max(0.) / WALL_HEIGHT) as usize);
        Self {
            level: level.filter(|&l| l < plans.len()),
            advice: "Move a room or a door.".into(),
            why,
        }
    }

    /// The advice, if the house is refused for its stairs.
    pub(crate) fn stairs(&self) -> Option<&str> {
        self.why.contains(NO_STAIRS).then_some(&self.advice)
    }

    /// What the player reads, at the desk and before a purchase.
    pub(crate) fn sentence(&self, floors: usize) -> String {
        refusal(floors, self.level, &self.advice)
    }
}

/// Why no house can go up, and what the player can do about it.
pub(crate) fn refusal(floors: usize, level: Option<usize>, advice: &str) -> String {
    match level.filter(|_| floors > 1) {
        Some(level) => format!("Floor {} cannot be built. {advice}", level + 1),
        None => format!("This house cannot be built. {advice}"),
    }
}

/// Objects for furniture, as the builder counts them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Space {
    pub left: usize,
    /// What the garage takes of them, or would take with `BAYS`.
    pub garage: Option<usize>,
    /// What one more floor takes with its stairs, or why there is none. Every
    /// room keeps at least its small set. A house with all the floors one can
    /// buy (`SOLD_FLOORS`) is not looked at.
    pub floor: Result<usize, Bar>,
    /// Without the garage there would be one more floor.
    pub raises: bool,
    /// Without the garage fewer rooms would stay empty.
    pub furnishes: bool,
    /// The house has no garage, and with `BAYS` on either side, attached or not,
    /// it would have no plot. In most places a drive would not reach the ground.
    pub shut: bool,
}

/// The garage which a house without one is compared with.
pub(crate) const BAYS: u8 = 2;

/// A drawing after the builder has been over it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Shown {
    pub storeys: Vec<Storey>,
    /// Every visible piece, without the ones a visitor never sees.
    pub parts: Vec<Part>,
    /// Without the ones in the tanks.
    pub lamps: Vec<Lamp>,
    /// The parts are plain walls then.
    pub refused: Option<Refusal>,
    pub missing: Vec<Missing>,
    /// Aquariums with the tank along the wall, by floor and room.
    pub tanks: Vec<(usize, usize)>,
    /// The main piece of each room which has a choice of them.
    pub main: Vec<(usize, usize, &'static str)>,
    /// Outside walls which a room keeps closed although the player wants the
    /// most glass there, by floor and room and its place in `Layout::windows`.
    pub closed: Vec<(usize, usize, usize)>,
    /// Objects of the whole house.
    pub objects: usize,
    pub space: Space,
    /// Which rooms block the stairs to one more floor, in two lines.
    pub blocked: Option<String>,
    /// The house has a roof of dark wood. It would not stand out from ground
    /// of the same wood.
    pub dark: bool,
}

/// The desk does not know how full the table of the game will be. It counts
/// with the limit of the house itself.
pub(crate) const EMPTY_STREET: (i32, u32) = (12, 400);
/// A house as it is made in this session, with a model for each floor or of
/// single parts.
fn caps(models: bool) -> Caps {
    Caps {
        pool: Some(EMPTY_STREET),
        glazing: true,
        models,
        alone: false,
        down: 0,
        most: super::models::Most::USUAL,
    }
}

/// Rooms with the entrance hall which get no furniture because the objects ran
/// out.
fn empty(missing: &[Missing]) -> usize {
    missing.iter().filter(|m| m.whole_room()).count()
}

/// A drawing where the desk counts it, so that it promises no more than a plot
/// keeps. The steps from the ground to the entrance take 2 to 12 objects.
struct Stood {
    plans: Vec<Plan>,
    choices: Choices,
    site: Site,
    /// Whether any plot has space for the house, or a reason for the player.
    plot: Result<(), &'static str>,
    /// Objects which its shell leaves for furniture there.
    spare: Result<usize, Bar>,
}

/// What helps a house which has a plot only without its garage.
const NO_GARAGE: &str = "The garage has no space. Draw fewer bays or change its side.";

/// `home` is the plot of the owned house. Without one this is the plot which
/// leaves the drawing the fewest objects. Takes some 25 ms.
fn stood(layouts: &[Layout], home: Option<&str>, models: bool) -> Option<Stood> {
    let (plans, choices, lots) = lots(layouts, home)?;
    let spare = |l: &plot::Lot| house::spare(&l.plans, choices, l.site, caps(models));
    let lots = lots.map(|lots| lots.into_iter().map(|l| (spare(&l), l)));
    let lot = lots.map(|lots| lots.min_by_key(|(spare, _)| spare.unwrap_or(0)));
    Some(match lot {
        Ok(Some((spare, lot))) => Stood {
            plans: lot.plans,
            choices,
            site: lot.site,
            plot: Ok(()),
            spare,
        },
        lot => Stood {
            plans,
            choices,
            site: Site::SURVEY,
            plot: Err(lot.err().unwrap_or_default()),
            spare: Err(Bar::Objects),
        },
    })
}

/// The floors of a drawing and the plots which take it, or what the player can
/// do if there is none.
type Lots = (Vec<Plan>, Choices, Result<Vec<plot::Lot>, &'static str>);

fn lots(layouts: &[Layout], home: Option<&str>) -> Option<Lots> {
    let plans: Result<Vec<_>, _> = layouts.iter().map(Layout::plan).collect();
    let (plans, choices) = (plans.ok()?, choices(layouts));
    let plots = PLOTS.iter().filter(|p| home.is_none_or(|id| id == p.id));
    let (mut lots, mut garage) = (Vec::new(), false);
    for lot in plots.map(|p| plot::on(p, &plans)) {
        garage |= lot
            .as_ref()
            .is_err_and(|why| *why == NoPlot::NoGarage.to_string());
        lots.extend(lot);
    }
    let none = match (garage, home) {
        (true, _) => NO_GARAGE,
        (_, Some(_)) => "Your plot has no space for it. Make it smaller.",
        _ => "No plot has space for it. Make it smaller.",
    };
    let lots = if lots.is_empty() { Err(none) } else { Ok(lots) };
    Some((plans, choices, lots))
}

/// Resolve a drawing and up to three others which it is compared with. Each
/// takes 40 to 90 ms, so not on the game's thread. `home` is the plot of the
/// owned house.
pub(crate) fn shown_at(layouts: &[Layout], home: Option<&str>) -> Shown {
    // The tests look at the houses of nearly all players.
    shown_as(layouts, home, cfg!(test) || onemodel::on())
}

/// The same for a house of `models` or of single parts.
pub(crate) fn shown_as(layouts: &[Layout], home: Option<&str>, models: bool) -> Shown {
    let Some(at) = stood(layouts, home, models) else {
        let why = "Check the walls and doors for conflicts.";
        return Shown::refused(&[], layouts, why.into());
    };
    let Stood { plans, choices, .. } = &at;
    let (plans, choices) = (plans.as_slice(), *choices);
    let house = match (
        house::resolve(plans, choices, at.site, caps(models)),
        at.plot,
    ) {
        (Ok(_), Err(advice)) => Shown::no_plot(plans, layouts, advice),
        (Ok(h), Ok(())) => {
            let mut shown = Shown::of(plans, &h, choices.interior, models);
            let drawn = layouts.iter().any(|l| l.garage.bays > 0);
            if drawn && plans[0].garage.bays.is_empty() {
                shown.missing.insert(0, Missing::Garage);
            }
            let own = [h.spare(), empty(&shown.missing)];
            let space = Space::of(layouts, home, models, at.spare.ok(), own);
            let stairs = space.floor == Err(Bar::Stairs);
            let way = || make_way(&taller(layouts), layouts.len());
            Shown {
                space,
                blocked: stairs.then(way).flatten(),
                ..shown
            }
        }
        (Err(why), _) => Shown::refused(plans, layouts, why),
    };
    Shown {
        dark: choices.exterior.style == Style::DarkClub,
        ..house
    }
}

#[cfg(test)]
pub(crate) fn shown(layouts: &[Layout]) -> Shown {
    shown_at(layouts, None)
}

/// The drawing with one more floor and no rooms on it.
fn taller(layouts: &[Layout]) -> Vec<Layout> {
    let mut out = layouts.to_vec();
    out.extend(layouts.last().map(|top| Layout {
        upstairs: true,
        rooms: Vec::new(),
        windows: Default::default(),
        ..top.clone()
    }));
    out
}

impl Space {
    const NONE: Self = Self {
        left: 0,
        garage: None,
        floor: Err(Bar::Objects),
        raises: false,
        furnishes: false,
        shut: false,
    };

    /// Two houses are compared by their shells: `now` is what the one of this
    /// drawing leaves for furniture (`Stood::spare`). `left` and `bare`, the
    /// number of empty rooms, are of the finished one.
    fn of(
        layouts: &[Layout],
        home: Option<&str>,
        models: bool,
        now: Option<usize>,
        [left, bare]: [usize; 2],
    ) -> Self {
        let caps = caps(models);
        let stood = |layouts: &[Layout]| stood(layouts, home, models);
        let drawn = |layouts: &[Layout]| {
            let at = stood(layouts).ok_or(Bar::Stairs)?;
            at.plot.is_ok().then_some(at).ok_or(Bar::Objects)
        };
        let bare_of = |s: &Stood| {
            let h = house::resolve(&s.plans, s.choices, s.site, caps);
            let h = h.map_err(|_| Bar::Objects)?;
            Ok(empty(&missing(&s.plans, &h, s.choices.interior)))
        };
        let furnished = |layouts: &[Layout]| {
            let at = drawn(layouts)?;
            let left = at.spare?;
            match bare_of(&at)? {
                0 => Ok(left),
                _ => Err(Bar::Objects),
            }
        };
        let parked = layouts.iter().any(|l| l.garage.bays > 0);
        let other = |l: &Layout| l.with_bays(if parked { 0 } else { BAYS });
        let other: Vec<_> = layouts.iter().map(other).collect();
        let with = stood(&other);
        let stands = |side, attachment| {
            let mut all = other.clone();
            for l in &mut all {
                (l.garage.side, l.garage.attachment) = (side, attachment);
            }
            lots(&all, home).is_some_and(|(.., lots)| lots.is_ok())
        };
        let no = !parked && with.as_ref().is_some_and(|at| at.plot == Err(NO_GARAGE));
        let mut ways = [mansionplan::Side::Left, mansionplan::Side::Right].into_iter();
        let either =
            |side| stands(side, Attachment::Attached) || stands(side, Attachment::Detached);
        let shut = no && !ways.any(either);
        let with = with.filter(|at| at.plot.is_ok());
        let garage = now.zip(with.and_then(|at| at.spare.ok()));
        // In a house of models it may take none, where it saves windows. It then
        // has no number: the desk must not say that the house gains by it.
        let garage = garage.map(|(now, other)| {
            let [with, without] = if parked { [now, other] } else { [other, now] };
            without.saturating_sub(with)
        });
        let sold = layouts.len() < SOLD_FLOORS;
        let more = |layouts: &[Layout]| furnished(&taller(layouts));
        let floor = if sold {
            more(layouts)
        } else {
            Err(Bar::Objects)
        };
        let full = sold && floor == Err(Bar::Objects);
        let now = now.unwrap_or_default();
        Self {
            left,
            // A plot without a road takes no garage anyway.
            garage: garage.filter(|&n| n > 0),
            floor: floor.map(|then| now.saturating_sub(then)),
            raises: parked && full && more(&other).is_ok(),
            furnishes: parked
                && bare > 0
                && drawn(&other).is_ok_and(|at| bare_of(&at).is_ok_and(|n| n < bare)),
            shut,
        }
    }
}

/// Everything a player can see of the house of a drawing, for a comparison.
#[cfg(test)]
pub(in super::super) fn built(layouts: &[Layout]) -> Result<String, String> {
    let plans: Result<Vec<_>, _> = layouts.iter().map(Layout::plan).collect();
    let plans = plans.map_err(|e| format!("{e:?}"))?;
    let h = house::resolve(&plans, choices(layouts), Site::SURVEY, caps(true))?;
    let mut all: Vec<_> = h.shell.pieces.iter().map(|p| format!("{p:?}")).collect();
    all.extend(h.lights.iter().map(|l| format!("{l:?}")));
    all.sort_unstable();
    Ok(format!("mirrored {}\n{}", h.stand.mirrored, all.join("\n")))
}

/// For a drawing on which the builder stopped.
pub(crate) fn failed(layouts: &[Layout]) -> Shown {
    let plans: Vec<_> = layouts.iter().filter_map(|l| l.plan().ok()).collect();
    Shown::refused(&plans, layouts, "the builder stopped".into())
}

impl Shown {
    /// The whole house for a model with so many places, and how many floors of
    /// it if that is not all. What stands there has all of its outside, its
    /// glass and its floors, so no wall has a hole.
    pub(crate) fn on_table(&self, places: usize) -> (Vec<Part>, Option<usize>) {
        let fits = |parts: &[Part]| parts.iter().filter(|p| p.plain()).count() <= places;
        let all = self.parts.iter().filter(|p| p.seen != Seen::Floor);
        let all: Vec<_> = all.copied().collect();
        if fits(&all) {
            return (all, None);
        }
        let all = without_covered(all);
        if fits(&all) {
            return (all, None);
        }
        let lower = (1..self.storeys.len()).rev();
        let mut lower = lower.map(|n| (without_covered(self.first(n)), Some(n)));
        let first = lower.find(|(parts, n)| *n == Some(1) || fits(parts));
        first.unwrap_or((all, None))
    }

    /// The house up to a floor which is open like the model of that floor
    /// alone. Its stairs would end in the air.
    fn first(&self, floors: usize) -> Vec<Part> {
        let top = floors as f32 * WALL_HEIGHT + 0.05;
        let sheets = self.parts.iter().filter(|p| p.seen == Seen::House);
        let sheets: Vec<_> = sheets.filter_map(|p| Some((*p, p.bounds()?))).collect();
        let (low, high): (Vec<_>, Vec<_>) = sheets.iter().partition(|(_, b)| b[1][2] <= top);
        // A sheet of several floors gives way to what these floors show of it.
        let of_high = |p: &Part| {
            let Some([a, b]) = p.bounds() else {
                return false;
            };
            let mut at: [f32; 3] = std::array::from_fn(|i| (a[i] + b[i]) * 0.5);
            at[2] = p.level as f32 * WALL_HEIGHT + EYE;
            let on =
                |[c, d]: [[f32; 3]; 2]| (0..3).all(|i| c[i] - 0.05 < at[i] && at[i] < d[i] + 0.05);
            high.iter().any(|(_, sheet)| on(*sheet))
        };
        let open = [Kind::Roof, Kind::Ceiling, Kind::Hung, Kind::Stair];
        let stays = |p: &&Part| match p.seen {
            Seen::House => false,
            Seen::Floor => p.level < floors && of_high(p),
            Seen::Always => {
                p.level + 1 < floors || p.level + 1 == floors && !open.contains(&p.kind)
            }
        };
        let own = self.parts.iter().filter(stays).copied();
        own.chain(low.iter().map(|(p, _)| *p)).collect()
    }

    /// Of a house which no plot takes, or not the owned one.
    fn no_plot(plans: &[Plan], layouts: &[Layout], advice: &str) -> Self {
        let why = "no plot takes this house".to_owned();
        Self {
            refused: Some(Refusal {
                level: None,
                advice: advice.into(),
                why: why.clone(),
            }),
            ..Self::refused(plans, layouts, why)
        }
    }

    fn of(plans: &[Plan], h: &House, interior: Interior, models: bool) -> Self {
        let hidden: Vec<Extra> = h.front.iter().flat_map(|f| f.hidden_parts()).collect();
        let stand = Stand {
            site: Site::SURVEY,
            mirrored: h.stand.mirrored,
        };
        let sets: Vec<Vec<Extra>> = h
            .shell
            .furnishings
            .iter()
            .map(|set| set.iter().map(|f| f.prop).collect())
            .collect();
        let sets: Vec<_> = sets.iter().map(Vec::as_slice).collect();
        let staged = Staged::new(stand, &h.shell.pieces, &sets);
        let ways = h.ways();
        let mut parts = Vec::new();
        let mut walls: Vec<Deep> = Vec::new();
        for (drawn, p) in h.shell.pieces.iter().zip(staged.asked()) {
            if hidden.contains(drawn) {
                continue;
            }
            let found = on_stairs(&p, &ways).or_else(|| sorted(&p, plans));
            let Some((level, kind)) = found else {
                continue;
            };
            let turn = match kind {
                Kind::Furniture => turn(h, drawn),
                _ => 0,
            };
            let part = |prop| Part {
                level,
                kind,
                seen: Seen::Always,
                turn,
                prop,
            };
            match Deep::of(&p, level, kind) {
                Some(d) if walls.iter_mut().any(|w| w.join(&d)) => {}
                Some(d) => walls.push(d),
                None => parts.push(part(p)),
            }
        }
        parts.extend(walls.iter().flat_map(Deep::parts));
        cut(&mut parts, plans.len());
        let mut water = vec![Vec::new(); plans.len()];
        for (level, _, r) in house::standing(&h.shell, &h.plans) {
            let (a, b) = (r.min, r.max);
            water[level].push(if h.stand.mirrored {
                [-b[0], a[1], -a[0], b[1]]
            } else {
                [a[0], a[1], b[0], b[1]]
            });
        }
        let storeys = plans.iter().zip(water).enumerate();
        let mut storeys: Vec<_> = storeys
            .map(|(level, (plan, water))| Storey::of(plan, level, &parts, water))
            .collect();
        for w in &ways {
            let stair = |r: Rect, turn: f32| {
                let on = |s: &&Rect| {
                    let c = s.center();
                    (0..2).all(|i| r.min[i] < c[i] && c[i] < r.max[i])
                };
                Some(Stair {
                    area: [r.min[0], r.min[1], r.max[0], r.max[1]],
                    walk: w.up.map(|v| v * turn),
                    steps: w.steps.iter().filter(on).count(),
                    side: w.side,
                })
            };
            storeys[w.level].up = stair(w.ground, 1.);
            storeys[w.level + 1].down = stair(w.opening, -1.);
        }
        parts.extend(cores(&parts, plans));
        for p in &mut parts {
            p.prop.at = std::array::from_fn(|i| p.prop.at[i] - ORIGIN[i]);
        }
        let lamps = h.lights.iter().filter_map(|l| {
            let (color, range, power, tone) = l.in_model()?;
            let at = stand.point(l.position());
            let at: [f32; 3] = std::array::from_fn(|i| at[i] - ORIGIN[i]);
            Some(Lamp {
                level: (at[2] / WALL_HEIGHT) as usize,
                at,
                color,
                range,
                power,
                tone,
            })
        });
        Self {
            storeys,
            parts,
            lamps: lamps.collect(),
            refused: None,
            missing: missing(plans, h, interior),
            tanks: (h.aquariums().into_iter())
                .filter(|a| a.2.is_none())
                .map(|(level, room, _)| (level, room))
                .collect(),
            main: main(h),
            closed: (h.shell.closed.iter())
                .map(|&(level, room, side)| {
                    let side = match side as usize {
                        i @ 2..4 if h.stand.mirrored => 5 - i,
                        i => i,
                    };
                    (level, room, side)
                })
                .collect(),
            objects: h.objects(models),
            space: Space::NONE,
            blocked: None,
            dark: false,
        }
    }

    /// Plain walls on a plain floor, for a drawing which cannot be built.
    fn refused(plans: &[Plan], layouts: &[Layout], why: String) -> Self {
        let mut parts = Vec::new();
        for (level, plan) in plans.iter().enumerate() {
            let z = level as f32 * WALL_HEIGHT;
            let part = |kind| {
                move |mut prop: Extra| {
                    prop.at = std::array::from_fn(|i| prop.at[i] - ORIGIN[i]);
                    Part {
                        level,
                        kind,
                        seen: Seen::Always,
                        turn: 0,
                        prop,
                    }
                }
            };
            let garage = (level == 0).then_some(plan.garage.floor);
            for area in std::iter::once(plan.house).chain(garage) {
                let most = Rect::between(area.min.map(|v| v - 0.4), area.max.map(|v| v + 0.4));
                let floor = Plate::fit(Stone::Grey, area, most);
                if let Some(p) = &floor {
                    parts.extend(p.lay(Stone::Grey, z, false).map(part(Kind::Floor)));
                }
            }
            for w in &plan.walls {
                let field = Field {
                    along: [w.low, w.high],
                    up: [z, z + WALL_HEIGHT - 0.4],
                    past: [0.05, 0.05, UNDER, 0.05],
                };
                // Marble. The bare partitions of a house stay life-size on the
                // table, or nothing shows that they do not.
                for t in sheet::leaves(field, Stone::Pale).into_iter().flatten() {
                    let (at, yaw) = if w.axis == Axis::Y {
                        ([w.at, t.along, t.up], 0.)
                    } else {
                        ([t.along, w.at, t.up], 90.)
                    };
                    let p = sheet::leaf(Stone::Pale, at, Look::Side(yaw), t.upright, t.k);
                    parts.push(part(Kind::Outside)(p));
                }
            }
        }
        Self {
            storeys: vec![Storey::default(); plans.len()],
            parts,
            lamps: Vec::new(),
            refused: Some(Refusal::of(plans, layouts, why)),
            missing: Vec::new(),
            tanks: Vec::new(),
            main: Vec::new(),
            closed: Vec::new(),
            objects: 0,
            space: Space::NONE,
            blocked: None,
            dark: false,
        }
    }
}

impl Storey {
    /// `parts` still stand on the survey site. `water` is where the wall tanks
    /// stand.
    fn of(plan: &Plan, level: usize, parts: &[Part], water: Vec<[f32; 4]>) -> Self {
        let here = |kind| {
            let of = parts
                .iter()
                .filter(move |p| (p.level, p.kind) == (level, kind));
            of.map(|p| &p.prop)
        };
        let base = level as f32 * WALL_HEIGHT;
        let stone = hiding(parts, level);
        // Glass beside a flight of stairs is no window.
        let window = |r: &[f32; 4]| {
            let i = usize::from(r[2] - r[0] > r[3] - r[1]);
            let at = (r[i] + r[i + 2]) * 0.5;
            let walls = [plan.house.min[i], plan.house.max[i]];
            walls.iter().any(|wall| (at - wall).abs() < 0.4)
        };
        // The sheets as the house has them, also those of several floors.
        let glass = parts
            .iter()
            .filter(|p| p.kind == Kind::Glass && p.seen != Seen::Floor)
            .filter_map(|p| Some(facade::around_pose(&p.prop)?.1))
            .filter(|[a, b]| (a[2]..b[2]).contains(&(base + EYE)))
            .flat_map(|pane| clear(pane, &stone))
            .filter(window)
            .collect();
        let furniture = here(Kind::Furniture)
            .filter_map(rooms::bounds)
            // Without rugs, pictures and what stands on a table.
            .filter(|[a, b]| {
                b[2] > base + 0.20 && a[2] < base + 0.35 && (0..2).all(|i| b[i] - a[i] > 0.30)
            })
            .map(|[a, b]| [a[0], a[1], b[0], b[1]])
            .collect();
        let floors = plan
            .rooms
            .iter()
            .map(|r| {
                let at = beside(r.floor, &water);
                here(Kind::Floor)
                    .filter_map(|p| Some((p, facade::around_pose(p)?.1)))
                    .filter(|(_, [a, b])| (0..2).all(|i| a[i] <= at[i] && at[i] <= b[i]))
                    .filter_map(|(p, _)| ground(p.model))
                    // The floor of a room goes in after the one of the house.
                    // The box of the grey stone reaches 5 cm over its face, so
                    // the heights tell nothing.
                    .last()
            })
            .collect();
        Self {
            glass,
            furniture,
            floors,
            water,
            ..Self::default()
        }
    }
}

/// The middle of a room, or of the larger part before the wall tank which
/// stands over it. A tank has a floor of its own.
fn beside(room: Rect, water: &[[f32; 4]]) -> [f32; 2] {
    let mut at = room.center();
    let over = |w: &&[f32; 4]| (0..2).all(|i| w[i] <= at[i] && at[i] <= w[i + 2]);
    let Some(w) = water.iter().find(over) else {
        return at;
    };
    let ends = |i: usize| [(i, room.min[i], w[i]), (i, w[i + 2], room.max[i])];
    let parts = [0, 1].into_iter().flat_map(ends);
    if let Some((i, a, b)) = parts.max_by(|a, b| (a.2 - a.1).total_cmp(&(b.2 - b.1))) {
        at[i] = (a + b) * 0.5;
    }
    at
}

/// Sailing boat, an ornament of 0.82 m with its mast 0.87 m high.
const BOAT: &str = "prop_am_boat_decoration_01a";
const BOAT_WIDE: f32 = 0.2764;

/// What a model of a house stands on, in metres about its middle with the
/// ground at 0. The ground is dark wood, or pale stone around a `dark` house.
/// Its foot of pale stone stands back a little and goes at least 60 mm down.
/// Along the far side lies a strip of water, `shore` deep.
pub(crate) fn stand(size: [f32; 2], shore: f32, dark: bool) -> Vec<Extra> {
    let [x, y] = size.map(|v| v * 0.5);
    let field = |back: f32, far: f32| Field {
        along: [back - x, x - back],
        up: [back - y, far],
        past: [0.; 4],
    };
    let top = if dark { Stone::Pale } else { Stone::Walnut };
    let land = sheet::cover(field(0., y - shore), top.size(), 0.01, 2.).unwrap_or_default();
    // The foot begins below the water, also under the thinner stone.
    let thick = land.first().map_or(0., |t| t.k * top.deep()).max(0.0105);
    let mut out: Vec<_> = land
        .iter()
        .map(|t| {
            let at = [t.along, t.up, t.layer(false) as f32 * -0.0005];
            sheet::leaf(top, at, Look::Up, t.upright, t.k)
        })
        .collect();
    let slabs = [sheet::SLAB_HIGH, sheet::SLAB_WIDE];
    let foot = sheet::cover(field(0.015, y - 0.015), slabs, 0.01, 3.).unwrap_or_default();
    out.extend(foot.iter().zip(0_u8..).map(|(t, i)| {
        let k = t.k * (1. - 0.002 * f32::from(i));
        let at = [t.along, t.up, -thick - sheet::SLAB_DEEP * k * 0.5];
        sheet::slab_flat(at, if t.upright { 90. } else { 0. }, k)
    }));
    let bed = Stone::SlimPale;
    let k = size[0] / bed.size()[1];
    let at = [0., y - bed.size()[0] * k * 0.5, -0.008];
    out.push(sheet::leaf(bed, at, Look::Up, true, k));
    let glass = sheet::BLUE_BOX.map(|v| v[2]);
    let k = size[0] / (sheet::BLUE_BOX[1][0] - sheet::BLUE_BOX[0][0]);
    let at = [0., y - (glass[1] - glass[0]) * k * 0.5, -0.0065];
    out.push(sheet::pinned(
        sheet::visual(sheet::BLUE, at, [-90., 0., 0.], k),
        sheet::middle(sheet::BLUE_BOX),
        at,
    ));
    // The boat takes most of the width of the water.
    let at = [-0.3 * size[0], y - 0.5 * shore, -0.006];
    out.push(sheet::pinned(
        sheet::visual(BOAT, at, [0.; 3], shore * 0.9 / BOAT_WIDE),
        [0.; 3],
        at,
    ));
    for p in &mut out {
        p.at = std::array::from_fn(|i| p.at[i] - ORIGIN[i]);
    }
    out
}

/// The builder makes a pier of a leaf on the outside and a lining inside. Next
/// to clear glass a model of that looks like two loose cards. So a leaf of
/// timber stands against the lining. It fills the pier and does not show from
/// inside the room. `parts` still stand on the survey site.
fn cores(parts: &[Part], plans: &[Plan]) -> Vec<Part> {
    let boxed = |p: &Part| Some(facade::around_pose(&p.prop)?.1);
    let mut out = Vec::new();
    for pier in parts {
        let thin = [Stone::Walnut, Stone::Timber].map(|s| mm3(s.model()));
        if !matches!(pier.kind, Kind::Outside | Kind::Inside) || !thin.contains(&pier.prop.model) {
            continue;
        }
        let Some([a, b]) = boxed(pier) else { continue };
        let across = usize::from(b[0] - a[0] > b[1] - a[1]);
        let along = 1 - across;
        if b[along] - a[along] > 2. {
            continue;
        }
        let house = plans[pier.level].house;
        let at = (a[across] + b[across]) * 0.5;
        let sides = [(house.min[across], 1.), (house.max[across], -1.)];
        let Some((wall, inward)) = sides.into_iter().find(|(w, _)| (at - w).abs() < 0.2) else {
            continue;
        };
        // How far behind the wall line the lining begins.
        let lining = parts
            .iter()
            .filter(|p| p.level == pier.level && p.kind == Kind::Inside)
            .filter_map(boxed)
            .filter(|[c, d]| d[across] - c[across] < 0.1)
            .filter(|[c, d]| c[along] < b[along] - 0.1 && d[along] > a[along] + 0.1)
            .map(|[c, d]| ((c[across] + d[across]) * 0.5 - wall) * inward)
            .filter(|deep| (0.04..0.3).contains(deep))
            .fold(0.15, f32::min);
        let face = wall + inward * (lining - 0.012);
        let [high, wide] = Stone::Timber.size();
        let k = (b[2] - a[2]) / high;
        let half = wide * k * 0.5;
        let ends = [a[along] + half, b[along] - half];
        let both = ends[1] - ends[0] > 0.02;
        for middle in ends.into_iter().take(1 + usize::from(both)) {
            let mut at = [0., 0., (a[2] + b[2]) * 0.5];
            (at[along], at[across]) = (middle, face);
            let yaw = 90. * across as f32 + if inward < 0. { 180. } else { 0. };
            out.push(Part {
                kind: Kind::Core,
                turn: 0,
                prop: sheet::leaf(Stone::Timber, at, Look::Side(yaw), true, k),
                ..*pier
            });
        }
    }
    out
}

/// Height over a floor at which one looks through its windows.
const EYE: f32 = 1.6;

/// Stone of a floor at eye height, outside or in the wall, which hides glass.
fn hiding(parts: &[Part], level: usize) -> Vec<[[f32; 3]; 2]> {
    let base = level as f32 * WALL_HEIGHT;
    parts
        .iter()
        .filter(|p| p.level == level && matches!(p.kind, Kind::Outside | Kind::Inside))
        .filter_map(|p| Some(facade::around_pose(&p.prop)?.1))
        .filter(|[a, b]| a[2] < base + 1.2 && b[2] > base + 2.)
        .collect()
}

/// Cuts the sheets of glass which pass several floors to the height of each
/// floor. The model of the whole house keeps the sheet, and that of one floor
/// gets the cuts. The house has such a sheet behind closed stone too, where
/// this leaves none.
fn cut(parts: &mut Vec<Part>, floors: usize) {
    let stone: Vec<_> = (0..floors).map(|l| hiding(parts, l)).collect();
    let mut cuts = Vec::new();
    for p in parts.iter_mut().filter(|p| p.kind == Kind::Glass) {
        let Some((_, [a, b])) = facade::around_pose(&p.prop) else {
            continue;
        };
        let shows = (0..floors).filter_map(|level| {
            let eye = level as f32 * WALL_HEIGHT + EYE;
            let spans = clear([a, b], &stone[level]);
            ((a[2]..b[2]).contains(&eye) && !spans.is_empty()).then_some((level, spans))
        });
        let shows: Vec<_> = shows.collect();
        if let [(level, _)] = shows[..] {
            p.level = level;
            let base = level as f32 * WALL_HEIGHT;
            if a[2] > base - UNDER && b[2] < base + WALL_HEIGHT + 0.05 {
                continue;
            }
        }
        let sheets = shows.iter().map(|(level, spans)| {
            let sheets = spans.iter().map(|s| sheets([a, b], *s, *level));
            let sheets = sheets.collect::<Option<Vec<_>>>()?.concat();
            let part = |prop| Part {
                level: *level,
                seen: Seen::Floor,
                prop,
                ..*p
            };
            Some(sheets.into_iter().map(part).collect::<Vec<_>>())
        });
        if let Some(all) = sheets.collect::<Option<Vec<_>>>()
            && !all.is_empty()
        {
            cuts.extend(all.concat());
            p.seen = Seen::House;
        }
    }
    parts.extend(cuts);
}

/// Sheets as high as one floor over what shows there of a larger one.
fn sheets([a, b]: [[f32; 3]; 2], span: [f32; 4], level: usize) -> Option<Vec<Extra>> {
    /// Up to here the glass must reach. It may go on up to the next floor.
    const TOP: f32 = 3.5;
    let across = usize::from(b[0] - a[0] > b[1] - a[1]);
    let along = 1 - across;
    let ends = [span[along], span[along + 2]];
    let base = level as f32 * WALL_HEIGHT;
    // The larger sheet has stone in front of its ends, or it would show there.
    let hidden = [ends[0] - a[along], b[along] - ends[1]];
    let of = |most: f32| {
        let [low, high] = hidden.map(|v| v.clamp(0., most));
        sheet::panes(Field {
            along: ends,
            up: [base, base + TOP],
            past: [low, high, UNDER - 0.1, WALL_HEIGHT - TOP],
        })
    };
    // Not into the window behind a pier, if it can be helped.
    let (pane, tiles) = of(0.25).or_else(|| of(f32::MAX))?;
    let place = |t: sheet::Tile| {
        let mut at = [0., 0., t.up];
        (at[along], at[across]) = (t.along, (a[across] + b[across]) * 0.5);
        sheet::pane(pane, at, along == 1, t.upright, t.k)
    };
    Some(tiles.into_iter().map(place).collect())
}

/// The parts of a pane without stone in front of it or behind it.
fn clear([a, b]: [[f32; 3]; 2], stone: &[[[f32; 3]; 2]]) -> Vec<[f32; 4]> {
    let across = usize::from(b[0] - a[0] > b[1] - a[1]);
    let along = 1 - across;
    let mut open = vec![[a[along], b[along]]];
    for [c, d] in stone {
        // A wall at right angles only ends at the pane.
        let beside = d[along] - c[along] > d[across] - c[across];
        if !beside || c[across] > b[across] + 0.3 || d[across] < a[across] - 0.3 {
            continue;
        }
        open = open
            .into_iter()
            .flat_map(|[lo, hi]| [[lo, hi.min(c[along])], [lo.max(d[along]), hi]])
            .filter(|[lo, hi]| hi - lo > 0.15)
            .collect();
    }
    open.into_iter()
        .map(|span| {
            let mut out = [a[0], a[1], b[0], b[1]];
            (out[along], out[along + 2]) = (span[0], span[1]);
            out
        })
        .collect()
}

/// Without the sheets of a floor which lie under one other. The floor of a
/// room goes in after the one of the house, see `Storey::of`.
fn without_covered(parts: Vec<Part>) -> Vec<Part> {
    let floors = parts
        .iter()
        .map(|p| p.bounds().filter(|_| p.kind == Kind::Floor));
    let floors: Vec<_> = floors.collect();
    let covered = |i: usize| {
        let Some([a, b]) = floors[i] else {
            return false;
        };
        let over = |j: usize| {
            floors[j].is_some_and(|[c, d]| {
                parts[i].level == parts[j].level
                    && (0..2).all(|k| c[k] < a[k] + 0.02 && b[k] < d[k] + 0.02)
            })
        };
        (i + 1..parts.len()).any(over)
    };
    let kept = (0..parts.len()).filter(|&i| !covered(i));
    kept.map(|i| parts[i]).collect()
}

fn ground(model: u64) -> Option<Ground> {
    if model == mm3(oak::MODEL) {
        Some(Ground::Oak)
    } else if [finish::MODEL, sheet::GREY].iter().any(|m| model == mm3(m)) {
        Some(Ground::Stone)
    } else if [tread::MODEL, sheet::PALE].iter().any(|m| model == mm3(m)) {
        Some(Ground::Marble)
    } else {
        None
    }
}

/// The same as `sorted` for what belongs to a flight of stairs. Its treads lie
/// on one line up to the next floor, unlike the edges of the opening.
fn on_stairs(p: &Extra, ways: &[Way]) -> Option<(usize, Kind)> {
    if p.role == Role::Glass {
        return None;
    }
    // No other part of a house has these.
    let own = ship::loaded(p.model).is_some();
    let known = facade::around_pose(p).map(|b| b.1);
    let at: [f32; 3] = std::array::from_fn(|i| p.at[i] - ORIGIN[i]);
    let [a, b] = known.unwrap_or([at; 2]);
    let by = if own { 0.6 } else { 0.15 };
    let within = |r: Rect| (0..2).all(|i| r.min[i] - by < a[i] && b[i] < r.max[i] + by);
    ways.iter().find_map(|w| {
        let base = w.level as f32 * WALL_HEIGHT;
        let middle: [f32; 3] = std::array::from_fn(|i| (a[i] + b[i]) * 0.5);
        let along = usize::from(w.up[0].abs() < 0.5);
        let long = w.ground.max[along] - w.ground.min[along];
        let climbed = (middle[along] - w.ground.center()[along]) * w.up[along] / long + 0.5;
        let here = (middle[2] - base - climbed * WALL_HEIGHT).abs() < 0.7;
        let height = [a[2] - base, b[2] - base];
        if within(w.ground) && (here || own && (-0.5..3.).contains(&height[0])) {
            return Some((w.level, Kind::Stair));
        }
        let edge = height[0] > 3.2 && height[1] < WALL_HEIGHT + 0.1;
        (within(w.opening) && edge).then_some((w.level, Kind::Ceiling))
    })
}

/// Floor and kind of a piece on the survey site, or None if nobody would see
/// it in a model which stands on a table.
fn sorted(p: &Extra, plans: &[Plan]) -> Option<(usize, Kind)> {
    let level = |z: f32| {
        let n = (z / WALL_HEIGHT).floor();
        (n >= 0. && n < plans.len() as f32).then_some(n as usize)
    };
    let Some((_, [a, b])) = facade::around_pose(p) else {
        let z = p.at[2] - ORIGIN[2];
        let level = level(z + 0.3)?;
        let hangs = z - level as f32 * WALL_HEIGHT > 2.6;
        let kind = if hangs { Kind::Hung } else { Kind::Furniture };
        return Some((level, kind));
    };
    if p.role == Role::Glass {
        // `cut` finds the floor which shows it. Much of it can be in the ground.
        return Some((level(((a[2] + b[2]) * 0.5).max(0.))?, Kind::Glass));
    }
    let size: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
    if size[2] < 0.35 * size[0].min(size[1]) {
        // The raw decks lie between a floor and a ceiling.
        if p.role == Role::Structure {
            return None;
        }
        // The box of the grey stone reaches 5 cm over its face. On a thick
        // ceiling that is close under the storey which a roof does not have.
        let level = level((b[2] + 0.05).min(plans.len() as f32 * WALL_HEIGHT - 0.05))?;
        let over = b[2] - level as f32 * WALL_HEIGHT;
        let kind = if over < 0.6 {
            Kind::Floor
        } else if over < 3.2 {
            Kind::Furniture
        } else if faces_up(p) {
            Kind::Roof
        } else {
            Kind::Ceiling
        };
        return Some((level, kind));
    }
    let level = level(b[2] - 0.3)?;
    let at = [0, 1].map(|i| (a[i] + b[i]) * 0.5);
    // The doors of the garage and the sides of a deep pier begin inside.
    let within = |r: Rect| {
        (0..2).all(|i| r.min[i] < at[i] && at[i] < r.max[i])
            && (0..2).all(|i| r.min[i] - 0.05 < a[i] && b[i] < r.max[i] + 0.05)
    };
    let plan = &plans[level];
    let inside = p.model != mm3(sheet::DOOR)
        && (within(plan.house) || level == 0 && within(plan.garage.floor));
    Some((level, if inside { Kind::Inside } else { Kind::Outside }))
}

/// See `Part::turn`. In a room it follows the order in which the builder goes
/// without a piece, in a hall the order of its group.
fn turn(h: &House, p: &Extra) -> u8 {
    const LAST: u8 = u8::MAX;
    let at = [0, 1].map(|i| p.at[i] - ORIGIN[i]);
    // What the player chose for the garden stands behind the house.
    let ground = &h.plans[0];
    if p.at[2] - ORIGIN[2] < WALL_HEIGHT - 0.3 && at[1] > ground.house.max[1] {
        return 0;
    }
    let Some(rooms) = &h.shell.terms.rooms else {
        return LAST;
    };
    let mut sets = h.shell.furnishings.iter();
    let found = sets.find_map(|s| Some((s, s.iter().find(|f| f.prop == *p)?)));
    let Some((set, piece)) = found else {
        return LAST;
    };
    let mut tanks = h.shell.tanks.iter();
    if tanks.any(|(level, _, d)| furnish::has_wall_tank(set, *level, d)) {
        return 0;
    }
    for group in &rooms.halls {
        let all = group.pieces(paint::hall(rooms));
        if all.iter().any(|q| q.prop == *p) {
            // Two equal chairs share a place.
            let first = all.iter().position(|q| q.name == piece.name);
            return match group.kind {
                salon::Kind::Plant => LAST,
                _ => first.map_or(LAST, |i| i as u8),
            };
        }
    }
    let within = |r: Rect| (0..2).all(|i| r.min[i] <= at[i] && at[i] <= r.max[i]);
    let here = rooms
        .fitted
        .iter()
        .filter(|f| f.level == piece.level && within(h.plans[f.level].rooms[f.room].floor));
    let sets = here.flat_map(|f| f.sets.iter().flatten().flatten());
    let same = sets.flat_map(|s| &s.items).map(|item| item.part);
    let drops = same.filter(|part| part.model.name == piece.name);
    // The small aquarium is in none of the sets.
    KEEP - drops.map(|part| part.drop).max().unwrap_or(KEEP)
}

fn faces_up(p: &Extra) -> bool {
    // The white ceiling under the deck of the next floor. Its blinds turn their
    // back down, which has the same cloth.
    if [sheet::PLASTER, sheet::BLIND]
        .iter()
        .any(|m| p.model == mm3(m))
    {
        return false;
    }
    let mut leaves = Stone::ALL.into_iter();
    let normal = if p.model == mm3(jamb::MODEL) {
        [0., -1., 0.]
    } else if let Some(stone) = leaves.find(|s| p.model == mm3(s.model())) {
        stone.normal()
    } else {
        [1., 0., 0.]
    };
    turned(normal, p)[2] > -0.5
}

/// How far a wall of a model may go on under its floor. The base of the
/// model hides it. At 42 mm to the metre this is 85 mm.
const UNDER: f32 = 2.;

/// A leaf as high as a storey is often much longer, and the ground hides the
/// rest. A table does not. The leaves of one wall which reach too far down.
struct Deep {
    level: usize,
    kind: Kind,
    stone: Stone,
    /// The way the wall looks, and the axis of that.
    out: [f32; 3],
    across: usize,
    face: f32,
    along: [f32; 2],
    top: f32,
}

impl Deep {
    fn of(p: &Extra, level: usize, kind: Kind) -> Option<Self> {
        let stone = Stone::ALL.into_iter().find(|s| p.model == mm3(s.model()))?;
        let out = turned(stone.normal(), p);
        let base = level as f32 * WALL_HEIGHT;
        let [a, b] = facade::around_pose(p)?.1;
        if out[2].abs() > 0.5 || a[2] >= base - UNDER {
            return None;
        }
        let across = usize::from(out[1].abs() > 0.5);
        let middle = turned(stone.front().map(|v| v * p.scale), p);
        Some(Self {
            level,
            kind,
            stone,
            out,
            across,
            face: p.at[across] - ORIGIN[across] + middle[across],
            along: [a[1 - across], b[1 - across]],
            top: b[2],
        })
    }

    /// Takes in another leaf of the same wall.
    fn join(&mut self, o: &Self) -> bool {
        let of = |d: &Self| (d.level, d.kind, d.stone, d.across, d.out[d.across] > 0.);
        let near = |a: f32, b: f32| (a - b).abs() < 0.03;
        let beside = self.along[0] < o.along[1] + 0.03 && o.along[0] < self.along[1] + 0.03;
        let same = of(self) == of(o) && near(self.face, o.face) && near(self.top, o.top);
        if same && beside {
            self.along = [self.along[0].min(o.along[0]), self.along[1].max(o.along[1])];
            self.top = self.top.max(o.top);
        }
        same && beside
    }

    /// Smaller leaves over what shows of the wall.
    fn parts(&self) -> Vec<Part> {
        let base = self.level as f32 * WALL_HEIGHT;
        let field = Field {
            along: self.along,
            up: [base, self.top],
            past: [0., 0., UNDER, 0.],
        };
        let yaw = self.out[1].atan2(self.out[0]).to_degrees();
        // The dark edge of the marble is a third of a millimetre wide here.
        let tiles = sheet::cover(field, self.stone.size(), 0.02, 20.);
        let of = |t: sheet::Tile| {
            let mut at = [0., 0., t.up];
            at[1 - self.across] = t.along;
            let behind = t.layer_on(yaw) as f32 * 0.005;
            at[self.across] = self.face - self.out[self.across] * behind;
            Part {
                level: self.level,
                kind: self.kind,
                seen: Seen::Always,
                turn: 0,
                prop: sheet::leaf(self.stone, at, Look::Side(yaw), t.upright, t.k),
            }
        };
        tiles.into_iter().flatten().map(of).collect()
    }
}

/// See `Shown::main`.
fn main(h: &House) -> Vec<(usize, usize, &'static str)> {
    let terms = &h.shell.terms;
    let fitted = terms.rooms.iter().flat_map(|r| &r.fitted);
    let found = fitted.filter_map(|f| {
        let (set, _) = f.set(f.step(terms), f.tank(terms))?;
        let kind = h.plans[f.level].rooms[f.room].spec.kind;
        let main = set.items.iter().map(|p| p.part);
        let words = collection::name(main).filter(|_| !collection::offered(kind).is_empty())?;
        Some((f.level, f.room, words))
    });
    found.collect()
}

/// What the player asked for and does not get, the largest first.
pub(super) fn missing(plans: &[Plan], h: &House, interior: Interior) -> Vec<Missing> {
    let entrance = h.empty_entrance();
    let mut out: Vec<_> = (entrance.iter())
        .map(|&why| Missing::Entrance { full: why == FULL })
        .collect();
    out.extend(h.empty_rooms().iter().map(|&(l, i, why)| match why {
        FULL => Missing::Room(l, i),
        _ => Missing::Space(l, i),
    }));
    let halls = h.shell.terms.rooms.iter().flat_map(|r| &r.halls);
    let halls: Vec<_> = halls.map(|group| group.kind).collect();
    let plants = [salon::Kind::Plant, salon::Kind::Ends];
    let plant = |n: usize| halls.get(n).is_some_and(|k| plants.contains(k));
    for f in h.features.iter().filter(|f| f.refused == Some(FULL)) {
        let found = match f.want {
            Some(Want::Step(level, i, _)) => Missing::Upgrade(level, i),
            Some(Want::Floor(level, i)) => Missing::Floor(level, i),
            Some(Want::Hall(Group::Console | Group::Rug | Group::Seats)) => Missing::Hall,
            Some(Want::Salon(_, n)) if !plant(n) => Missing::Hall,
            _ => continue,
        };
        let empty = match found {
            Missing::Upgrade(l, i) | Missing::Floor(l, i) => out.contains(&Missing::Room(l, i)),
            _ => false,
        };
        if !empty && !out.contains(&found) {
            out.push(found);
        }
    }
    for (level, room, why) in h.aquariums() {
        let Some(why) = why else { continue };
        let plan = &h.plans[level];
        // The room comes first, also in a full house.
        let own = reef::unfit(plan, &plan.rooms[room]);
        let why = own.or((why != FULL).then_some(Unfit::Door));
        out.push(Missing::Tank { level, room, why });
    }
    if interior.garden.is_some() {
        let terrace = Some(Want::Hall(Group::Terrace));
        let own = h.features.iter().find(|f| f.want == terrace);
        let why = own.and_then(|f| f.refused);
        out.extend(why.map(|w| Missing::Garden { full: w == FULL }));
    }
    let ground = h.shell.terms.rooms.as_ref().map(|r| r.interior.ground());
    for (level, plan) in plans.iter().enumerate() {
        for i in 0..plan.rooms.len() {
            let own = interior.room(level, i).floor.filter(|&f| Some(f) != ground);
            let tried = |f: &house::Feature| f.want == Some(Want::Floor(level, i));
            if own.is_some() && !h.features.iter().any(tried) {
                out.push(Missing::Wide(level, i));
            }
        }
    }
    for rooms in h.shell.terms.rooms.iter() {
        for f in &rooms.fitted {
            let (level, i) = (f.level, f.room);
            let own = rooms.interior.room(level, i);
            let (step, size) = (f.step(&h.shell.terms), f.tank(&h.shell.terms));
            let set = f.set(step, size).filter(|_| step != rooms::Step::Tank);
            let Some((set, _)) = set else {
                continue;
            };
            if out.contains(&Missing::Room(level, i)) {
                continue;
            }
            let pair = f.sets.get(size as usize).or_else(|| f.sets.first());
            let full = pair.is_some_and(|[_, full]| full.is_some());
            // Who chose the furniture of a room wants to know what is not there.
            let asked = own
                .collection
                .is_some_and(|_| own.furniture == Furniture::Auto)
                && !collection::offered(plans[level].rooms[i].spec.kind).is_empty();
            if (asked || own.furniture == Furniture::Full) && !full {
                out.push(Missing::Tight(level, i));
            }
            // The tank of an aquarium has its own rule.
            let one = f.sets.len() == 1;
            if one && matches!(own.feature, Feature::On(e) if e != set.feature) {
                out.push(Missing::Wall(level, i));
            }
        }
    }
    // The hall of a floor counts with its furniture.
    for (level, i) in h.without_lamp() {
        let Some(i) = i else { continue };
        let empty = [Missing::Room(level, i), Missing::Space(level, i)];
        if !empty.iter().any(|m| out.contains(m)) {
            out.push(Missing::Lamp(level, i));
        }
    }
    out
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::super::mansionplan::{Design, Finish};
    use super::super::explicit;
    use super::super::interior::RoomChoice;
    use super::super::property::{Dice, Drawing, drawings};
    use super::*;
    use crate::shoprooms::mansionplan::edit::{Edge, Garden, Mood, Windows};

    fn drawing() -> Vec<Layout> {
        let mut ground = Layout::from_design(&Design::default()).unwrap();
        ground.choice.style = Some(Style::Classic);
        ground.choice.floor = Some(Material::Stone);
        ground.choice.light = Some(Mood::Bright);
        ground.choice.garden = Some(Garden::HotTub);
        ground.windows[1] = Windows::Most;
        ground.rooms[2].choice = RoomChoice {
            style: Some(Style::DarkClub),
            furniture: Furniture::Small,
            feature: Feature::On(Edge::Left),
            floor: Some(Material::Marble),
            collection: Some(collection::Collection(Style::LightMarble)),
            ..RoomChoice::default()
        };
        let mut upper = ground.clone();
        upper.windows = [Windows::Auto, Windows::Auto, Windows::None, Windows::Auto];
        upper.rooms.clear();
        vec![ground, upper]
    }

    /// Rooms of many houses with the furniture of another style. The desk
    /// names what stands there, and the house loses no room by it.
    #[test]
    fn a_house_takes_chosen_furniture_and_the_desk_names_what_it_got() {
        let mut seen = std::collections::BTreeSet::new();
        const KINDS: [RoomKind; 4] = [
            RoomKind::Living,
            RoomKind::Dining,
            RoomKind::Bedroom,
            RoomKind::Study,
        ];
        for (n, (seed, mut layouts)) in generated().into_iter().step_by(3).enumerate() {
            for (i, p) in layouts.iter_mut().flat_map(|l| &mut l.rooms).enumerate() {
                p.room.spec.kind = KINDS[(n + i) % 4];
                p.choice.furniture = Furniture::Auto;
            }
            let before = shown(&layouts);
            if before.refused.is_some() {
                continue;
            }
            for (i, p) in layouts.iter_mut().flat_map(|l| &mut l.rooms).enumerate() {
                let all = collection::offered(p.room.spec.kind);
                p.choice.collection = Some(all[(n / 4 + i) % all.len()]);
            }
            let house = shown(&layouts);
            assert_eq!(house.refused, None, "seed {seed}");
            let bare = |h: &Shown| {
                let empty = |m: &&Missing| matches!(m, Missing::Room(..) | Missing::Space(..));
                h.missing.iter().filter(empty).count()
            };
            assert!(bare(&house) <= bare(&before), "seed {seed}");
            for &(level, i, words) in &house.main {
                let p = &layouts[level].rooms[i];
                let r = p.room.floor;
                let style = choices(&layouts).interior.style_of(level, i);
                let of = |amount| {
                    let size = [r.max[0] - r.min[0], r.max[1] - r.min[1]];
                    let kind = p.room.spec.kind;
                    let pick = (p.choice.collection, p.choice.second);
                    collection::likely(kind, style, pick, amount, size)
                };
                let both = [Furniture::Small, Furniture::Full].map(of);
                assert!(both.contains(&words), "seed {seed}: {words} {both:?}");
                seen.insert(words);
            }
        }
        println!("{} main pieces: {seen:?}", seen.len());
        assert!(seen.len() > 6);
    }

    /// One floor of 28 x 18 m with a room of 8 x 8 m for each type.
    #[test]
    fn every_set_stands_whole_in_a_room_of_eight_metres() {
        use super::super::super::mansionplan::{Room, RoomDoor, RoomId, RoomSpec, Row, Side};
        let mut l = Layout::blank(28, 18, Design::default().garage).with_bays(0);
        let kinds = [
            (RoomKind::Living, Side::Left, Row::Front, [-14., 0.]),
            (RoomKind::Dining, Side::Right, Row::Front, [6., 0.]),
            (RoomKind::Bedroom, Side::Left, Row::Rear, [-14., 10.]),
            (RoomKind::Study, Side::Right, Row::Rear, [6., 10.]),
        ];
        l.rooms
            .extend(kinds.map(|(kind, side, row, [x, y])| Placement {
                room: Room {
                    id: RoomId { side, pair: 0, row },
                    floor: Rect::between([x, y], [x + 8., y + 8.]),
                    spec: RoomSpec {
                        kind,
                        finish: Finish::Oak,
                        door: RoomDoor::Double,
                    },
                },
                door_edge: match side {
                    Side::Left => Edge::Right,
                    Side::Right => Edge::Left,
                },
                offset_m: 0.,
                choice: RoomChoice::default(),
            }));
        let mut seen = std::collections::BTreeSet::new();
        for (n, style) in Style::ALL.into_iter().enumerate() {
            l.choice.style = Some(style);
            for (i, p) in l.rooms.iter_mut().enumerate() {
                let all = collection::offered(p.room.spec.kind);
                p.choice.collection = Some(all[(n + i) % all.len()]);
            }
            let house = shown(std::slice::from_ref(&l));
            assert_eq!((house.refused, house.missing), (None, vec![]));
            let want = l.rooms.iter().enumerate().map(|(i, p)| {
                let own = (p.choice.collection, p.choice.second);
                let kind = p.room.spec.kind;
                let words = collection::likely(kind, style, own, Furniture::Auto, [8., 8.]);
                (0, i, words)
            });
            assert_eq!(house.main, want.collect::<Vec<_>>());
            seen.extend(house.main.iter().map(|m| m.2));
        }
        // The long red-brown table and the bed with the curved headboard stand
        // in two sets each.
        assert_eq!(seen.len(), 14);
    }

    #[test]
    fn furniture_queues_behind_the_piece_its_room_is_for() {
        let mut seen = std::collections::HashSet::new();
        // Every ground floor also stands alone, where there are objects for more
        // rooms.
        let alone = generated().into_iter().map(|(seed, mut l)| {
            l.truncate(1);
            (seed, l)
        });
        for (seed, layouts) in generated().into_iter().chain(alone) {
            let house = shown(&layouts);
            if house.refused.is_some() {
                continue;
            }
            let first: Vec<_> = house
                .parts
                .iter()
                .filter(|p| (p.kind, p.turn) == (Kind::Furniture, 0))
                .collect();
            assert!(first.iter().all(|p| p.order() < (Kind::Inside, 0)));
            for (level, l) in layouts.iter().enumerate() {
                let plan = l.plan().unwrap();
                for (i, room) in plan.rooms.iter().enumerate() {
                    let empty = [Missing::Room(level, i), Missing::Space(level, i)];
                    let drawn = choices(&layouts).interior.furnishes(level, i, room);
                    if !drawn || house.missing.iter().any(|m| empty.contains(m)) {
                        continue;
                    }
                    let here = first.iter().filter(|p| {
                        let [x, y, _] = p.prop.at;
                        let (a, b) = (room.floor.min, room.floor.max);
                        p.level == level && a[0] < x && x < b[0] && a[1] < y && y < b[1]
                    });
                    let names: Vec<_> = here
                        .map(|p| rooms::box_of(p.prop.model).map_or("", |m| m.name))
                        .collect();
                    let of = match room.spec.kind {
                        RoomKind::Bedroom => ["bed"; 2],
                        RoomKind::Dining => ["table"; 2],
                        RoomKind::Study => ["desk", "table_modern"],
                        // One sofa has the name of a seat.
                        RoomKind::Living => ["sofa", "yacht_seat"],
                        _ => [""; 2],
                    };
                    assert!(
                        names.iter().any(|n| of.iter().any(|w| n.contains(w))),
                        "seed {seed} floor {level} {:?}: {names:?}",
                        room.spec.kind
                    );
                    seen.insert(of);
                }
            }
        }
        assert_eq!(seen.len(), 5);
    }

    #[test]
    fn the_builder_gets_each_choice_for_its_own_floor_wall_and_room() {
        let c = choices(&drawing());
        assert_eq!(c.exterior.style, Style::Classic);
        assert_eq!(c.exterior.floor, Some(Material::Stone));
        assert_eq!(c.interior.mood, Some(Mood::Bright));
        assert_eq!(c.interior.garden, Some(Garden::HotTub));
        assert_eq!(c.interior.style, Some(Style::Classic));
        for level in 0..2 {
            for side in Side::ALL {
                let want = match (level, side) {
                    (0, Side::Garden) => Windows::Most,
                    (1, Side::Left) => Windows::None,
                    _ => Windows::Auto,
                };
                assert_eq!(c.exterior.windows(level, side), want);
            }
            for i in 0..8 {
                let want = if (level, i) == (0, 2) {
                    drawing()[0].rooms[2].choice
                } else {
                    RoomChoice::default()
                };
                assert_eq!(c.interior.room(level, i), want);
            }
        }
        let auto = choices(&[Layout::from_design(&Design::default()).unwrap()]);
        assert_eq!(auto.exterior, Default::default());
        assert_eq!(auto.interior, Interior::default());
    }

    /// The generated drawings, each with choices of its own.
    pub(in crate::shoprooms) fn generated() -> Vec<(u64, Vec<Layout>)> {
        const WINDOWS: &[Windows] = &[Windows::Auto, Windows::None, Windows::Some, Windows::Most];
        const STYLES: &[Option<Style>] = &[
            None,
            Some(Style::WarmModern),
            Some(Style::LightMarble),
            Some(Style::DarkClub),
            Some(Style::Classic),
        ];
        const SETS: &[Furniture] = &[
            Furniture::Auto,
            Furniture::Auto,
            Furniture::Small,
            Furniture::Full,
            Furniture::None,
        ];
        const WALLS: &[Feature] = &[
            Feature::Auto,
            Feature::Auto,
            Feature::Off,
            Feature::On(Edge::Left),
            Feature::On(Edge::Rear),
        ];
        let mut d = Dice(11);
        let mut floor = |q: &Drawing, level: usize, style| {
            let mut l = q.layout.clone();
            l.upstairs = level > 0;
            l.rooms.clone_from(&q.floors[level]);
            l.choice.style = style;
            l.windows = [(); 4].map(|()| d.pick(WINDOWS));
            for p in &mut l.rooms {
                p.choice = RoomChoice {
                    style: d.pick(STYLES),
                    furniture: d.pick(SETS),
                    feature: d.pick(WALLS),
                    ..RoomChoice::default()
                };
            }
            l
        };
        let one = |(i, q): (usize, &Drawing)| {
            let style = STYLES[i % STYLES.len()];
            let levels = 0..q.floors.len();
            (q.seed, levels.map(|n| floor(q, n, style)).collect())
        };
        drawings().iter().enumerate().map(one).collect()
    }

    /// The words for a style and the floor which the house gets come from two
    /// places.
    #[test]
    fn the_words_for_a_floor_match_the_floor_of_the_house() {
        use super::super::super::mansionplan::RoomKind;
        let mut l = Layout::from_design(&Design::default()).unwrap();
        l.rooms.truncate(3);
        for (p, kind) in
            l.rooms
                .iter_mut()
                .zip([RoomKind::Dining, RoomKind::Bedroom, RoomKind::Living])
        {
            p.room.spec.kind = kind;
        }
        let styles = Style::ALL.map(Some).into_iter().chain([None]);
        for style in styles {
            for finish in [
                Finish::Oak,
                Finish::Walnut,
                Finish::Limestone,
                Finish::Terrazzo,
            ] {
                l.choice.style = style;
                for p in &mut l.rooms {
                    p.room.spec.finish = finish;
                }
                let house = shown(std::slice::from_ref(&l));
                assert!(house.missing.is_empty(), "{:?}", house.missing);
                for (ground, p) in house.storeys[0].floors.iter().zip(&l.rooms) {
                    let floor = match ground.unwrap() {
                        Ground::Oak => panic!("{style:?} {finish:?}"),
                        Ground::Stone => Material::Stone,
                        Ground::Marble => Material::Marble,
                    };
                    assert_eq!(floor_of(&l.choice, p), floor, "{style:?} {finish:?}");
                    if let Some(s) = style {
                        let words = materials(s, None)[1];
                        assert_eq!(words, materials(s, Some(floor))[1]);
                    }
                }
            }
        }
    }

    const CONTROL: &[&str] = &[
        "pm_architect 2 draft 0 1 2 1 0 0 0 0",
        "pm_architect 2 floor 0 0 0 -14 0 14 18 double 0 0 limestone right attached \
         front 3 11 9 flat 0",
        "pm_architect 2 floor 0 1 2 -14 0 14 18 double 0 0 limestone right attached \
         front 3 11 9 flat 0 room left 0 rear -14 12 -6 18 aquarium limestone double \
         right 0 room right 0 rear 6 12 14 18 dining oak double left 0",
    ];
    const COMPACT: &[&str] = &[
        "pm_architect 1 draft 0 1",
        "pm_architect 1 floor 0 3 -9 0 9 12 sliding 2.5 -1 oak left attached front 2 10 \
         5.5 flat 0 room left 0 front -9 0 -4 4 kitchen oak double right 0 room left 0 \
         rear -9 7 -3 12 living walnut double right 0 room right 0 rear 3 6 9 12 \
         bedroom oak double left 0",
    ];
    const WIDE: &[&str] = &[
        "pm_architect 2 draft 0 1 2 0 0 0 0 0",
        "pm_architect 2 floor 0 0 2 -17 0 17 16 double -2 2 limestone right detached \
         front 2 10 8 flat 0 room left 0 rear -17 10 -10 16 dining oak double right 0 \
         room right 0 rear 11 10 17 16 study walnut double left 0",
        "pm_architect 2 floor 0 1 2 -17 0 17 16 double -2 2 limestone right detached \
         front 2 10 8 flat 0 room right 0 rear 9 10 17 16 aquarium limestone double \
         left 0 room left 0 rear -17 10 -11 16 bedroom oak double right 0",
    ];

    /// A house of the surveys with this many bays.
    fn with_garage(lines: &[&str], bays: u8) -> Vec<Layout> {
        let lines: Vec<_> = lines.iter().map(|l| l.to_string()).collect();
        let drawn = super::super::super::architect::layouts(&lines).unwrap();
        drawn.iter().map(|l| l.with_bays(bays)).collect()
    }

    /// The wide house with 3 bays and only some windows. The stone between them
    /// takes more objects than glass from wall to wall: the shell has 229 of the
    /// 240, and two rooms and the entrance hall stay empty. Without the garage
    /// it has 197, and all are furnished.
    fn crowded() -> Vec<Layout> {
        let mut all = with_garage(WIDE, 3);
        for l in &mut all {
            l.choice.style = Some(Style::LightMarble);
            l.windows = [Windows::Some; 4];
        }
        all
    }

    /// A plot refuses some houses only for their garage, most of all where no
    /// drive reaches the ground. The desk says that, not that the house is too
    /// large, and offers no garage which no plot would take. On the plots of
    /// today only houses are so large which take too many objects anyway.
    #[test]
    fn a_garage_without_space_is_named_and_not_offered() {
        let [mut refused, mut built, mut shut, mut open] = [0; 4];
        let on = |plot, l: &Layout| plot::on(plot, &[l.plan().unwrap()]).map(|_| ());
        let sides = [mansionplan::Side::Left, mansionplan::Side::Right];
        for plot in PLOTS {
            let sizes = [24, 32, 40, 48, 54, 60].into_iter();
            for (w, d) in sizes.flat_map(|w| [16, 24, 32, 40, 44].map(move |d| (w, d))) {
                let mut l = Layout::blank(w, d, Design::default().garage).with_bays(4);
                l.garage.side = sides[usize::from(w / 8 + d / 8) % 2];
                if on(plot, &l) != Err(NoPlot::NoGarage.to_string()) {
                    continue;
                }
                let what = format!("{w} x {d} m on {}", plot.id);
                let home = Some(plot.id);
                assert_eq!(
                    stood(&[l.clone()], home, true).unwrap().plot,
                    Err(NO_GARAGE),
                    "{what}"
                );
                refused += 1;
                let shown = shown_at(&[l.clone()], home).refused.unwrap().sentence(1);
                built += usize::from(shown.ends_with(NO_GARAGE));
                let mut two = l.with_bays(BAYS);
                let fits = sides.into_iter().any(|side| {
                    [Attachment::Attached, Attachment::Detached]
                        .into_iter()
                        .any(|a| {
                            (two.garage.side, two.garage.attachment) = (side, a);
                            on(plot, &two).is_ok()
                        })
                });
                let bare = [l.with_bays(0)];
                let now = stood(&bare, home, true).and_then(|at| at.spare.ok());
                let space = Space::of(&bare, home, true, now, [0, 0]);
                assert_eq!(space.shut, !fits, "{what}");
                *if fits { &mut open } else { &mut shut } += 1;
            }
        }
        println!(
            "refused for the garage {refused}, of them small enough to build {built}; no garage offered {shut}, a smaller one {open}"
        );
        assert!(refused > 0 && shut > 0, "{refused} {shut}");
        let words = format!("This house cannot be built. {NO_GARAGE}");
        assert!(words.chars().count() <= 96, "{words}");
    }

    /// What the player gets on a plot is never less than what the desk said.
    #[test]
    fn every_plot_keeps_what_the_desk_promises() {
        for models in [true, false] {
            keeps(models, models);
        }
    }

    /// The test above finds a desk which promises what the house has not.
    #[test]
    #[should_panic(expected = "crowded on watson")]
    fn a_desk_which_counts_another_house_is_found() {
        keeps(true, false);
    }

    /// `desk` and `models` are whether the desk and the builder make models.
    fn keeps(desk: bool, models: bool) {
        let other = desk != models;
        let mut kept = [0; 6];
        let mut check = |what: &str, layouts: &[Layout]| {
            let desk = shown_as(layouts, None, desk);
            let taller = {
                let mut out = layouts.to_vec();
                out.push(Layout {
                    upstairs: true,
                    rooms: Vec::new(),
                    windows: Default::default(),
                    ..layouts[0].clone()
                });
                out
            };
            let bare: Vec<_> = layouts.iter().map(|l| l.with_bays(0)).collect();
            if desk.refused.is_some() {
                kept[0] += 1;
                return;
            }
            for plot in PLOTS {
                let what = format!("{what} on {}", plot.id);
                // As the purchase does it.
                let bought = |layouts: &[Layout]| {
                    let plans: Vec<_> = layouts.iter().map(|l| l.plan().unwrap()).collect();
                    let lot = plot::on(plot, &plans).unwrap();
                    house::resolve(&lot.plans, choices(layouts), lot.site, caps(models))
                };
                let empties = |h: &House| {
                    let rooms = h.empty_rooms();
                    let full = rooms.iter().filter(|r| r.2 == FULL).count();
                    full + usize::from(h.empty_entrance() == Some(FULL))
                };
                let h = bought(layouts).unwrap_or_else(|e| panic!("{what}: {e}"));
                assert!(h.spare() >= desk.space.left, "{what}");
                for (level, i, _) in h.empty_rooms() {
                    let said = [Missing::Room(level, i), Missing::Space(level, i)];
                    let told = desk.missing.iter().any(|m| said.contains(m));
                    assert!(told, "{what}: floor {level} room {i}");
                }
                let hall = |m: &Missing| matches!(m, Missing::Entrance { .. });
                let told = desk.missing.iter().any(hall);
                assert!(h.empty_entrance().is_none() || told, "{what}: hall");
                let tanks = h.aquariums();
                for &(level, i) in &desk.tanks {
                    assert!(tanks.contains(&(level, i, None)), "{what}: tank {tanks:?}");
                    kept[1] += 1;
                }
                if desk.space.floor.is_ok() {
                    assert_eq!(bought(&taller).map(|h| empties(&h)), Ok(0), "{what}");
                    kept[2] += 1;
                }
                if desk.space.furnishes && lot_has_road(plot) {
                    let other = bought(&bare).unwrap();
                    assert!(empties(&other) < empties(&h).max(1), "{what}");
                    kept[3] += 1;
                }
                kept[4] += 1;
                // With the house already there it is this very house.
                let own = shown_as(layouts, Some(plot.id), models);
                assert_eq!(own.objects, h.objects(models), "{what}");
                assert_eq!(own.space.left, h.spare(), "{what}");
                assert_eq!(empty(&own.missing), empties(&h), "{what}");
                let drawn = layouts[0].garage.bays > 0;
                let left_out = own.missing.contains(&Missing::Garage);
                assert_eq!(left_out, drawn && !lot_has_road(plot), "{what}");
                kept[5] += usize::from(left_out);
            }
        };
        if other {
            return check("crowded", &crowded());
        }
        for (name, lines) in [("control", CONTROL), ("compact", COMPACT), ("wide", WIDE)] {
            for bays in [0, 3] {
                for style in [None, Some(Style::LightMarble), Some(Style::DarkClub)] {
                    let mut layouts = with_garage(lines, bays);
                    layouts.iter_mut().for_each(|l| l.choice.style = style);
                    check(&format!("{name} {bays} bays {style:?}"), &layouts);
                }
            }
        }
        check("crowded", &crowded());
        for (seed, layouts) in generated().into_iter().step_by(10) {
            check(&format!("seed {seed}"), &layouts);
        }
        println!("refused, tanks, floors, no garage, houses, left out: {kept:?}");
        // With models no garage takes the objects of a room any more.
        let never = if models { 3 } else { 0 };
        let mut some = kept.iter().enumerate().skip(1);
        assert!(some.all(|(i, &n)| n > 0 || i == never), "{kept:?}");
    }

    fn lot_has_road(plot: &super::super::super::plots::Plot) -> bool {
        let plans = with_garage(COMPACT, 2);
        let plans: Vec<_> = plans.iter().map(|l| l.plan().unwrap()).collect();
        plot::on(plot, &plans).unwrap().garage
    }

    /// Without the rooms which the desk names the stairs have a place, and
    /// with any fewer of them they have none.
    #[test]
    fn the_desk_names_the_rooms_which_block_the_stairs() {
        let fits = |layouts: &[Layout]| no_way(layouts).is_none();
        // A house too small for any stairs, and rooms which take an upper floor
        // as a whole, on one floor and on two.
        let small = |w: u8, d: u8, floors: usize, full: bool| {
            let l = Layout::blank(w, d, Design::default().garage).with_bays(0);
            let mut all = vec![l; floors];
            for l in &mut all[1..] {
                l.upstairs = true;
                if full {
                    let mut p = drawing()[0].rooms[0];
                    p.room.floor = Rect::between([-4., 3.], [4., 10.]);
                    (p.door_edge, p.offset_m) = (Edge::Front, 0.);
                    l.rooms.push(p);
                }
            }
            all
        };
        let own = [
            small(6, 6, 2, false),
            small(8, 10, 2, true),
            small(8, 10, 3, true),
        ];
        let all = own.into_iter().enumerate().map(|(i, l)| (i as u64, l));
        let mut seen = [[0; 3]; 2];
        for (seed, layouts) in all.chain(generated()) {
            let house = shown(&layouts);
            let own = house.refused.as_ref().and_then(|r| r.stairs());
            if own.is_none() && house.space.floor != Err(Bar::Stairs) {
                continue;
            }
            let all = match own {
                Some(_) => layouts.clone(),
                None => taller(&layouts),
            };
            assert!(!fits(&all), "seed {seed}");
            let text = own.map(str::to_owned).or(house.blocked);
            let seen = &mut seen[usize::from(own.is_none())];
            let Some(rooms) = in_the_way(&all) else {
                let advice = own.map(|_| no_way(&all).unwrap().advice());
                assert_eq!(text, advice, "seed {seed}");
                seen[0] += 1;
                continue;
            };
            seen[rooms.len()] += 1;
            let without = |gone: &[(usize, usize)]| {
                let mut all = all.clone();
                for (level, l) in all.iter_mut().enumerate() {
                    let mut i = 0..;
                    l.rooms
                        .retain(|_| !gone.contains(&(level, i.next().unwrap())));
                }
                all
            };
            assert!(fits(&without(&rooms)), "seed {seed}: {rooms:?}");
            assert!(rooms.len() == 1 || rooms.iter().all(|&r| !fits(&without(&[r]))));
            let text = text.unwrap();
            for (level, _) in &rooms {
                let floor = format!("loor {} ", level + 1);
                assert_eq!(text.contains(&floor), layouts.len() > 1, "{text}");
            }
        }
        println!("no room alone, one room, two rooms: {seen:?}");
        assert!(seen[0].iter().all(|&n| n > 0), "{seen:?}");
    }

    /// In a dining room of 8 x 8 m between the walls of every style.
    #[test]
    fn a_house_gets_the_dark_table_which_the_desk_offers() {
        for style in Style::ALL {
            let mut l = Layout::from_design(&Design::default()).unwrap();
            l.garage.bays = 0;
            l.rooms.truncate(1);
            l.rooms[0].room.spec.kind = RoomKind::Dining;
            let r = l.rooms[0].room.floor;
            l.choice.style = Some(style);
            let size = [r.max[0] - r.min[0], r.max[1] - r.min[1]];
            let all = collection::picks(RoomKind::Dining, Furniture::Auto, size);
            assert!(all.contains(&collection::DARK_TABLE), "{size:?}");
            let own = &mut l.rooms[0].choice;
            (own.collection, own.second) = collection::DARK_TABLE;
            let house = shown(std::slice::from_ref(&l));
            assert_eq!(
                house.main,
                [(0, 0, "Long dark table")],
                "{style:?} {:?}",
                house.missing
            );
        }
    }

    #[test]
    fn the_model_has_the_lamps_of_the_house_in_their_rooms_and_colours() {
        use crate::shoprooms::mansionplan::Side as Bays;
        let (mut rooms, mut turned) = (0, 0);
        let mut houses: Vec<_> = generated()
            .into_iter()
            .step_by(6)
            .map(|(seed, layouts)| (format!("seed {seed}"), layouts))
            .collect();
        // With its garage on the other side a house is built turned over. The
        // compact one has no place for a garage on the right.
        for (name, lines) in [("control", CONTROL), ("compact", COMPACT), ("wide", WIDE)] {
            for side in [Bays::Left, Bays::Right] {
                let mut layouts = with_garage(lines, 2);
                layouts.iter_mut().for_each(|l| l.garage.side = side);
                houses.push((format!("{name} {side:?}"), layouts));
            }
        }
        for (name, mut layouts) in houses {
            let [own, warm, bright] = [None, Some(Mood::Warm), Some(Mood::Bright)].map(|mood| {
                for l in &mut layouts {
                    l.choice.light = mood;
                }
                shown(&layouts)
            });
            if own.refused.is_some() {
                assert!(own.lamps.is_empty());
                continue;
            }
            for l in &own.lamps {
                let plan = layouts[l.level].plan().unwrap();
                let (low, high) = (plan.bounds.min, plan.bounds.max);
                let [x, y, z] = l.at;
                assert!(low[0] < x && x < high[0] && low[1] < y && y < high[1]);
                let up = z - l.level as f32 * WALL_HEIGHT;
                assert!(up > 0. && up < WALL_HEIGHT && l.tone == 1., "{l:?}");
            }
            for (level, l) in layouts.iter().enumerate() {
                for (i, r) in l.plan().unwrap().rooms.iter().enumerate() {
                    let empty = [Missing::Room(level, i), Missing::Space(level, i)];
                    let drawn = choices(&layouts).interior.furnishes(level, i, r);
                    // An aquarium may live off its tank alone.
                    if !drawn
                        || r.spec.kind == RoomKind::Aquarium
                        || own.missing.iter().any(|m| empty.contains(m))
                    {
                        continue;
                    }
                    let here = |l: &&Lamp| {
                        let inside =
                            |i: usize| r.floor.min[i] < l.at[i] && l.at[i] < r.floor.max[i];
                        l.level == level && inside(0) && inside(1)
                    };
                    assert!(
                        own.lamps.iter().any(|l| here(&l)),
                        "{name}: floor {level} room {i}"
                    );
                    rooms += 1;
                }
            }
            let garage = layouts[0].garage;
            turned += usize::from(garage.bays > 0 && garage.side == Bays::Left);
            assert_eq!(own.lamps.len(), warm.lamps.len());
            assert_eq!(own.lamps.len(), bright.lamps.len());
            for (a, (b, c)) in own.lamps.iter().zip(warm.lamps.iter().zip(&bright.lamps)) {
                assert_eq!((a.at, a.range, a.power), (b.at, b.range, b.power));
                assert_eq!((a.at, a.range, a.power), (c.at, c.range, c.power));
            }
            let blue = |s: &Shown| s.lamps.iter().map(|l| l.color[2]).sum::<u64>();
            assert!(blue(&warm) < blue(&own) && blue(&own) < blue(&bright));
            assert!(bright.lamps.iter().any(|l| l.tone == 1.3));
        }
        // The dining room of control twice, 3 rooms of compact, and 2 of wide
        // twice, whose bedroom stays empty.
        assert!(
            rooms >= 9 && turned >= 3,
            "{rooms} rooms, {turned} turned over"
        );
    }

    #[test]
    fn a_floor_and_no_garage_are_offered_only_for_what_they_bring() {
        // Of single parts everything comes up. With models a further floor and
        // a garage take few objects, so one may be refused for its stairs only.
        let seen = offers(false, 2);
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
        let seen = offers(true, 6);
        assert!(seen[0] > 0 && seen[1] > 0, "{seen:?}");
    }

    /// How often each kind of offer comes up in one of `every` drawings.
    fn offers(models: bool, every: usize) -> [usize; 6] {
        let shown = |layouts: &[Layout]| shown_as(layouts, None, models);
        let mut seen = [0; 6];
        let drawn = generated().into_iter().step_by(every);
        // The small one has no place for stairs.
        let small = vec![Layout::blank(6, 6, Design::default().garage).with_bays(0)];
        let drawn = drawn.chain([(u64::MAX, crowded()), (u64::MAX - 1, small)]);
        // Others only for a case which none of these is.
        let fixed = [CONTROL, COMPACT, WIDE].into_iter().zip(1000..);
        let fixed = fixed.flat_map(|(l, i)| (0..4).map(move |n| (i * 10, l, n)));
        let fixed = fixed.map(|(i, l, n)| (i + u64::from(n), with_garage(l, n)));
        let more = generated().into_iter().skip(1).step_by(2);
        let least = drawn.clone().count();
        let wanted = if models { 2 } else { seen.len() };
        for (n, (seed, layouts)) in drawn.chain(fixed).chain(more).enumerate() {
            if n >= least && seen[..wanted].iter().all(|&n| n > 0) {
                break;
            }
            let house = shown(&layouts);
            if house.refused.is_some() {
                assert_eq!(house.space, Space::NONE);
                continue;
            }
            let bays =
                |layouts: &[Layout]| -> Vec<_> { layouts.iter().map(|l| l.with_bays(0)).collect() };
            let taller = |layouts: &[Layout]| {
                let mut out = layouts.to_vec();
                out.push(Layout {
                    upstairs: true,
                    rooms: Vec::new(),
                    windows: Default::default(),
                    ..layouts[0].clone()
                });
                shown(&out)
            };
            let whole = |s: &Shown| s.refused.is_none() && empty(&s.missing) == 0;
            let parked = layouts[0].garage.bays > 0;
            let next = taller(&layouts);
            assert_eq!(house.space.floor.is_ok(), whole(&next), "seed {seed}");
            let raises =
                house.space.floor == Err(Bar::Objects) && parked && whole(&taller(&bays(&layouts)));
            assert_eq!(house.space.raises, raises, "seed {seed}");
            let bare = empty(&house.missing);
            let other = shown(&bays(&layouts));
            let furnishes = parked && other.refused.is_none() && empty(&other.missing) < bare;
            assert_eq!(house.space.furnishes, furnishes, "seed {seed}");
            if furnishes {
                // The number which the desk gives is the real one.
                let more = other.space.left - house.space.left;
                assert_eq!(house.space.garage, Some(more), "seed {seed}");
            }
            let rooms = next.refused.is_none() && !whole(&next);
            let all = [
                whole(&next),
                !whole(&next),
                rooms,
                raises,
                bare > 0,
                furnishes,
            ];
            for (n, now) in seen.iter_mut().zip(all) {
                *n += usize::from(now);
            }
        }
        println!("floor, none, none for the rooms, raises, bare, furnishes: {seen:?}");
        seen
    }

    #[test]
    fn a_floor_which_the_player_chose_is_laid_or_the_desk_says_why_not() {
        let (mut laid, mut without) = (0, 0);
        // Every ground floor also stands alone. It needs no stairs.
        let all = generated().into_iter().step_by(3);
        let all = all.flat_map(|(seed, l)| [(seed, l[..1].to_vec()), (seed, l)]);
        for (seed, mut layouts) in all {
            for hall in [None, Some(Material::Stone), Some(Material::Marble)] {
                for own in [Material::Stone, Material::Marble] {
                    for l in &mut layouts {
                        l.choice.floor = hall;
                        l.rooms.iter_mut().for_each(|p| p.choice.floor = Some(own));
                    }
                    let house = shown(&layouts);
                    let want = match own {
                        Material::Stone => Ground::Stone,
                        Material::Marble => Ground::Marble,
                    };
                    for (level, s) in house.storeys.iter().enumerate() {
                        for (i, got) in s.floors.iter().enumerate() {
                            if house.refused.is_some() || *got == Some(want) {
                                laid += usize::from(house.refused.is_none());
                                continue;
                            }
                            let why = [Missing::Floor, Missing::Wide, Missing::Room];
                            let said = why.iter().any(|m| house.missing.contains(&m(level, i)));
                            assert!(said, "seed {seed} floor {level} room {i}: {got:?}");
                            without += 1;
                        }
                    }
                }
            }
        }
        assert!(
            laid > 10 * without && laid > 100,
            "{laid} laid, {without} not"
        );
    }

    #[test]
    fn board_and_model_show_what_the_builder_builds() {
        for models in [true, false] {
            board_and_model(models);
        }
    }

    fn board_and_model(models: bool) {
        let shown = |layouts: &[Layout]| shown_as(layouts, None, models);
        let (mut built, mut refused, mut items, mut bare) = (0, 0, 0, 0);
        let mut unlit = 0;
        for (seed, layouts) in generated() {
            let house = shown(&layouts);
            assert_eq!(house, shown(&layouts), "seed {seed}");
            assert_eq!(house.storeys.len(), layouts.len());
            let plans: Vec<_> = layouts.iter().map(|l| l.plan().unwrap()).collect();
            let site = stood(&layouts, None, models).unwrap().site;
            let h = match house::resolve(&plans, choices(&layouts), site, caps(models)) {
                Ok(h) => h,
                Err(why) => {
                    assert_eq!(house.refused.unwrap().why, why, "seed {seed}");
                    assert!(!house.parts.is_empty());
                    refused += 1;
                    continue;
                }
            };
            built += 1;
            assert!(house.refused.is_none());
            assert_eq!(house.objects, h.objects(models));
            // A garage on the left makes the builder turn the drawing over.
            let as_drawn = |[a, b]: [[f32; 3]; 2]| {
                if h.stand.mirrored {
                    [[-b[0], a[1], a[2]], [-a[0], b[1], b[2]]]
                } else {
                    [a, b]
                }
            };
            let real: Vec<_> = h
                .shell
                .pieces
                .iter()
                .filter_map(|p| Some((p.model, as_drawn(rooms::bounds(&explicit(p))?))))
                .collect();
            let within = |[a, b]: [[f32; 3]; 2], [c, d]: [[f32; 3]; 2], by: f32| {
                (0..3).all(|i| a[i] >= c[i] - by && b[i] <= d[i] + by)
            };
            let on_survey = |p: &Part| {
                let mut prop = p.prop;
                prop.at = world(prop.at);
                rooms::bounds(&prop)
            };
            // The model has leaves of its own on the walls, from `Deep`, and in
            // the piers, and sheets of its own from `cut`.
            let own = |p: &&Part| {
                p.prop.role == Role::Finish
                    && matches!(p.kind, Kind::Outside | Kind::Inside | Kind::Core)
                    || p.seen == Seen::Floor
            };
            for p in house.parts.iter().filter(|p| !own(p)) {
                let Some(b) = on_survey(p) else { continue };
                assert!(
                    real.iter()
                        .any(|(m, r)| *m == p.prop.model && within(b, *r, 0.06)),
                    "seed {seed}: {p:?}"
                );
            }
            // All furniture is on the model, and on the board what stands on
            // the floor.
            let set: Vec<_> = h.shell.furnishings.iter().flatten().collect();
            for f in &set {
                let Some(b) = rooms::bounds(&explicit(&f.prop)).map(as_drawn) else {
                    continue;
                };
                items += 1;
                assert!(
                    house.parts.iter().any(|p| p.prop.model == f.prop.model
                        && on_survey(p).is_some_and(|q| within(q, b, 0.02))),
                    "seed {seed}: {:?} is not on the model",
                    f.prop
                );
            }
            let rooms = h.shell.terms.rooms.as_ref().unwrap();
            // The desk names furniture. A chandelier for which there is no lamp
            // comes down without a word, and it is not on the model either.
            let dark = h.lights.len() == super::super::lights::LIMIT;
            let left_out = |(_, group): &(usize, &salon::Suite)| {
                let first = group.pieces(paint::hall(rooms))[0].prop;
                // A painting goes back to the leaf of its wall.
                let near = |i: usize, f: &Extra| (f.at[i] - first.at[i]).abs() < 0.16;
                let same = |f: &Extra| f.model == first.model && near(0, f) && near(1, f);
                let own = group.kind != salon::Kind::Plant && !group.instead;
                own && !set.iter().any(|f| same(&f.prop))
            };
            // Nobody refused it. `take_down` did it, when all lamps were given.
            let light = |&(n, group): &(usize, &salon::Suite)| {
                let own = |f: &&house::Feature| matches!(f.want, Some(Want::Salon(_, m)) if m == n);
                let laid = h
                    .features
                    .iter()
                    .find(own)
                    .is_some_and(|f| f.refused.is_none());
                dark && laid && group.kind == salon::Kind::Light
            };
            let gone = rooms.halls.iter().enumerate().filter(left_out);
            let (down, gone): (Vec<_>, Vec<_>) = gone.partition(light);
            unlit += usize::from(!down.is_empty() && gone.is_empty());
            let without = !gone.is_empty();
            assert!(
                !without || house.missing.contains(&Missing::Hall),
                "seed {seed}: {:?}",
                house.missing
            );
            bare += usize::from(without);
            for (level, s) in house.storeys.iter().enumerate() {
                let inside = plans[level].house;
                let base = level as f32 * WALL_HEIGHT;
                for r in &s.furniture {
                    let found = real.iter().any(|(_, [a, b])| {
                        a[2] >= base - 0.1
                            && b[2] < base + WALL_HEIGHT
                            && (0..2).all(|i| {
                                (a[i] - r[i]).abs() < 0.02 && (b[i] - r[i + 2]).abs() < 0.02
                            })
                    });
                    assert!(found, "seed {seed}: floor {level} {r:?}");
                }
                for g in &s.glass {
                    let along_x = g[2] - g[0] > g[3] - g[1];
                    let i = usize::from(along_x);
                    let at = (g[i] + g[i + 2]) * 0.5;
                    let wall = (at - inside.min[i]).abs().min((at - inside.max[i]).abs());
                    assert!(wall < 0.4, "seed {seed}: floor {level} glass {g:?}");
                }
                assert_eq!(s.floors.len(), plans[level].rooms.len());
            }
            let tanks = house::standing(&h.shell, &h.plans).len();
            let water = house.storeys.iter().map(|s| s.water.len()).sum::<usize>();
            assert_eq!(water, tanks, "seed {seed}");
        }
        println!("models {models}: {built} built, {refused} not, {items} pieces");
        println!("halls: {bare} without a group, {unlit} only without a chandelier");
        assert!(built > 40 && items > 400, "{built} {refused} {items}");
        // Of models none of these houses goes without a group for its objects.
        assert!(models || bare > 3, "{bare}");
    }

    /// The house has sheets of glass which pass several floors. On the table a
    /// floor stands by itself, so its glass ends with its walls and closes
    /// every window which the board shows.
    #[test]
    fn the_glass_of_a_floor_ends_with_its_walls() {
        let (mut large, mut windows) = (0, [0; 3]);
        for (seed, layouts) in generated() {
            let house = shown(&layouts);
            if house.refused.is_some() {
                continue;
            }
            let glass = house.parts.iter().filter(|p| p.kind == Kind::Glass);
            let glass: Vec<_> = glass
                .filter_map(|p| {
                    let mut prop = p.prop;
                    prop.at = world(prop.at);
                    Some((p, facade::around_pose(&prop)?.1))
                })
                .collect();
            for (p, [a, b]) in &glass {
                let base = p.level as f32 * WALL_HEIGHT;
                if p.seen == Seen::House {
                    large += 1;
                } else {
                    let inside = a[2] > base - UNDER - 0.01 && b[2] < base + WALL_HEIGHT + 0.06;
                    assert!(inside, "seed {seed}: {a:?} {b:?} {p:?}");
                }
                // The table hides no more than this of the ground.
                assert!(a[2] > -UNDER - 0.01 || p.seen == Seen::House, "seed {seed}");
            }
            for (level, s) in house.storeys.iter().enumerate() {
                let own = glass.iter().filter(|(p, _)| p.level == level);
                let own: Vec<_> = own.filter(|(p, _)| p.seen != Seen::House).collect();
                for g in &s.glass {
                    let along = usize::from(g[2] - g[0] < g[3] - g[1]);
                    let across = 1 - along;
                    let there = own.iter().filter(|(_, [a, b])| {
                        let near = (a[across] + b[across] - g[across] - g[across + 2]).abs() < 0.2;
                        near && (a[2]..b[2]).contains(&(level as f32 * WALL_HEIGHT + EYE))
                    });
                    let there: Vec<_> = there.map(|(_, [a, b])| [a[along], b[along]]).collect();
                    let n = ((g[along + 2] - g[along]) / 0.1) as u8;
                    for i in 0..=n {
                        let x = (g[along] + 0.02 + f32::from(i) * 0.1).min(g[along + 2] - 0.02);
                        let closed = there.iter().any(|[a, b]| *a <= x && x <= *b);
                        assert!(closed, "seed {seed}: floor {level} {g:?} at {x}: {there:?}");
                    }
                    windows[level] += 1;
                }
            }
        }
        println!("{large} sheets are cut for the floors, {windows:?} windows by floor");
        assert!(
            large > 20 && windows[0] > 100 && windows[1] > 100,
            "{large} {windows:?}"
        );
    }

    /// Where one looks through the outside walls of a floor, wall by wall every
    /// 5 cm. `through` gets the axis along the wall, its line and a place on it.
    fn looks(plan: &Plan, through: impl Fn(usize, f32, f32) -> bool) -> Vec<Vec<bool>> {
        let r = plan.house;
        let walls = [0, 1]
            .into_iter()
            .flat_map(|along| [r.min[1 - along], r.max[1 - along]].map(|line| (along, line)));
        let wall = |(along, line): (usize, f32)| {
            let n = ((r.max[along] - r.min[along]) / 0.05) as u16;
            let at = (0..n).map(|i| r.min[along] + 0.025 + f32::from(i) * 0.05);
            at.map(|x| through(along, line, x)).collect()
        };
        walls.map(wall).collect()
    }

    /// The widths of the windows of a wall, in steps of 5 cm.
    fn wide(wall: &[bool]) -> Vec<usize> {
        let runs = wall.split(|open| !open).map(<[bool]>::len);
        // The board leaves out a gap of 15 cm.
        runs.filter(|&n| n > 4).collect()
    }

    /// Counted on the pieces of the house itself, without what the desk thinks
    /// of their floors.
    #[test]
    fn the_table_has_as_many_windows_as_the_house_on_every_floor() {
        let mut windows = [[0; 2]; 3];
        for (seed, layouts) in generated() {
            let house = shown(&layouts);
            let plans: Vec<_> = layouts.iter().map(|l| l.plan().unwrap()).collect();
            let site = stood(&layouts, None, true).unwrap().site;
            let Ok(h) = house::resolve(&plans, choices(&layouts), site, caps(true)) else {
                continue;
            };
            let hidden: Vec<Extra> = h.front.iter().flat_map(|f| f.hidden_parts()).collect();
            let pieces = h.shell.pieces.iter().filter(|p| !hidden.contains(p));
            let (panes, stone): (Vec<_>, Vec<_>) = pieces
                .filter_map(|p| {
                    let [mut a, mut b] = facade::bounds(p)?.1;
                    // A garage on the left makes the builder turn the drawing.
                    if h.stand.mirrored {
                        (a[0], b[0]) = (-b[0], -a[0]);
                    }
                    Some((sheet::Pane::of(p.model).is_some(), [a, b]))
                })
                .partition(|p| p.0);
            for (level, plan) in plans.iter().enumerate() {
                let base = level as f32 * WALL_HEIGHT;
                let real = looks(plan, |along, line, x| {
                    let across = 1 - along;
                    let on = |[a, b]: &[[f32; 3]; 2]| a[along] < x && x < b[along];
                    panes.iter().any(|(_, g)| {
                        let [a, b] = g;
                        let eye = (a[2]..b[2]).contains(&(base + EYE));
                        let near = ((a[across] + b[across]) * 0.5 - line).abs() < 0.4;
                        let open = |(_, s): &(bool, [[f32; 3]; 2])| {
                            let [c, d] = s;
                            let high = c[2] < base + 1.2 && d[2] > base + 2.;
                            let beside = d[along] - c[along] > d[across] - c[across];
                            let close = c[across] < b[across] + 0.3 && d[across] > a[across] - 0.3;
                            !(high && beside && close && on(s))
                        };
                        eye && near && on(g) && stone.iter().all(open)
                    })
                });
                let table = looks(plan, |along, line, x| {
                    house.storeys[level].glass.iter().any(|g| {
                        let near = ((g[1 - along] + g[3 - along]) * 0.5 - line).abs() < 0.4;
                        let long = g[along + 2] - g[along] > g[3 - along] - g[1 - along];
                        near && long && g[along] < x && x < g[along + 2]
                    })
                });
                for (side, (r, t)) in real.iter().zip(&table).enumerate() {
                    let (r, t) = (wide(r), wide(t));
                    let same =
                        r.len() == t.len() && r.iter().zip(&t).all(|(a, b)| a.abs_diff(*b) < 3);
                    assert!(
                        same,
                        "seed {seed}: floor {level} wall {side}: {r:?} but {t:?}"
                    );
                    windows[level][0] += r.len();
                    windows[level][1] += t.len();
                }
            }
        }
        println!("windows of the house and of the table, floor by floor: {windows:?}");
        assert!(windows[0][0] > 100 && windows[1][0] > 100, "{windows:?}");
    }

    /// Both floors of a flight show it on the board, and the model has its
    /// steps, which stay when there are too many pieces.
    #[test]
    fn every_flight_is_on_the_board_and_on_the_model() {
        use super::super::super::mansionplan::{Side, shaft::Make};
        let plans: Vec<_> = [false, true]
            .map(|upstairs| Layout {
                upstairs,
                ..Layout::blank(20, 14, Design::default().garage)
            })
            .iter()
            .map(|l| l.plan().unwrap())
            .collect();
        for (make, side) in Make::ALL
            .into_iter()
            .flat_map(|m| [Side::Left, Side::Right].map(|s| (m, s)))
        {
            let choices = Choices {
                make,
                stair: Some(side).into(),
                ..Choices::default()
            };
            let h = house::resolve(&plans, choices, Site::SURVEY, caps(true)).unwrap();
            let house = Shown::of(&plans, &h, choices.interior, true);
            let [ground, top] = house.storeys.as_slice() else {
                panic!()
            };
            assert!(ground.down.is_none() && top.up.is_none());
            let (up, down) = (ground.up.as_ref().unwrap(), top.down.as_ref().unwrap());
            assert_eq!([up.side, down.side], [side; 2], "{make:?}");
            assert_eq!(up.walk.map(|v| -v), down.walk);
            assert!(up.steps >= 16 && down.steps > 8 && down.steps < up.steps);
            let flight = house.parts.iter().filter(|p| p.kind == Kind::Stair);
            let flight: Vec<_> = flight.collect();
            // One model, three steps of two leaves, walnut on three sides and
            // the stone on the cut posts, or a row of blocks.
            match make {
                Make::Oak => assert!(flight.len() >= 16, "{}", flight.len()),
                Make::Ship => assert_eq!(flight.len(), 11, "{make:?} {side:?}"),
            }
            for p in flight {
                assert_eq!(p.level, 0);
                assert!(p.order() < (Kind::Inside, 0));
                let [a, b, c, d] = up.area;
                let [x, y, _] = p.prop.at;
                assert!(a - 1. < x && x < c + 1. && b - 1. < y && y < d + 1.);
            }
        }
    }

    #[test]
    fn the_ground_lies_on_a_smaller_foot_beside_the_water() {
        // The largest one, and that of a house of 18 by 12 m.
        let sizes = [([2.2, 1.286], 0.043), ([1.35, 1.286], 0.084)];
        for ((size, shore), dark) in sizes.into_iter().flat_map(|s| [(s, false), (s, true)]) {
            let all = stand(size, shore, dark);
            assert!(all.len() <= 9, "{}", all.len());
            let [x, y] = size.map(|v| v * 0.5);
            let of = |stone: &str| {
                let mut b = [[f32::MAX; 3], [f32::MIN; 3]];
                for p in all.iter().filter(|p| p.model == mm3(stone)) {
                    let mut p = *p;
                    p.at = world(p.at);
                    let [lo, hi] = facade::around_pose(&p).unwrap().1;
                    b = [
                        std::array::from_fn(|i| b[0][i].min(lo[i])),
                        std::array::from_fn(|i| b[1][i].max(hi[i])),
                    ];
                }
                b
            };
            let near = |a: f32, b: f32| assert!((a - b).abs() < 0.0015, "{a} {b}");
            let wood = of([sheet::WALNUT, sheet::PALE][usize::from(dark)]);
            for (at, [low, high]) in [[-x, x], [-y, y - shore], [-0.03, 0.]].iter().enumerate() {
                if at < 2 {
                    near(wood[0][at], *low);
                }
                near(wood[1][at], *high);
            }
            let bed = of(sheet::SLIM_PALE);
            near(bed[0][0], -x);
            near(bed[1][0], x);
            near(bed[1][1], y);
            near(bed[1][2], -0.008);
            // It ends under the wood, and the foot under both of them.
            assert!(bed[0][1] < y - shore - 0.05);
            let foot = of(jamb::MODEL);
            assert!(foot[1][2] < wood[0][2] + 0.002 && foot[1][2] < bed[1][2] - 0.002);
            assert!(foot[1][2] > bed[0][2], "the water has to lie on the foot");
            assert!(foot[0][2] < -0.06, "{}", foot[0][2]);
            for i in 0..2 {
                let half = [x, y][i];
                assert!((0.012..0.02).contains(&(half - foot[1][i])));
                assert!((0.012..0.02).contains(&(half + foot[0][i])));
            }
        }
    }

    #[test]
    fn thin_piers_get_a_core_which_does_not_show_in_the_room() {
        let mut cores = 0;
        for (seed, layouts) in generated() {
            let house = shown(&layouts);
            let boxed = |p: &Part| {
                let mut p = p.prop;
                p.at = world(p.at);
                facade::around_pose(&p).unwrap().1
            };
            let stones = [sheet::WALNUT, sheet::TIMBER].map(mm3);
            let faces: Vec<_> = house
                .parts
                .iter()
                .filter(|p| p.kind != Kind::Core && stones.contains(&p.prop.model))
                .collect();
            for core in house.parts.iter().filter(|p| p.kind == Kind::Core) {
                cores += 1;
                let [a, b] = boxed(core);
                let across = usize::from(b[0] - a[0] > b[1] - a[1]);
                // It hides behind a face as wide and as high as itself.
                let hidden = faces.iter().any(|p| {
                    let [c, d] = boxed(p);
                    p.level == core.level
                        && [1 - across, 2]
                            .iter()
                            .all(|&i| c[i] < a[i] + 0.02 && b[i] < d[i] + 0.02)
                        && (a[across] - c[across]).abs() < 0.4
                });
                assert!(hidden, "seed {seed}: {core:?}");
                // No lining of a wall lies behind it.
                for p in &house.parts {
                    if (p.level, p.kind) != (core.level, Kind::Inside) {
                        continue;
                    }
                    let Some((_, [c, d])) = facade::around_pose(&Extra {
                        at: world(p.prop.at),
                        ..p.prop
                    }) else {
                        continue;
                    };
                    let thin = d[across] - c[across] < 0.05;
                    let inside = (0..2).all(|i| {
                        let r = layouts[core.level].house;
                        r.min[i] + 0.02 < c[i] && d[i] < r.max[i] - 0.02
                    });
                    let on = (0..3).all(|i| {
                        i == across && c[i] > a[i] && d[i] < b[i]
                            || i != across && c[i] < b[i] - 0.1 && d[i] > a[i] + 0.1
                    });
                    assert!(!(thin && inside && on), "seed {seed}: {core:?} {p:?}");
                }
            }
        }
        assert!(cores > 100, "{cores}");
    }

    #[test]
    fn a_roof_lies_over_every_house() {
        for (seed, layouts) in generated() {
            let house = shown(&layouts);
            if house.refused.is_some() {
                continue;
            }
            let top = layouts.len() - 1;
            let roofs: Vec<_> = house
                .parts
                .iter()
                .filter(|p| (p.level, p.kind) == (top, Kind::Roof))
                .filter_map(|p| {
                    let at = world(p.prop.at);
                    Some(facade::around_pose(&Extra { at, ..p.prop })?.1)
                })
                .collect();
            let r = layouts[top].house;
            for [u, v] in [
                [0.02, 0.02],
                [0.98, 0.02],
                [0.5, 0.5],
                [0.02, 0.98],
                [0.98, 0.98],
            ] {
                let at = [
                    r.min[0] + (r.max[0] - r.min[0]) * u,
                    r.min[1] + (r.max[1] - r.min[1]) * v,
                ];
                let covered = |[a, b]: &[[f32; 3]; 2]| (0..2).all(|i| a[i] < at[i] && at[i] < b[i]);
                assert!(roofs.iter().any(covered), "seed {seed}: {at:?}");
            }
        }
    }

    #[test]
    fn the_garage_is_closed_in_every_style() {
        for style in Style::ALL {
            let mut l = Layout::from_design(&Design::default()).unwrap();
            l.choice.style = Some(style);
            let garage = l.plan().unwrap().garage;
            let house = shown(std::slice::from_ref(&l));
            assert!(!garage.bays.is_empty());
            for bay in &garage.bays {
                let [x, _] = bay.floor.center();
                // A model with too many pieces keeps the ones on the outside.
                let closed = house.parts.iter().any(|p| {
                    let at = world(p.prop.at);
                    let b = facade::around_pose(&Extra { at, ..p.prop });
                    p.kind == Kind::Outside
                        && b.is_some_and(|(_, [a, b])| {
                            a[0] < x
                                && x < b[0]
                                && (a[1] - garage.floor.min[1]).abs() < 0.3
                                && b[1] - a[1] < 0.5
                                && a[2] < 0.3
                                && b[2] > 2.8
                        })
                });
                assert!(closed, "{style:?} {x}");
            }
        }
    }

    #[test]
    fn a_survey_can_replace_the_style_without_losing_the_windows() {
        let c = surveyed(&drawing(), None, Some(Style::LightMarble)).unwrap();
        assert_eq!(c.exterior.style, Style::LightMarble);
        assert_eq!(c.interior.style, Some(Style::LightMarble));
        assert_eq!(c.exterior.windows(0, Side::Garden), Windows::Most);
        assert_eq!(c.interior.room(0, 2).furniture, Furniture::Small);
        let c = surveyed(&drawing(), None, None).unwrap();
        assert_eq!(c.exterior.style, Style::Classic);
    }
}
