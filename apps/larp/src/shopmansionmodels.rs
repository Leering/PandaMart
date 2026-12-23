//! A house with one model per floor in place of its shell.
//!
//! The title can refuse a model at three points: when its files are written,
//! when they are loaded, and when the object is to stand and to carry the
//! player. Each time the same drawing is planned once more, and after its last
//! try (shophouse.rs) of single parts, which need no file of ours. Only a house
//! that is small enough has room for them.
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::super::onemodel::mesh::{self, SQUARE, Solid, Storey};
use super::house::House;
use super::site::Stand;
use super::{Extra, MAX_CLOSED, Prop, Role, WALL_HEIGHT, lights, luxe};

/// Most boxes of one floor which stop the player. The title goes through all
/// of them for each question (0x31B3F5). Nobody has measured how many it takes
/// before that costs time. This is a careful guess, twice the 131 of the
/// largest generated drawing.
const MOST_BOXES: usize = 256;
/// The title may take a file only after its own loading was quiet for 10 s, for
/// which the loading test waits up to 30 s. A file then came within one pass
/// (box test of 22 December 2026, 21:00).
pub(super) const LOADS: u64 = 45_000;
/// The objects of that test stood after 139 to 184 ms.
pub(super) const STANDS: u64 = 8_000;
/// What stops the player can come up to 3 s after the object.
pub(super) const CARRIES: u64 = 3_000;
/// Rays for each floor and pass.
const RAYS: usize = 4;
/// The passes come ten times a second. After a longer break than this one the
/// scripts of the game were at rest, as in a load.
const PASS: u64 = 1_000;

/// The time of the passes. Without a pass nobody asks and nobody looks, so a
/// break counts as one pass, however long it was.
#[derive(Clone, Copy, Default, Debug)]
pub(in super::super) struct Passes {
    last: Option<u64>,
    time: u64,
}

impl Passes {
    /// Once a pass, with the time of the clock on the wall.
    pub fn on(&mut self, now: u64) -> u64 {
        let since = self.last.replace(now).map_or(0, |t| now.saturating_sub(t));
        self.time += since.min(PASS);
        self.time
    }
}

type Point = [f32; 3];

/// Whether a test house is of models or there is none. That is for pictures: it
/// may have more objects and lamps than a house of a player, and take longer.
pub(super) fn alone(var: impl Fn(&str) -> Option<String>) -> bool {
    let on = |name: &str, value: &str| var(name).is_some_and(|v| v.trim() == value);
    on("PANDAMART_MODELS_ALONE", "1")
        && on("LARP_TEST_DND", "1")
        && on("PANDAMART_ONE_MODEL", "house")
}

/// The most a house may have: objects, the models of its floors among them, and
/// lamps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Most {
    pub objects: usize,
    pub lamps: usize,
}

impl Most {
    /// For everybody who plays.
    pub const USUAL: Self = Self {
        objects: MAX_CLOSED,
        lamps: lights::LIMIT,
    };
    /// As far as a test may go. The title stops the game when its table of 400
    /// is full. 40 stay free, and in free roam the game needed 34. Of lamps it
    /// draws the nearest 384 of a frame, its own among them (0x22887b), so more
    /// of them cost time only.
    const TEST: Self = Self {
        objects: 320,
        lamps: 72,
    };

    /// What `PANDAMART_HOUSE_OBJECTS` and `PANDAMART_HOUSE_LAMPS` ask for, only
    /// for a house of models alone. Without them it has the usual limits.
    pub fn asked(var: impl Fn(&str) -> Option<String>) -> Self {
        if !alone(&var) {
            return Self::USUAL;
        }
        let of = |name: &str, usual: usize, most: usize| {
            let asked = var(name).and_then(|v| v.trim().parse().ok());
            asked.map_or(usual, |n: usize| n.clamp(usual, most))
        };
        let (usual, most) = (Self::USUAL, Self::TEST);
        Self {
            objects: of("PANDAMART_HOUSE_OBJECTS", usual.objects, most.objects),
            lamps: of("PANDAMART_HOUSE_LAMPS", usual.lamps, most.lamps),
        }
    }

    /// Entries of the title's script table which stay free for the game.
    pub fn reserve(self) -> i32 {
        super::super::RESERVE_FOR_GAME - (self.objects - MAX_CLOSED) as i32
    }

    /// The most objects for a house beside those in the script table. None if
    /// nobody knows them, or if the game needs what is free.
    pub fn room(self, pool: Option<(i32, u32)>) -> Option<usize> {
        let (used, size) = pool?;
        let used = usize::try_from(used).ok()? + self.reserve() as usize;
        (size as usize)
            .checked_sub(used)
            .map(|n| n.min(self.objects))
    }

    pub fn fits(self, pool: Option<(i32, u32)>, n: usize) -> bool {
        self.room(pool).is_some_and(|most| n <= most)
    }
}

/// Why a floor is no model now.
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) enum Fail {
    /// The next try may go well.
    Once(String),
    /// Every other try of this session ends in the same way.
    Always(String),
    /// The game crashed the last times it got models of ours. Nobody tries it
    /// again but the player.
    Crashed,
}

impl Fail {
    /// The same with the place in front of it.
    fn at(self, place: &str) -> Self {
        match self {
            Self::Once(why) => Self::Once(format!("{place}: {why}")),
            Self::Always(why) => Self::Always(format!("{place}: {why}")),
            Self::Crashed => Self::Crashed,
        }
    }
}

impl From<String> for Fail {
    fn from(why: String) -> Self {
        Self::Once(why)
    }
}

impl From<&str> for Fail {
    fn from(why: &str) -> Self {
        Self::Once(why.into())
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Once(why) | Self::Always(why) => why,
            Self::Crashed => "the game closed twice in a row while the floors of a home loaded",
        })
    }
}

impl From<Fail> for String {
    fn from(why: Fail) -> Self {
        why.to_string()
    }
}

/// What the title does for the models of a house.
pub(in super::super) trait Title: Send + Sync {
    /// Whether a floor can be written. Once a pass on the script thread, as
    /// long as a house of models is wanted or stands.
    fn ready(&self) -> Result<bool, Fail>;
    /// Writes the files of a floor and gives the key of its model. The title
    /// does not hear of them yet. On the thread of the plan, for every house.
    fn write(&self, floor: &Storey) -> Result<u64, Fail>;
    /// Whether the title has room for all of these models. If one of its tables
    /// is full it stops the game, so nobody asks for a model before this. Once
    /// for a house, on the script thread.
    fn room(&self, models: &[u64]) -> Result<(), Fail>;
    /// Whether the title has the model. The first call asks for it. Once a
    /// pass, on the script thread.
    fn known(&self, model: u64) -> Result<bool, Fail>;
    /// The object of this model did not stand or carry. The title keeps what it
    /// has of a name, so the next `write` of the floor takes another one.
    fn spoiled(&self, _model: u64) {}
    /// The player held the button for a house. There is no `Fail::Crashed` in
    /// this session any more.
    fn dare(&self) {}
    /// For what a crash leaves behind (shopmodelguard.rs). Once a pass, before
    /// the objects of a new house are made: whether all its floors stand, or
    /// None without a house of models. `loaded` is false while a save loads.
    /// `Err` if there must be no new object of a model.
    fn pass(&self, _floors: Option<bool>, _loaded: bool, _now: u64) -> Result<(), Fail> {
        Ok(())
    }
}

/// A floor whose files are written.
#[derive(Clone, Debug)]
pub(in super::super) struct Floor {
    number: usize,
    /// Its object, in the world.
    pub piece: Extra,
    /// Rays down onto places where one stands, in the world. Each ends as far
    /// under the place as it starts over it.
    rays: Vec<[Point; 2]>,
    /// It was written with what is built in, if anything is.
    pub furnished: bool,
}

/// How far over the floor a ray starts. A table is higher, so some of them
/// start under one.
const OVER: f32 = 0.4;

/// Places on the floor of a storey, from its origin, spread over all of it.
fn places(s: &Storey) -> Vec<Point> {
    let low = s.floor as f32 * WALL_HEIGHT + 0.5 - s.origin[2];
    let top = |o: &mesh::Obstacle| o.middle[2] + o.half[2];
    let flat = |o: &&mesh::Obstacle| {
        o.axes == SQUARE && o.half[2] < 0.3 && o.half[0].min(o.half[1]) > 0.5 && top(o) < low
    };
    let mut out = Vec::new();
    for o in s.obstacles.iter().filter(flat) {
        for [x, y] in [[0., 0.], [-0.6, -0.6], [0.6, 0.6], [-0.6, 0.6], [0.6, -0.6]] {
            let at = [
                o.middle[0] + x * o.half[0],
                o.middle[1] + y * o.half[1],
                top(o),
            ];
            // A wall, a step or a lower part under this one.
            let clear = |p: &mesh::Obstacle| {
                (0..2).any(|i| (at[i] - p.middle[i]).abs() > p.half[i] + 0.1)
                    || top(p) < at[2] + 0.001
                    || p.middle[2] - p.half[2] > at[2] + OVER + 0.1
            };
            if s.obstacles.iter().all(clear) {
                out.push(at);
            }
        }
    }
    out
}

/// Writes the models of a house. `Err` says which floor cannot be one. They
/// come without what is built in if the caller wants them `bare`, or if that
/// can never be written. Other faults are for the next try.
pub(super) fn write(house: &House, title: &dyn Title, bare: bool) -> Result<Vec<Floor>, Fail> {
    let parts = house.parts().0;
    let shell = parts.len().saturating_sub(house.shell.fabric.built_in);
    if !bare && shell < parts.len() {
        let all = AssertUnwindSafe(|| floors(&parts, house, title));
        let all = catch_unwind(all).unwrap_or_else(|_| Err(Fail::Always("panicked".into())));
        let Err(Fail::Always(why)) = all else { return all };
        tracing::warn!("mansion: nothing built in, {why}");
    }
    let mut all = floors(&parts[..shell], house, title)?;
    all.iter_mut().for_each(|f| f.furnished = false);
    Ok(all)
}

/// The floors of these parts. No file is written if the drawing is the reason
/// for an `Err`.
fn floors(parts: &[Solid], house: &House, title: &dyn Title) -> Result<Vec<Floor>, Fail> {
    let built = mesh::build(parts, true).map_err(Fail::Always)?;
    let mut all = Vec::new();
    for s in &built.storeys {
        let boxes = s.obstacles.len();
        let never = |why: String| Err(Fail::Always(format!("floor {}: {why}", s.floor + 1)));
        if boxes > MOST_BOXES {
            return never(format!("{boxes} boxes, more than {MOST_BOXES}"));
        }
        if let Some(o) = s.obstacles.iter().find(|o| o.axes != SQUARE) {
            return never(format!("a tilted box at {:.2?}", o.middle));
        }
        let places = places(s);
        if places.is_empty() {
            return never("nowhere to stand".into());
        }
        all.push((s, places));
    }
    let made = |(s, places): (&Storey, Vec<Point>)| {
        let model = title
            .write(s)
            .map_err(|why| why.at(&format!("floor {}", s.floor + 1)))?;
        Ok(Floor::new(s, model, &house.stand, &places))
    };
    all.into_iter().map(made).collect()
}

impl Floor {
    fn new(s: &Storey, model: u64, stand: &Stand, places: &[Point]) -> Self {
        let at = |p: Point| stand.built(std::array::from_fn(|i| s.origin[i] + p[i]));
        let ray = |&[x, y, z]: &Point| [at([x, y, z + OVER]), at([x, y, z - OVER])];
        Self {
            number: s.floor + 1,
            piece: Extra {
                model,
                at: at([0.; 3]),
                heading: stand.site.yaw.rem_euclid(360.),
                nosnap: true,
                role: Role::Structure,
                ..Extra::PLAIN
            },
            rays: places.iter().map(ray).collect(),
            furnished: true,
        }
    }
}

/// Before the title is asked for the first of them.
pub(super) fn room(floors: &[Floor], title: &dyn Title) -> Result<(), Fail> {
    let models: Vec<_> = floors.iter().map(|f| f.piece.model).collect();
    title.room(&models)
}

/// Whether the title has all of them, or why it will not. `since` is when it
/// was asked first.
pub(super) fn known(
    floors: &[Floor],
    title: &dyn Title,
    since: u64,
    now: u64,
) -> Option<Result<(), Fail>> {
    let mut missing = None;
    // All of them in each pass, so that they load side by side.
    for f in floors {
        match title.known(f.piece.model) {
            Ok(true) => {}
            Ok(false) => missing = missing.or(Some(f.number)),
            Err(why) => return Some(Err(why.at(&format!("floor {} did not load", f.number)))),
        }
    }
    match missing {
        None => Some(Ok(())),
        Some(_) if now < since + LOADS => None,
        Some(n) => Some(Err(format!("floor {n} did not load").into())),
    }
}

/// Looks whether the floors stand and carry the player.
#[derive(Debug)]
pub(super) struct Watch {
    floors: Vec<Floor>,
    /// Both times below are of these.
    passes: Passes,
    since: u64,
    /// Since when all of them stand.
    stood: Option<u64>,
    met: Vec<bool>,
    turn: usize,
}

impl Watch {
    pub fn new(floors: Vec<Floor>, now: u64) -> Self {
        let mut passes = Passes::default();
        Self {
            met: vec![false; floors.len()],
            floors,
            since: passes.on(now),
            passes,
            stood: None,
            turn: 0,
        }
    }

    /// Whether there are objects of all floors.
    pub fn stand(&self, props: &[Prop], now: u64) -> bool {
        let stands = |f: &Floor| luxe::live(props, now, f.piece).is_some();
        self.floors.iter().all(stands)
    }

    /// Whether all of them stood and carried at the last look.
    pub fn carry(&self) -> bool {
        self.stood.is_some() && self.met.iter().all(|met| *met)
    }

    /// The models of the floors without an object. If all have one, those which
    /// no ray has met.
    pub fn amiss(&self, props: &[Prop], now: u64) -> Vec<u64> {
        let gone = |f: &&Floor| luxe::live(props, now, f.piece).is_none();
        let gone: Vec<_> = self
            .floors
            .iter()
            .filter(gone)
            .map(|f| f.piece.model)
            .collect();
        if !gone.is_empty() {
            return gone;
        }
        let unmet = self.floors.iter().zip(&self.met).filter(|(_, met)| !**met);
        unmet.map(|(f, _)| f.piece.model).collect()
    }

    /// The player is too far away for a ray. The time starts anew.
    pub fn wait(&mut self, now: u64) {
        let time = self.passes.on(now);
        if self.stood.is_some() {
            self.stood = Some(time);
        }
    }

    /// Once a pass, also after an `Ok`. `strike` gives the object which a ray
    /// meets first, and where. No ray is needed once each floor was met, unless
    /// one of them is lost and made again.
    pub fn look(
        &mut self,
        props: &[Prop],
        now: u64,
        strike: impl Fn([Point; 2]) -> Option<([u64; 2], Point)>,
    ) -> Option<Result<(), String>> {
        let time = self.passes.on(now);
        let mut owners = Vec::with_capacity(self.floors.len());
        for f in &self.floors {
            let Some(id) = luxe::live(props, now, f.piece) else {
                // It was there and is made again.
                if self.stood.take().is_some() {
                    self.since = time;
                    self.met.fill(false);
                }
                let late = time >= self.since + STANDS;
                return late.then(|| Err(format!("floor {} does not stand", f.number)));
            };
            owners.push(id);
        }
        let stood = *self.stood.get_or_insert(time);
        if self.carry() {
            return Some(Ok(()));
        }
        for ((f, met), id) in self.floors.iter().zip(&mut self.met).zip(&owners) {
            for i in 0..RAYS.min(f.rays.len()) {
                let ray = f.rays[(self.turn * RAYS + i) % f.rays.len()];
                let face = (ray[0][2] + ray[1][2]) * 0.5;
                *met |=
                    strike(ray).is_some_and(|(of, at)| of == *id && (at[2] - face).abs() < 0.02);
            }
        }
        self.turn += 1;
        match self.met.iter().position(|m| !m) {
            None => Some(Ok(())),
            Some(i) if time >= stood + CARRIES => Some(Err(format!(
                "floor {} carries nobody",
                self.floors[i].number
            ))),
            Some(_) => None,
        }
    }
}
