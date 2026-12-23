//! Resolve a drawing to one complete house before anything is made. No game
//! calls here, so the survey, the offline dump and the tests agree.
use super::super::Role;
use super::super::mansionplan::{
    Entrance, Rect, Roof, Room,
    edit::Layout,
    reef,
    shaft::{self, Make, Prefer, Shaft},
};
use super::budget::{self, Terms, Want};
use super::choice::{Exterior, Side, Style, Windows};
use super::fabric::{self, Fabric, Solid};
use super::furnish::FitIssue;
use super::garden::Garden;
use super::interior::{self, Furniture, Interior};
use super::models::Most;
use super::mood::Mood;
use super::rooms::{self, Bare, Fitted, Rooms};
use super::site::{Site, Stand};
use super::{
    Check, Extra, MAX_CLOSED, Plan, Sample, Shell, WALL_HEIGHT, builtin, climb, cloth, console,
    drive, envelope, exposed_face, facade, fits_closed, furnish, hall, lights, luxe, mm3, oak,
    paint, refit, salon, sound, style, walls, world,
};
use std::cell::{OnceCell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the player chose. The default is a finished house of its own.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Choices {
    pub exterior: Exterior,
    pub interior: Interior,
    /// Side of the first flight, as the player sees the drawing.
    pub stair: Prefer,
    pub make: Make,
    /// These are for the mirrored drawing.
    pub mirrored: bool,
    /// Leave the stairs out, to compare the rest of the house.
    #[cfg(test)]
    pub flat: bool,
}

impl Choices {
    /// One style for the whole house, except for rooms with one of their own.
    /// None takes the one the rooms ask for.
    pub fn styled(style: Option<Style>, mut interior: Interior) -> Self {
        interior.style = style.or(interior.style);
        Self {
            exterior: Exterior::styled(interior.style.unwrap_or_default()),
            interior,
            ..Self::default()
        }
    }

    /// The same choices for the drawing as it is built, turned over or not.
    /// The rooms learn what the house around them has.
    fn settled(self, mirrored: bool) -> Self {
        let Self {
            mut exterior,
            mut interior,
            mut stair,
            ..
        } = self;
        if mirrored {
            exterior = exterior.mirrored();
            interior = interior.mirrored();
            stair = stair.mirrored();
        }
        interior.house = exterior.style;
        interior.floor = exterior.floor;
        Self {
            exterior,
            interior,
            stair,
            mirrored: self.mirrored != mirrored,
            ..self
        }
    }
}

#[cfg(test)]
impl Choices {
    /// The rooms of the surveys before there were styles and stairs.
    pub fn surveyed() -> Self {
        Self {
            interior: Interior::SURVEYED,
            flat: true,
            ..Self::default()
        }
    }
}

/// What the running game can carry.
#[derive(Clone, Copy, Debug)]
pub(super) struct Caps {
    /// Script objects in use and the size of their table.
    pub pool: Option<(i32, u32)>,
    /// The title can hide a wall behind glass and protect the pane. No house
    /// goes up without that.
    pub glazing: bool,
    /// Its floors are to be models of ours, whose stone is smooth. The house is
    /// counted as it is made: one object for each floor and the pieces beside
    /// them. It does not have to fit as single parts too.
    pub models: bool,
    /// For the pictures of a test (`models::alone`): there is no house at all
    /// without its models, and it may take longer.
    pub alone: bool,
    /// Fixtures which find no lamp of their own and come down again after the
    /// count. Only with `models`, where `resolve` knows them from a first try.
    pub down: usize,
    /// Its limits, `Most::USUAL` unless a test of models alone asks for more.
    pub most: Most,
}

impl Caps {
    /// Whether a house of so many objects goes up.
    fn holds(self, objects: usize) -> bool {
        self.most.fits(self.pool, objects.saturating_sub(self.down))
    }
}

/// One part of the house, and why it is missing if it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Feature {
    /// None for the finished shell and the stairs, which no house goes
    /// without.
    pub want: Option<Want>,
    /// How many more objects the house has with it.
    pub objects: usize,
    pub lights: usize,
    pub refused: Option<&'static str>,
}

pub(super) const FULL: &str = "no objects left for it";
const NO_PLACE: &str = "no place for it in this drawing";
pub(super) const NO_STAIRS: &str = "no place for the stairs";

/// Why a house cannot have a floor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Bar {
    /// The shell and its stairs take too many objects.
    Objects,
    /// The stairs up to it have no place.
    Stairs,
}

pub(super) struct House {
    /// As it was built, which is mirrored for a garage on the left.
    pub plans: Vec<Plan>,
    /// Everything below is in the frame of these plans. This puts it on the
    /// ground.
    pub stand: Stand,
    pub shell: Shell,
    pub front: Option<facade::Front>,
    pub lights: Vec<lights::Light>,
    pub features: Vec<Feature>,
    pub report: Vec<String>,
    /// None for the inspections of a stair, which have no outside.
    pub sound: Option<sound::Sound>,
}

impl Feature {
    pub fn report(&self) {
        if let (Some(want), Some(FULL)) = (self.want, self.refused) {
            tracing::info!(
                "mansion trial: level {} left out {want:?}: {FULL}",
                want.level() + 1
            );
        }
    }
}

impl House {
    /// Its shell with the stairs as solid parts, for one model per floor, and the
    /// pieces which stay objects beside them. The parts are in metres from
    /// `site.floor` with left and right as they stand there, but not turned.
    pub fn parts(&self) -> (Vec<Solid>, Vec<Extra>) {
        let own = &self.shell.fabric;
        let parts = if self.stand.mirrored {
            fabric::mirrored(&own.parts)
        } else {
            own.parts.clone()
        };
        (parts, own.rest(&self.shell).collect())
    }

    /// Its objects, with `models` as in `Caps`.
    pub fn objects(&self, models: bool) -> usize {
        objects(&self.shell, self.plans.len(), models)
    }

    /// Objects which this house had for its furniture. Its stairs belong to the
    /// shell.
    pub fn spare(&self) -> usize {
        let shell = self.features.iter().find(|f| f.want.is_none());
        MAX_CLOSED.saturating_sub(shell.map_or(0, |f| f.objects))
    }

    /// Rooms which should have furniture and got none, by floor and room, and
    /// why.
    pub fn empty_rooms(&self) -> Vec<(usize, usize, &'static str)> {
        let rooms = self.shell.terms.rooms.as_ref();
        let mut out = Vec::new();
        for (level, plan) in self.plans.iter().enumerate() {
            for (i, room) in plan.rooms.iter().enumerate() {
                let want = Some(Want::Room(level, i));
                let why = match self.features.iter().find(|f| f.want == want) {
                    Some(f) => f.refused,
                    // No set was ever drawn for a room of this shape.
                    None => rooms
                        .filter(|r| r.interior.furnishes(level, i, room))
                        .map(|_| NO_PLACE),
                };
                out.extend(why.map(|why| (level, i, why)));
            }
        }
        out
    }

    /// Rooms by floor and number, and `None` for the hall of a floor, where the
    /// objects did not reach for a lamp one can see.
    pub fn without_lamp(&self) -> Vec<(usize, Option<usize>)> {
        interior::without_fixture(&self.plans, &self.shell, &self.lights)
    }

    /// Why the entrance hall has no group in its middle, where it is more than
    /// a passage.
    pub fn empty_entrance(&self) -> Option<&'static str> {
        let rooms = self.shell.terms.rooms.as_ref()?;
        if !super::salon::is_hall(self.plans.first()?) {
            return None;
        }
        let main = self.features.iter().filter(|f| match f.want {
            Some(Want::Salon(0, n)) => rooms.halls[n].is_main(),
            _ => false,
        });
        let mut why = Some(NO_PLACE);
        for f in main {
            if f.objects > 0 {
                return None;
            }
            why = f.refused.or(why);
        }
        why
    }

    /// Every furnished aquarium by floor and room. Its tank stands along the
    /// wall, or on a table for the reason given.
    pub fn aquariums(&self) -> Vec<(usize, usize, Option<&'static str>)> {
        let furnished = |level, room| {
            let set = Some(Want::Room(level, room));
            let mut all = self.features.iter();
            all.any(|f| f.want == set && f.refused.is_none())
        };
        let tanks = self.features.iter().filter_map(|f| match f.want {
            Some(Want::Tank(level, room, reef::Size::One)) if furnished(level, room) => {
                Some((level, room, f.refused))
            }
            _ => None,
        });
        tanks.collect()
    }

    /// One of the two fixed stair surveys, which take no optional parts.
    pub fn inspection(shell: Shell, plans: &[Plan]) -> Self {
        Self {
            plans: plans.to_vec(),
            stand: Stand {
                site: Site::SURVEY,
                mirrored: false,
            },
            lights: lights::share(plans, &shell.tanks, &[]),
            shell,
            front: None,
            features: Vec::new(),
            report: Vec::new(),
            sound: None,
        }
    }
}

/// Objects of a house, with `models` as in `Caps`.
fn objects(shell: &Shell, floors: usize, models: bool) -> usize {
    if models {
        shell.fabric.rest(shell).count() + floors
    } else {
        shell.pieces.len()
    }
}

/// The house with everything its terms allow. It is counted afterwards.
struct Built {
    shell: Shell,
    front: facade::Front,
    ceilings: Vec<f32>,
    lounge: bool,
    halls: usize,
}

thread_local! {
    /// Set for a house which is only looked at. Whoever buys or loads one works
    /// on a thread without it.
    static STOP: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// What unwinds a thread out of a house which nobody waits for.
struct Stopped;

/// Do some work on houses unless `stop` is set before it is done.
pub(in super::super) fn unless<R>(stop: &Arc<AtomicBool>, work: impl FnOnce() -> R) -> Option<R> {
    STOP.set(Some(stop.clone()));
    let done = catch_unwind(AssertUnwindSafe(work));
    STOP.set(None);
    match done {
        Ok(done) => Some(done),
        Err(why) if why.is::<Stopped>() => None,
        Err(why) => resume_unwind(why),
    }
}

/// Between two trial builds. Nothing is half done there.
fn go_on() {
    if STOP.with_borrow(|s| s.as_ref().is_some_and(|s| s.load(Ordering::Relaxed))) {
        resume_unwind(Box::new(Stopped));
    }
}

/// The outside of a house of models while its groups are tried one by one. That
/// is three quarters of the work for five floors. It has no furniture before
/// its checks, so the last house is raised without it.
struct Kept {
    floors: usize,
    tanks: Vec<(usize, usize, Rect)>,
    garden: f32,
    outside: envelope::Envelope,
    /// Its ceilings over the stairs: the pieces with them, and the parts.
    hung: Option<(Vec<Extra>, Fabric)>,
    /// The house after each flight, with what that one depends on.
    flights: Vec<(Upon, Steps)>,
    /// The ceiling of the top floor, with what it goes around.
    top: Option<([Vec<cloth::Box3>; 2], Vec<Extra>)>,
}

/// What of the furniture and the terms a flight depends on (`climb::flight`).
type Upon = (Vec<Rect>, bool);

/// What `climb::flight` changes in a shell.
#[derive(Clone)]
struct Steps {
    pieces: Vec<Extra>,
    slabs: usize,
    finishes: usize,
    probes: Vec<Sample>,
    climb: climb::Climb,
}

impl Kept {
    /// `climb::raise`, but only from the first flight on which has to go around
    /// something else than the last time.
    fn climb(&mut self, s: &mut Shell, plans: &[Plan]) -> Result<(), String> {
        let upon = |level| {
            let treads = s.terms.takes(Want::Treads(level));
            (climb::heads(s, plans, level), treads)
        };
        let upon: Vec<Upon> = (0..s.climb.shafts.len()).map(upon).collect();
        if upon.is_empty() {
            return climb::raise(s, plans);
        }
        let pairs = self.flights.iter().zip(&upon);
        let same = pairs.take_while(|(old, new)| old.0 == **new).count();
        self.flights.truncate(same);
        if let Some((_, last)) = self.flights.last() {
            let last = last.clone();
            (s.pieces, s.probes, s.climb) = (last.pieces, last.probes, last.climb);
            (s.slabs, s.finishes) = (last.slabs, last.finishes);
        }
        for (level, upon) in upon.into_iter().enumerate().skip(same) {
            climb::flight(s, plans, level, upon.0.clone())?;
            let steps = Steps {
                pieces: s.pieces.clone(),
                slabs: s.slabs,
                finishes: s.finishes,
                probes: s.probes.clone(),
                climb: s.climb.clone(),
            };
            self.flights.push((upon, steps));
        }
        Ok(())
    }
}

impl Built {
    fn raise(
        plans: &[Plan],
        shafts: &[Shaft],
        choices: Choices,
        site: Site,
        terms: Terms,
    ) -> Result<Self, String> {
        Self::tried(plans, shafts, choices, site, terms, None)
    }

    /// `raise`, with what can stay of the house before it if there is a place
    /// to keep that. Such a house is only counted: its parts are not aligned.
    fn tried(
        plans: &[Plan],
        shafts: &[Shaft],
        choices: Choices,
        site: Site,
        terms: Terms,
        mut kept: Option<&mut Option<Kept>>,
    ) -> Result<Self, String> {
        go_on();
        let mut shell = Shell {
            drop: site.drop(),
            shoot: choices.exterior.shoot,
            terms,
            ..Shell::default()
        };
        furnish_rooms(&mut shell, plans)?;
        let solid = match &kept {
            Some(_) => Vec::new(),
            None => interior::solid(&shell),
        };
        let inside = envelope::Inside {
            tanks: &standing(&shell, plans),
            cases: &choices.interior.cases(plans),
            solid: &solid,
            walls: &choices.interior.walls(plans),
            // Without the garden the terrace needs no more than usual.
            garden: (choices.interior.garden)
                .filter(|_| shell.terms.takes(Want::Hall(budget::Group::Terrace)))
                .map_or(0., Garden::deep),
        };
        let new = || envelope::build(plans, &choices.exterior, &site, inside);
        let outside = if let Some(kept) = kept.as_deref_mut() {
            let same = |k: &Kept| {
                (k.floors, &k.tanks[..], k.garden) == (plans.len(), inside.tanks, inside.garden)
            };
            if !kept.as_ref().is_some_and(same) {
                *kept = Some(Kept {
                    floors: plans.len(),
                    tanks: inside.tanks.to_vec(),
                    garden: inside.garden,
                    outside: new()?,
                    hung: None,
                    flights: Vec::new(),
                    top: None,
                });
            }
            kept.as_ref().map(|k| k.outside.clone()).unwrap_or_default()
        } else {
            new()?
        };
        shell.pieces = outside.pieces;
        shell.finishes = outside.finishes;
        shell.probes = outside.probes;
        shell.decks = outside.decks;
        shell.drive = outside.drive;
        shell.notes = outside.notes;
        shell.lined = outside.lined;
        shell.fabric.parts = outside.parts;
        shell.closed = outside.closed;
        let mut kept = kept.and_then(Option::as_mut);
        // The stairs lay the ceiling under them again around their opening.
        let hang = |level: usize, s: &mut Shell, top: Option<&mut Kept>| {
            let base = level as f32 * WALL_HEIGHT;
            let z = base + outside.ceilings[level];
            let taken = cloth::taken(&plans[level], base, &s.pieces);
            let old = top.as_ref().and_then(|k| k.top.as_ref());
            let cloth = match old.filter(|(old, _)| *old == taken) {
                Some((_, cloth)) => cloth.clone(),
                None => {
                    let cloth = cloth::around(&plans[level], z, &taken);
                    let cloth = cloth.ok_or("no ceiling of this size")?;
                    if let Some(kept) = top {
                        kept.top = Some((taken, cloth.clone()));
                    }
                    cloth
                }
            };
            s.fabric.ceiling(level, plans[level].house, z, &cloth);
            s.pieces.extend(cloth);
            Ok::<_, &str>(())
        };
        if let Some((pieces, fabric)) = kept.as_ref().and_then(|k| k.hung.as_ref()) {
            (shell.pieces, shell.fabric) = (pieces.clone(), fabric.clone());
        } else {
            for level in 0..shafts.len() {
                hang(level, &mut shell, None)?;
            }
            if let Some(kept) = &mut kept {
                kept.hung = Some((shell.pieces.clone(), shell.fabric.clone()));
            }
        }
        shell.climb.shafts = shafts.to_vec();
        shell.climb.mirrored = choices.mirrored;
        match &mut kept {
            Some(kept) => kept.climb(&mut shell, plans)?,
            None => climb::raise(&mut shell, plans)?,
        }
        shell.fabric.replace(&shell.pieces, &outside.kept);
        oak::bedrooms(&mut shell, plans, usize::MAX / 2);
        if shell.terms.takes(Want::Bowls) {
            for set in &mut shell.furnishings {
                set.extend(furnish::centerpiece(set));
            }
        }
        let furniture = shell.furnishings.iter().flatten().map(|f| f.prop);
        shell.pieces.extend(furniture);
        shell.street = Some(luxe::Street);
        style::tank_fronts(&mut shell, plans, &outside.ceilings);
        console::dress(&mut shell, plans);
        refit::dress(&mut shell, plans);
        let pool = Some((0, u32::MAX));
        let lounge = style::garden_lounge(&mut shell, plans, pool);
        let halls = hall::dress(&mut shell, plans);
        paint::dress(&mut shell, plans);
        for level in shafts.len()..plans.len() {
            hang(level, &mut shell, kept.as_deref_mut())?;
        }
        // The smooth ceiling is what the lining of the stairs meets.
        let under: Vec<_> = outside.ceilings.iter().map(|c| c - WALL_HEIGHT).collect();
        let rail = if choices.mirrored { -1. } else { 1. };
        shell.fabric.climb(shafts, &under, rail);
        if kept.is_none() {
            shell.fabric.align();
        }
        Ok(Self {
            shell,
            front: outside.front,
            ceilings: outside.ceilings,
            lounge,
            halls,
        })
    }

    fn count(&self, caps: Caps) -> usize {
        objects(&self.shell, self.ceilings.len(), caps.models)
    }

    fn holds(&self, caps: Caps) -> bool {
        caps.holds(self.count(caps))
    }

    fn report(&self) -> Vec<String> {
        let mut out = self.shell.climb.report();
        if self.lounge {
            out.push("furnished the garden lounge and dining room".into());
        }
        out.push(format!("dressed the halls with {} pieces", self.halls));
        out
    }
}

/// A house without any limit, but before its lounge and hall furniture.
#[cfg(test)]
pub(super) fn whole(plans: &[Plan]) -> Result<Shell, String> {
    use budget::Group;
    let halls = [
        Group::Console,
        Group::Rug,
        Group::Plants,
        Group::Terrace,
        Group::Seats,
    ]
    .map(Want::Hall);
    let without = halls.into_iter().chain([Want::Lounge]).collect();
    let terms = Terms::counted(without, None);
    let built = Built::raise(plans, &[], Choices::surveyed(), Site::SURVEY, terms)?;
    Ok(Shell {
        terms: Terms::default(),
        ..built.shell
    })
}

/// The wall tanks which went in, by floor and room, with the ground they
/// cover. A hand's breadth beside them belongs to them.
pub(super) fn standing(shell: &Shell, plans: &[Plan]) -> Vec<(usize, usize, Rect)> {
    let sets = &shell.furnishings;
    shell
        .tanks
        .iter()
        .filter(|(level, _, d)| sets.iter().any(|s| furnish::has_wall_tank(s, *level, d)))
        .map(|&(level, i, d)| {
            let (mut at, room) = (d.footprint(), plans[level].rooms[i].floor);
            for i in 0..2 {
                if at.min[i] - room.min[i] < 0.35 {
                    at.min[i] = room.min[i];
                }
                if room.max[i] - at.max[i] < 0.35 {
                    at.max[i] = room.max[i];
                }
            }
            (level, i, at)
        })
        .collect()
}

/// Every room set which fits its room, and the wall tanks among them.
fn furnish_rooms(shell: &mut Shell, plans: &[Plan]) -> Result<(), &'static str> {
    let rooms = shell.terms.rooms.clone();
    for (level, plan) in plans.iter().enumerate() {
        let panels = walls::panels(plan).map_err(|e| e.reason())?;
        for (i, room) in plan.rooms.iter().enumerate() {
            if let Some(rooms) = &rooms
                && !interior::is_furnished(&shell.terms, rooms, level, i)
            {
                let mut bare = rooms.bare.iter().filter(|b| (b.0, b.1) == (level, i));
                if shell.terms.takes(Want::Lamp(level, i))
                    && let Some((.., [lamp, _])) = bare.next()
                {
                    shell.furnishings.push(lamp.pieces(paint::hall(rooms)));
                }
                continue;
            }
            if !shell.terms.takes(Want::Room(level, i)) {
                continue;
            }
            if let Some(rooms) = &rooms {
                let (tank, sets) =
                    interior::furnish(rooms, plans, &shell.terms, [level, i], &panels);
                shell.furnishings.extend(sets);
                shell.tanks.extend(tank.map(|d| (level, i, d)));
                continue;
            }
            let size = shell.terms.tank(level, i);
            let tank = furnish::fitted_tank(plan, room, &panels, size);
            let sets = furnish::sized_set(plan, room, &panels, level, tank);
            shell.furnishings.extend(sets);
            shell.tanks.extend(tank.map(|d| (level, i, d)));
        }
    }
    if let Some(rooms) = &rooms {
        let on = paint::hall(rooms);
        for (n, h) in rooms.halls.iter().enumerate() {
            if interior::stands(&shell.terms, rooms, n) {
                shell.furnishings.push(h.pieces(on));
            }
        }
    }
    Ok(())
}

/// The builders know a garage on the right. Mirror a house which has it on
/// the left, and let its stand turn it back.
fn garage_right(plans: &[Plan]) -> Result<(Vec<Plan>, bool), String> {
    let left = |p: &Plan| p.garage.floor.center()[0] < p.house.center()[0];
    if !plans.first().is_some_and(left) {
        return Ok((plans.to_vec(), false));
    }
    let turned: Result<Vec<_>, _> = plans.iter().map(Plan::mirrored).collect();
    Ok((turned.map_err(|e| format!("mirrored drawing {e:?}"))?, true))
}

/// The drawing and its choices as the builders take them, and whether they
/// are mirrored.
pub(super) fn built(
    plans: &[Plan],
    choices: Choices,
) -> Result<(Vec<Plan>, Choices, bool), String> {
    let (plans, mirrored) = garage_right(plans)?;
    Ok((plans, choices.settled(mirrored), mirrored))
}

/// Why a room of a drawn floor would stand empty, asked at the desk before
/// there is a house. It takes the glass of a new house around this floor, but
/// cannot know how many objects the other floors use.
pub(in super::super) fn fit_checker(plan: &Plan) -> impl Fn(&Room) -> Option<FitIssue> + '_ {
    let house = OnceCell::new();
    move |room| {
        let i = plan.rooms.iter().position(|r| r.id == room.id)?;
        let open = Interior::default();
        // A drawing which cannot be built is the planner's to report.
        let (plans, bare) = house.get_or_init(|| around(plan, open)).as_ref()?;
        let level = plans.len() - 1;
        let why = rooms::obstacle(plans, [level, i], &open, bare)?;
        // The house would close a wall for it.
        let room = &plans[level].rooms[i];
        let mut sides = beside(&plans[level], room).filter(|_| open.has_cases(level, i, room));
        let closed = sides.any(|side| {
            let own = open.closing(level, i, side);
            let house = around(plan, own);
            house.is_some_and(|(p, b)| rooms::obstacle(&p, [level, i], &own, &b).is_none())
        });
        (!closed).then_some(why)
    }
}

/// The outside walls of a room.
fn beside(plan: &Plan, room: &Room) -> impl Iterator<Item = Side> + use<> {
    let (r, house) = (room.floor, plan.house);
    let gaps = [
        (Side::Street, r.min[1] - house.min[1]),
        (Side::Garden, r.max[1] - house.max[1]),
        (Side::Left, r.min[0] - house.min[0]),
        (Side::Right, r.max[0] - house.max[0]),
    ];
    let near = gaps.into_iter().filter(|g| g.1.abs() < 0.01);
    near.map(|g| g.0)
}

/// Whether cases stand in a room at an outside wall which has glass of the
/// house's own choice.
fn may_close(plans: &[Plan], choices: Choices) -> bool {
    let rooms = plans.iter().enumerate();
    let mut rooms = rooms.flat_map(|(level, plan)| {
        let all = plan.rooms.iter().enumerate();
        all.map(move |(i, room)| (level, plan, i, room))
    });
    rooms.any(|(level, plan, i, room)| {
        let gives = |side| {
            let glass = choices.exterior.windows(level, side);
            matches!(glass, Windows::Auto | Windows::Some)
        };
        choices.interior.has_cases(level, i, room) && beside(plan, room).any(gives)
    })
}

/// The furniture of every room, arranged once around the glass, the stone and
/// the stairs of the house without any. Cases which have no place beside the
/// windows get one outside wall for themselves, unless the player wants the
/// most glass there. So does a full set which the player asked for. With
/// `models` as in `Caps`.
fn arrange(
    empty: &Built,
    plans: &[Plan],
    shafts: &[Shaft],
    choices: &mut Choices,
    site: Site,
    models: bool,
) -> Rooms {
    let around = |choices: &Choices, house: &Built| {
        let mut bare = Bare {
            stairs: shaft::taken(shafts, plans.len()),
            ..Bare::of(&house.shell.pieces, house.ceilings.clone())
        };
        if models {
            bare.grain = None;
        }
        Rooms::new(plans, choices.interior, &bare)
    };
    let mut rooms = around(choices, empty);
    for (level, plan) in plans.iter().enumerate() {
        for (i, room) in plan.rooms.iter().enumerate() {
            // Whoever asks for the full set wants all of it there.
            let full = choices.interior.room(level, i).furniture == Furniture::Full;
            let whole = |f: &Fitted| f.sets.first().is_some_and(|[_, all]| all.is_some());
            let fits = |r: &Rooms| r.of(level, i).is_some_and(|f| !full || whole(f));
            if fits(&rooms) || !choices.interior.has_cases(level, i, room) {
                continue;
            }
            for side in beside(plan, room) {
                let glass = choices.exterior.windows(level, side);
                if !matches!(glass, Windows::Auto | Windows::Some) {
                    continue;
                }
                let interior = choices.interior.closing(level, i, side);
                let other = Choices {
                    interior,
                    ..*choices
                };
                let Ok(house) = flat(plans, shafts, other, site) else {
                    continue;
                };
                let next = around(&other, &house);
                if fits(&next) {
                    (*choices, rooms) = (other, next);
                    break;
                }
            }
        }
    }
    rooms
}

/// A house with this floor on top, and what its shell puts into the rooms.
fn around(plan: &Plan, interior: Interior) -> Option<(Vec<Plan>, Bare)> {
    let mut doors = plan.doors.iter();
    let street = doors.any(|d| matches!(d.entrance, Entrance::Front(_)));
    let floors = vec![plan.clone(); if street { 1 } else { 2 }];
    let (plans, _) = garage_right(&floors).ok()?;
    let terms = Terms::counted(budget::order(&plans, 0), None);
    let choices = Choices {
        interior,
        ..Choices::default()
    };
    let empty = Built::raise(&plans, &[], choices, Site::SURVEY, terms).ok()?;
    let mut bare = Bare::of(&empty.shell.pieces, empty.ceilings);
    // Another floor may come on top, so take the lowest ceiling.
    bare.ceilings.clear();
    Some((plans, bare))
}

/// Pieces of furniture which a room of a drawn floor has place for. None if it
/// stands empty.
#[cfg_attr(not(test), allow(dead_code, reason = "for the advice of the desk"))]
pub(super) fn furniture(layout: &Layout, room: usize) -> Option<usize> {
    let (plans, bare) = around(&layout.plan().ok()?, Interior::default())?;
    let at = [plans.len() - 1, room];
    let mut interior = Choices::styled(layout.choice.style, Interior::default()).interior;
    interior.set_room(at[0], room, layout.rooms[room].choice);
    rooms::pieces(&plans, at, &interior, &bare)
}

/// Objects which the shell of these floors with its stairs leaves for
/// furniture, or why `resolve` refuses a house of them.
pub(super) fn spare(
    plans: &[Plan],
    choices: Choices,
    site: Site,
    caps: Caps,
) -> Result<usize, Bar> {
    let (plans, choices, _) = built(plans, choices).map_err(|_| Bar::Objects)?;
    let first = way_up(&plans, choices).map_err(|_| Bar::Stairs)?;
    let flat = flat(&plans, &first, choices, site).map_err(|_| Bar::Objects)?;
    let left = |shown| {
        let shafts = places(&flat, &plans, &first, choices, site, caps, shown).ok()?;
        // A wall which the house closes for cases has other pieces than glass.
        let mut choices = choices;
        if !choices.interior.surveyed && may_close(&plans, choices) {
            arrange(&flat, &plans, &shafts, &mut choices, site, caps.models);
        }
        let terms = Terms::counted(budget::order(&plans, slopes(choices, &shafts)), None);
        let house = Built::raise(&plans, &shafts, choices, site, terms).ok()?;
        let most = caps.most.objects;
        house.holds(caps).then(|| most - house.count(caps))
    };
    let left = left(true).or_else(|| left(false).filter(|_| !caps.models));
    left.ok_or(Bar::Objects)
}

/// One flight for every floor but the first, or why there is none.
fn way_up(plans: &[Plan], choices: Choices) -> Result<Vec<Shaft>, String> {
    #[cfg(test)]
    if choices.flat {
        return Ok(Vec::new());
    }
    shaft::find(plans, choices.stair, choices.make).map_err(|e| e.reason(plans))
}

/// Flights which are slopes until they get their steps. The other kind has
/// them from the start.
fn slopes(choices: Choices, shafts: &[Shaft]) -> usize {
    if choices.make == Make::Oak {
        shafts.len()
    } else {
        0
    }
}

/// The house without furniture and without its stairs.
fn flat(plans: &[Plan], first: &[Shaft], choices: Choices, site: Site) -> Result<Built, String> {
    let terms = Terms::counted(budget::order(plans, slopes(choices, first)), None);
    Built::raise(plans, &[], choices, site, terms)
}

/// Where the stairs go in this house, if they are not to stay in their first
/// places. As part of a model they take no objects, wherever they are. Of single
/// parts, `shown` is whether steps which the front door sees are worth a few.
fn places(
    flat: &Built,
    plans: &[Plan],
    first: &[Shaft],
    choices: Choices,
    site: Site,
    caps: Caps,
    shown: bool,
) -> Result<Vec<Shaft>, String> {
    let mut shafts = first.to_vec();
    if caps.models {
        climb::show(&flat.shell, plans, choices.stair, &mut shafts);
        return Ok(shafts);
    }
    let tight = choices.make != Make::Oak || {
        let terms = Terms::counted(budget::order(plans, slopes(choices, first)), None);
        let house = Built::raise(plans, first, choices, site, terms)?;
        !caps.most.fits(caps.pool, house.count(caps) + climb::STEPS)
    };
    if !shafts.is_empty() && tight {
        climb::thrift(&flat.shell, plans, choices.stair, shown, &mut shafts);
    }
    Ok(shafts)
}

/// The house with its stairs where they look best. No house is refused and no
/// room stays empty for the objects which that takes. Then they go where they
/// need the fewest.
pub(super) fn resolve(
    plans: &[Plan],
    choices: Choices,
    site: Site,
    caps: Caps,
) -> Result<House, String> {
    let mut house = finished(plans, choices, site, caps)?;
    builtin::fit(&mut house, caps);
    Ok(house)
}

/// All of it but its built-ins, which cost no object.
fn finished(plans: &[Plan], choices: Choices, site: Site, caps: Caps) -> Result<House, String> {
    if !caps.glazing {
        return Err("this version of the game cannot hide the walls behind the glass".into());
    }
    drive::check(plans, &site)?;
    let (plans, mut choices, mirrored) = built(plans, choices)?;
    // For a survey which shoots one house with every garden.
    let asked = super::super::switch("LARP_MANSION_GARDEN").and_then(|id| Garden::from_id(&id));
    choices.interior.garden = asked.or(choices.interior.garden);
    let first = way_up(&plans, choices)?;
    let flat = flat(&plans, &first, choices, site)?;
    let stand = Stand { site, mirrored };
    let shafts = places(&flat, &plans, &first, choices, site, caps, true)?;
    let mut own = choices;
    let rooms = styled(&flat, &plans, &shafts, &mut own, site, caps);
    let kept = RefCell::default();
    let filled = |caps| {
        fill(
            plans.clone(),
            &shafts,
            own,
            rooms.clone(),
            stand,
            caps,
            &kept,
        )
    };
    let house = filled(caps);
    // Rooms for which there are no objects, then the entrance hall.
    let bare = |h: &Result<House, String>| {
        h.as_ref().map_or((usize::MAX, true), |h| {
            let rooms = h.empty_rooms().into_iter().filter(|r| r.2 == FULL);
            (rooms.count(), h.empty_entrance().is_some())
        })
    };
    if caps.models {
        let mut house = house?;
        if !house.features.iter().any(|f| f.refused == Some(FULL)) {
            return Ok(house);
        }
        let most = caps.most.room(caps.pool).unwrap_or_default();
        let mut down = most.saturating_sub(house.objects(true));
        // Other lamps may find no place the second time.
        for _ in 0..3 {
            let more = filled(Caps { down, ..caps })?;
            match more.objects(true).checked_sub(most) {
                Some(over @ 1..) => down = down.saturating_sub(over),
                _ => {
                    house = more;
                    break;
                }
            }
        }
        return Ok(house);
    }
    let left = bare(&house);
    if left > (0, false) {
        let cheap = places(&flat, &plans, &first, choices, site, caps, false)?;
        if cheap != shafts {
            let other = decorate(&flat, plans.clone(), &cheap, choices, stand, caps);
            if bare(&other) < left {
                return other;
            }
        }
    }
    house
}

/// The house with these flights and its furniture.
fn decorate(
    empty: &Built,
    plans: Vec<Plan>,
    shafts: &[Shaft],
    mut choices: Choices,
    stand: Stand,
    caps: Caps,
) -> Result<House, String> {
    let rooms = styled(empty, &plans, shafts, &mut choices, stand.site, caps);
    fill(
        plans,
        shafts,
        choices,
        rooms,
        stand,
        caps,
        &RefCell::default(),
    )
}

/// The furniture of every room (`arrange`), if the house gets any of its own.
fn styled(
    empty: &Built,
    plans: &[Plan],
    shafts: &[Shaft],
    choices: &mut Choices,
    site: Site,
    caps: Caps,
) -> Option<Arc<Rooms>> {
    let own = !choices.interior.surveyed;
    own.then(|| Arc::new(arrange(empty, plans, shafts, choices, site, caps.models)))
}

/// Add the groups one by one, the most important first, and keep each one
/// which leaves the counted house within its limits. The builders replace
/// pieces of each other, so only a complete build gives the true count. `kept`
/// goes from one search to the next for the same plans, flights and choices.
fn fill(
    plans: Vec<Plan>,
    shafts: &[Shaft],
    choices: Choices,
    rooms: Option<Arc<Rooms>>,
    stand: Stand,
    caps: Caps,
    kept: &RefCell<Option<Kept>>,
) -> Result<House, String> {
    let Stand { site, mirrored } = stand;
    let raise = |plans: &[Plan],
                 without: &[Want],
                 rooms: &Option<Arc<Rooms>>,
                 kept: Option<&mut Option<Kept>>| {
        let terms = Terms::counted(without.to_vec(), rooms.clone());
        let shafts = &shafts[..shafts.len().min(plans.len() - 1)];
        Built::tried(plans, shafts, choices, site, terms, kept)
    };
    let mut wants = budget::order(&plans, slopes(choices, shafts));
    if let Some(rooms) = &rooms {
        wants = interior::order(wants, &plans, rooms);
        // The first oak flight comes before any room, or it would be a slope.
        if choices.make == Make::Oak {
            wants.sort_by_key(|w| *w != Want::Treads(0));
        }
    }
    let mut without = wants.clone();
    let build = |plans: &[Plan], without: &[Want]| {
        let mut kept = kept.borrow_mut();
        raise(plans, without, &rooms, caps.models.then_some(&mut *kept))
    };
    let mut now = build(&plans, &without)?;
    let mut held = now.count(caps);
    if !caps.holds(held) {
        return Err(too_large(&plans, caps, |p| {
            build(p, &without).map(|b| b.count(caps))
        }));
    }
    let mut features = vec![Feature {
        want: None,
        objects: held,
        lights: 0,
        refused: None,
    }];
    let mut crowded = false;
    for want in wants {
        // Once a room has no space the later ones wait too. Otherwise a
        // larger budget could trade one room for another. The entrance hall
        // counts as a room, and the last of the groups for it decides.
        let halls = rooms.as_ref().map_or(&[][..], |r| &r.halls);
        let core = match want {
            Want::Room(..) => rooms.is_some(),
            Want::Salon(0, n) => halls[n].is_main(),
            _ => false,
        };
        let last =
            !matches!(want, Want::Salon(_, n) if halls.get(n + 1).is_some_and(|h| h.instead));
        if core && crowded {
            features.push(Feature {
                want: Some(want),
                objects: 0,
                lights: 0,
                refused: Some(FULL),
            });
            continue;
        }
        // The larger group stands there.
        let other = |n: usize| Want::Salon(want.level(), n - 1);
        let less = |r: &Arc<Rooms>, n: usize| r.halls[n].instead && !without.contains(&other(n));
        if matches!((want, &rooms), (Want::Salon(_, n), Some(r)) if less(r, n)) {
            features.push(Feature {
                want: Some(want),
                objects: 0,
                lights: 0,
                refused: None,
            });
            continue;
        }
        without.retain(|w| *w != want);
        let next = build(&plans, &without)?;
        let count = next.count(caps);
        let objects = count.saturating_sub(held);
        // A set with a wall tank can need fewer objects than the stone behind
        // it. The house itself takes that much less then.
        features[0].objects -= held.saturating_sub(count);
        // The marble for a tub is not laid without the tub.
        let garden = choices.interior.garden;
        let bare = want == Want::Hall(budget::Group::Terrace)
            && garden.is_some_and(|g| !g.stands(&plans[0], &next.shell));
        let refused = if !caps.holds(count) {
            Some(FULL)
        } else if bare || next.shell.pieces == now.shell.pieces {
            // A larger set waits for the room to have any.
            let waits = matches!(want, Want::Step(l, i, _) if without.contains(&Want::Room(l, i)));
            Some(if waits { FULL } else { NO_PLACE })
        } else {
            None
        };
        features.push(Feature {
            want: Some(want),
            objects: if refused.is_none() { objects } else { 0 },
            lights: 0,
            refused,
        });
        crowded |= refused == Some(FULL) && core && last;
        if refused == Some(FULL) || bare {
            without.push(want);
        } else {
            (now, held) = (next, count);
        }
    }
    if caps.models {
        now = raise(&plans, &without, &rooms, None)?;
    }
    let mut lights = if let Some(rooms) = &rooms {
        let most = caps.most.lamps;
        let mut lights = interior::share_lights(&plans, &now.shell, rooms, most);
        // This may take a lamp of the hall, and then its fixture goes too.
        lights::stairs(&mut lights, &plans, &now.shell.climb.shafts, most);
        take_down(&mut now.shell, &lights, &plans, rooms, &mut features);
        hang(&mut now.shell);
        lights
    } else {
        let furnished = furnished(&plans, &now.shell);
        let mut lights = lights::share(&plans, &now.shell.tanks, &furnished);
        lights::stairs(&mut lights, &plans, &now.shell.climb.shafts, lights::LIMIT);
        lights.extend(lights::porch(&plans, lights.len()));
        lights
    };
    // For a survey which shoots one house in every mood.
    let asked = super::super::switch("LARP_MANSION_MOOD").and_then(|id| Mood::from_id(&id));
    lights::set_mood(&mut lights, asked.or(choices.interior.mood));
    for f in &mut features {
        if let Some(Want::Room(level, i)) = f.want {
            let floor = plans[level].rooms[i].floor;
            f.lights = lights.iter().filter(|l| l.within(level, floor)).count();
        }
    }
    let climb = &now.shell.climb;
    let hidden: Vec<Extra> = now.front.hidden_parts().collect();
    let hidden = [hidden, climb.hidden.clone()].concat();
    let sound = sound::look(
        &plans,
        &now.shell.pieces,
        &hidden,
        &climb.openings(),
        site.drop(),
        &standing(&now.shell, &plans),
        now.shell.drive.as_ref().map(|d| d.closed()),
    );
    if let Some(fault) = sound.fault() {
        return Err(format!("this drawing would not be finished: {fault}"));
    }
    let mut report = now.report();
    report.push(sound.line());
    if let Some(rooms) = &rooms {
        report.extend(interior::report(&plans, &now.shell, rooms));
        report.extend(interior::unseen(&plans, &now.shell, &lights));
    }
    let flat = |p: &Plan| p.roof.starts_with(&Roof::Flat.faces(p.house));
    if !plans.last().is_some_and(flat) {
        report.push("the drawing has a pitched roof, this house gets a flat one".into());
    }
    if mirrored {
        report.push("mirrored for the garage on the left, so left means right here".into());
    }
    let mut house = House {
        stand: Stand { site, mirrored },
        report,
        sound: Some(sound),
        front: Some(now.front),
        shell: now.shell,
        lights,
        features,
        plans,
    };
    for (level, room, why) in house.empty_rooms() {
        let (level, room) = (level + 1, room + 1);
        let line = format!("level {level} room {room}: stays empty, {why}");
        house.report.push(line);
    }
    if let Some(why) = house.empty_entrance() {
        house
            .report
            .push(format!("entrance hall: stays empty, {why}"));
    }
    for (level, room, small) in house.aquariums() {
        if let Some(why) = small {
            let (level, room) = (level + 1, room + 1);
            let line = format!("level {level} room {room}: the aquarium is on a table, {why}");
            house.report.push(line);
        }
    }
    Ok(house)
}

/// Leave out every fixture for which there is no lamp.
fn take_down(
    s: &mut Shell,
    lights: &[lights::Light],
    plans: &[Plan],
    rooms: &Rooms,
    features: &mut [Feature],
) {
    let all = s.furnishings.iter().flatten();
    let dark = all.filter(|p| interior::is_fixture(p.name) && !interior::is_lit(p, lights));
    let dark: Vec<furnish::Piece> = dark.copied().collect();
    for p in &dark {
        let mut own = plans[p.level].rooms.iter();
        let room = own.position(|r| p.within(r.floor));
        let mine = |want: Option<Want>| match (want, room) {
            (Some(Want::Room(l, i) | Want::Lamp(l, i) | Want::Step(l, i, _)), Some(r)) => {
                (l, i) == (p.level, r)
            }
            (Some(Want::Salon(_, n)), None) => rooms.halls[n].has(p),
            _ => false,
        };
        let mut from = features.iter_mut().rev();
        if let Some(f) = from.find(|f| f.objects > 0 && mine(f.want)) {
            f.objects -= 1;
        }
    }
    let kept = |q: &Extra| !dark.iter().any(|p| p.prop == *q);
    s.pieces.retain(kept);
    for group in &mut s.furnishings {
        group.retain(|p| kept(&p.prop));
    }
}

/// Move paintings and mirrors back onto their wall. They are arranged for the
/// lining of an outside wall, 0.15 m from the wall line, and the leaf of an
/// inside wall is only 5 to 9 cm thick.
fn hang(s: &mut Shell) {
    /// From the leaf to the back of a painting.
    const GAP: f32 = 0.01;
    let leaves = s.pieces.iter().filter(|p| p.role == Role::Finish);
    let leaves: Vec<_> = leaves.filter_map(facade::bounds).map(|b| b.1).collect();
    for piece in s.furnishings.iter_mut().flatten() {
        let Some([a, b]) = rooms::bounds(&piece.prop) else {
            continue;
        };
        let by = |i: usize| b[i] - a[i];
        let thin = usize::from(by(1) < by(0));
        // The cloths and leaves around a tank belong to it.
        if piece.prop.role == Role::Finish {
            continue;
        }
        // A table lamp is narrow both ways.
        if by(thin) > 0.2 || by(1 - thin) < 0.4 || by(2) < 0.5 {
            continue;
        }
        let behind = |[c, d]: &[[f32; 3]; 2]| {
            let over = [1 - thin, 2].into_iter().all(|i| {
                let mid = (a[i] + b[i]) * 0.5;
                c[i] < mid && mid < d[i]
            });
            // Thick boards are let into the wall.
            if a[thin] < d[thin] && c[thin] < b[thin] {
                return over.then_some(0.);
            }
            // The way to go, along the wall's own normal.
            let ways = [d[thin] - a[thin] + GAP, c[thin] - b[thin] - GAP];
            let way = ways
                .into_iter()
                .min_by(|p, q| p.abs().total_cmp(&q.abs()))?;
            (over && way.abs() < 0.16).then_some(way)
        };
        let way = leaves.iter().filter_map(behind);
        let Some(way) = way.min_by(|p, q| p.abs().total_cmp(&q.abs())) else {
            continue;
        };
        let old = piece.prop;
        piece.prop.at[thin] += way;
        for p in s.pieces.iter_mut().filter(|p| **p == old) {
            *p = piece.prop;
        }
    }
}

/// Name the first floor whose decks, walls and stairs no longer fit.
fn too_large(
    plans: &[Plan],
    caps: Caps,
    count: impl Fn(&[Plan]) -> Result<usize, String>,
) -> String {
    for n in 1..=plans.len() {
        let Ok(objects) = count(&plans[..n]) else {
            break;
        };
        let most = caps.most.objects;
        if objects > most {
            let what = if n > 1 {
                "the finished shell with its stairs"
            } else {
                "the finished shell"
            };
            return format!("floor {n}: {what} needs {objects} of {most}{OBJECTS}");
        }
    }
    format!(
        "insufficient script pool {:?} for the finished shell and its{OBJECTS}",
        caps.pool
    )
}

/// How `too_large` ends.
const OBJECTS: &str = " objects";

/// Whether `resolve` refused a house because the objects do not reach for its
/// shell with the stairs. Everything else about its drawing is right then.
pub(super) fn is_full(why: &str) -> bool {
    why.ends_with(OBJECTS)
}

/// Rooms with a complete set, by floor and index.
fn furnished(plans: &[Plan], shell: &Shell) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (level, plan) in plans.iter().enumerate() {
        for (i, room) in plan.rooms.iter().enumerate() {
            let found = shell.furnishings.iter().any(|set| {
                set.first()
                    .is_some_and(|p| p.level == level && p.within(room.floor))
            });
            if found {
                out.push((level, i));
            }
        }
    }
    out
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::super::Role;
    use super::super::super::mansionplan::{
        Design, Rect, RoomDoor, RoomKind,
        edit::{Edge, Layout},
        reef::Size,
    };
    use super::super::choice::FLOORS;
    use super::*;

    /// The drawing of the reviewed surveys, an empty ground floor below two rooms.
    pub fn control() -> Vec<Plan> {
        let design = Design::default();
        let mut l = Layout::blank(28, 18, design.garage);
        let ground = l.plan().unwrap();
        l.upstairs = true;
        let source = Layout::from_design(&design).unwrap();
        for (i, (kind, a, b, edge)) in [
            (RoomKind::Aquarium, [-14., 12.], [-6., 18.], Edge::Right),
            (RoomKind::Dining, [6., 12.], [14., 18.], Edge::Left),
        ]
        .into_iter()
        .enumerate()
        {
            let mut room = source.rooms[i];
            room.room.floor = Rect::between(a, b);
            room.room.spec.kind = kind;
            room.room.spec.door = RoomDoor::Double;
            room.door_edge = edge;
            room.offset_m = 0.;
            l.rooms.push(room);
        }
        vec![ground, l.plan().unwrap()]
    }

    pub const GAME: Caps = Caps {
        pool: Some((12, 400)),
        glazing: true,
        models: false,
        alone: false,
        down: 0,
        most: Most::USUAL,
    };

    /// The same with a model for each floor.
    pub const MODELS: Caps = Caps {
        models: true,
        ..GAME
    };

    /// The desk asks `spare` before it offers a floor or a garage. A lamp can
    /// move the box of a blind, and the ceiling then takes a few more blinds
    /// or a few less. What it takes less counts for the shell, so the house can
    /// have a little more left than the desk was told: the 16 x 10 m one 3.
    #[test]
    fn the_desk_and_the_builder_have_one_rule_for_floors() {
        // Single parts run out of objects before the highest house.
        let (most, why) = floors(GAME, FLOORS);
        assert!(most > 2 && most < FLOORS);
        for bar in [Bar::Objects, Bar::Stairs] {
            assert!(why.contains(&bar), "{bar:?} never came up");
        }
        // With models no size of house stops at the floors which are sold.
        let sold = super::super::super::architect::SOLD_FLOORS;
        let (most, why) = floors(MODELS, sold + 1);
        assert_eq!((most, why.contains(&Bar::Objects)), (sold + 1, false));
    }

    /// The most floors up to `highest`, and what stopped the others.
    fn floors(caps: Caps, highest: usize) -> (usize, Vec<Bar>) {
        use super::super::super::mansionplan::Attachment::{Attached, Detached};
        let choices = Choices::styled(None, Interior::default());
        let mut most = 0;
        let mut why = Vec::new();
        for (attachment, bays) in [(Attached, 0), (Attached, 2), (Detached, 2)] {
            for [w, d] in [[6, 6], [8, 14], [16, 10], [20, 16], [36, 24]] {
                let mut garage = Design::default().garage;
                (garage.attachment, garage.bays) = (attachment, bays);
                let mut l = Layout::blank(w, d, garage);
                let mut plans = vec![l.plan().unwrap()];
                l.upstairs = true;
                let upper = l.plan().unwrap();
                for floors in 1..=highest {
                    let built = resolve(&plans, choices, Site::SURVEY, caps);
                    let said = spare(&plans, choices, Site::SURVEY, caps);
                    let what = format!("{w} x {d} m, {bays} bays, {floors} floors: {said:?}");
                    assert_eq!(built.is_ok(), said.is_ok(), "{what}, {:?}", built.err());
                    match (said, built) {
                        (Ok(left), Ok(h)) => {
                            let more = h.spare().checked_sub(left);
                            assert!(more.is_some_and(|n| n < 6), "{what}, {}", h.spare());
                            most = most.max(floors);
                        }
                        (Err(bar), Err(e)) => {
                            assert!(e.starts_with("floor "), "{what}, {e}");
                            why.push(bar);
                        }
                        _ => unreachable!(),
                    }
                    if said.is_err() {
                        break;
                    }
                    plans.push(upper.clone());
                }
            }
        }
        println!("{most} floors at most");
        (most, why)
    }

    /// Where a flight is part of a model it costs nothing, so it goes where
    /// somebody in the front door sees its steps. The one of single parts goes
    /// there only if that takes few more objects.
    #[test]
    fn the_stairs_of_a_model_stand_where_they_look_best() {
        use super::super::property::{drawings, leaving};
        let wish = Choices::styled(None, Interior::default());
        let site = Site::SURVEY;
        let (mut seen, mut better, mut stay) = (0, 0, 0);
        for d in drawings().into_iter().filter(|d| d.plans.len() > 1) {
            let (plans, choices, _) = built(&d.plans, wish).unwrap();
            let Ok(first) = way_up(&plans, choices) else {
                continue;
            };
            let flat = flat(&plans, &first, choices, site).unwrap();
            let at = |caps| places(&flat, &plans, &first, choices, site, caps, true).unwrap();
            let [best, single] = [MODELS, GAME].map(at);
            let plain = |s: &[Shaft]| shaft::plain(&plans[0], s[0]);
            assert!(plain(&best) <= plain(&single), "seed {}", d.seed);
            assert!(plain(&best) <= plain(&first), "seed {}", d.seed);
            if plain(&first) == 0 {
                // The nearest place to the front hall is good enough.
                assert_eq!(best, first, "seed {}", d.seed);
                stay += 1;
            }
            seen += usize::from(plain(&best) == 0);
            better += usize::from(plain(&best) < plain(&single));
            // However few objects are free.
            for objects in [60, 120] {
                let models = true;
                let short = Caps {
                    models,
                    ..leaving(objects)
                };
                assert_eq!(at(short), best, "seed {}", d.seed);
            }
        }
        println!(
            "steps in sight {seen}, better than single parts {better}, in the first place {stay}"
        );
        assert!(seen > 5 && stay > 0);
    }

    /// What one trial build keeps for the next changes none of them, also after
    /// a group went out again.
    #[test]
    fn a_trial_house_is_the_one_which_a_whole_build_gives() {
        let [mut seen, mut raised] = [0; 2];
        for (seed, layouts) in super::super::generated().into_iter().step_by(2) {
            let plans: Vec<_> = layouts.iter().map(|l| l.plan().unwrap()).collect();
            let choices = super::super::preview::choices(&layouts);
            let (plans, mut choices, _) = built(&plans, choices).unwrap();
            let Ok(first) = way_up(&plans, choices) else {
                continue;
            };
            let site = Site::SURVEY;
            // The builder refuses some of these drawings.
            let Ok(empty) = flat(&plans, &first, choices, site) else {
                continue;
            };
            let shafts = places(&empty, &plans, &first, choices, site, MODELS, true).unwrap();
            let rooms = styled(&empty, &plans, &shafts, &mut choices, site, MODELS);
            let mut wants = budget::order(&plans, slopes(choices, &shafts));
            if let Some(rooms) = &rooms {
                wants = interior::order(wants, &plans, rooms);
            }
            let (mut kept, mut without) = (None, wants.clone());
            for (n, want) in wants.into_iter().enumerate() {
                without.retain(|w| *w != want);
                let terms = || Terms::counted(without.clone(), rooms.clone());
                let new = Built::tried(&plans, &shafts, choices, site, terms(), Some(&mut kept));
                if n % 2 == 0 {
                    let old = Built::raise(&plans, &shafts, choices, site, terms());
                    let (new, old) = (new.unwrap(), old.unwrap());
                    let what = format!("seed {seed}, {want:?}");
                    assert_eq!(new.shell.pieces, old.shell.pieces, "{what}");
                    assert_eq!(new.count(MODELS), old.count(MODELS), "{what}");
                    let rest = |b: &Built| b.shell.fabric.rest(&b.shell).collect::<Vec<_>>();
                    assert_eq!(rest(&new), rest(&old), "{what}");
                    let sums = |b: &Built| (b.shell.slabs, b.shell.finishes, b.lounge, b.halls);
                    assert_eq!(sums(&new), sums(&old), "{what}");
                    seen += 1;
                }
                if n % 5 == 3 {
                    without.push(want);
                }
            }
            raised += kept.unwrap().flights.len();
        }
        assert!(seen > 200 && raised > 5, "{seen} houses, {raised} flights");
    }

    /// The same drawing with a model for each floor and of single parts, as
    /// whoever plays gets it.
    #[test]
    fn a_house_of_models_is_counted_as_it_is_made() {
        let choices = Choices::styled(None, Interior::default());
        let mut l = Layout::blank(28, 18, Design::default().garage);
        let mut plans = vec![l.plan().unwrap()];
        l.upstairs = true;
        plans.resize(5, l.plan().unwrap());
        let of = |n: usize, caps| resolve(&plans[..n], choices, Site::SURVEY, caps);
        let [single, models] = [GAME, MODELS].map(|c| of(2, c).unwrap());
        assert_eq!(single.objects(false), single.shell.pieces.len());
        let beside = models.shell.fabric.rest(&models.shell).count();
        assert_eq!(models.objects(true), beside + 2);
        // Two decks alone are 12 objects each, and the walls many more.
        assert!(models.spare() > single.spare() + 50);
        // Five floors are too many as single parts, and nobody asks for that.
        let e = of(5, GAME).err().unwrap();
        assert!(e.contains("of 240 objects") && is_full(&e), "{e}");
        let tall = of(5, MODELS).unwrap();
        assert!(tall.objects(true) <= MAX_CLOSED && tall.shell.pieces.len() > MAX_CLOSED);
        assert_eq!(tall.shell.climb.ends(&tall.stand).len(), 4);
        // Without places in the table of the game there is none of them.
        let pool = Some((250, 400));
        let e = of(5, Caps { pool, ..MODELS }).err().unwrap();
        assert!(
            e.starts_with("insufficient script pool") && is_full(&e),
            "{e}"
        );
    }

    #[test]
    fn models_alone_takes_all_three_words() {
        use super::super::models;
        let words = [
            ("PANDAMART_MODELS_ALONE", "1"),
            ("LARP_TEST_DND", "1"),
            ("PANDAMART_ONE_MODEL", "house"),
        ];
        let set = |words: &[(&str, &str)], name: &str| {
            let word = words.iter().find(|w| w.0 == name);
            word.map(|w| w.1.to_owned())
        };
        assert!(models::alone(|name| set(&words, name)));
        for i in 0..words.len() {
            for other in [None, Some(""), Some("0"), Some("on")] {
                let mut some = words.to_vec();
                match other {
                    Some(word) => some[i].1 = word,
                    None => drop(some.remove(i)),
                }
                assert!(!models::alone(|name| set(&some, name)), "{some:?}");
            }
        }
    }

    /// A bought house and a test with single parts keep the usual limits,
    /// whatever the two words say.
    #[test]
    fn only_a_test_of_models_alone_may_ask_for_more() {
        use super::super::super::RESERVE_FOR_GAME;
        let words = |objects: &'static str, lamps: &'static str, alone: bool| {
            Most::asked(move |name| {
                let word = match name {
                    "PANDAMART_MODELS_ALONE" => alone.then_some("1")?,
                    "LARP_TEST_DND" => "1",
                    "PANDAMART_ONE_MODEL" => "house",
                    "PANDAMART_HOUSE_OBJECTS" => objects,
                    "PANDAMART_HOUSE_LAMPS" => lamps,
                    _ => return None,
                };
                Some(word.to_owned())
            })
        };
        assert_eq!(words("320", "72", false), Most::USUAL);
        for nothing in ["", "many", "-5", "0"] {
            assert_eq!(words(nothing, nothing, true), Most::USUAL);
        }
        let of = |objects, lamps| Most { objects, lamps };
        assert_eq!(words("320", "72", true), of(320, 72));
        assert_eq!(words("9999", "9999", true), of(320, 72));
        assert_eq!(words("280", "40", true), of(280, 40));
        assert_eq!(Most::USUAL.reserve(), RESERVE_FOR_GAME);
        // The largest one beside what stood at the start of the last run.
        let most = of(320, 72);
        assert_eq!(most.reserve(), 40);
        let pool = |used: i32| Some((used, 400));
        assert!(most.fits(pool(12), 320) && most.fits(pool(40), 320));
        assert!(!most.fits(pool(41), 320) && !most.fits(pool(12), 321));
        for used in [0, 12, 40, 41, 80] {
            for n in [0, 100, 200, 239, 240, 241, 320] {
                let usual = super::super::fits_closed(pool(used), n);
                assert_eq!(Most::USUAL.fits(pool(used), n), usual, "{used} {n}");
            }
        }
    }

    /// Steps which the front door sees may take more objects. At no number of
    /// them does a room go without its furniture for that.
    #[test]
    fn no_room_pays_for_the_looks_of_the_stairs() {
        use super::super::property::{drawings, leaving};
        let (wish, site) = (Choices::styled(None, Interior::default()), Site::SURVEY);
        let mut moved = 0;
        let drawn = drawings().into_iter().filter(|d| d.plans.len() > 1);
        for d in drawn.step_by(3) {
            let (plans, choices, mirrored) = built(&d.plans, wish).unwrap();
            let stand = Stand { site, mirrored };
            let Ok(first) = way_up(&plans, choices) else {
                continue;
            };
            let flat = flat(&plans, &first, choices, site).unwrap();
            let [seen, cheap] = [true, false]
                .map(|shown| places(&flat, &plans, &first, choices, site, GAME, shown).unwrap());
            if seen == cheap {
                continue;
            }
            let put = |s: &[Shaft], objects: i32| {
                decorate(&flat, plans.clone(), s, choices, stand, leaving(objects)).ok()
            };
            // With just enough for the last room beside the cheaper stairs, or
            // one more for a fixture which is taken down later, the others
            // take its furniture away.
            let most = MAX_CLOSED as i32;
            let h = put(&cheap, most).unwrap();
            let stands = |f: &Feature| matches!(f.want, Some(Want::Room(..))) && f.objects > 0;
            // A room without its set still has its lamp.
            let sets = |h: House| h.features.iter().filter(|f| stands(f)).count();
            let last = h.features.iter().rposition(stands);
            let need = last.map(|n| h.features[..=n].iter().map(|f| f.objects as i32).sum());
            let need: i32 = need.unwrap_or(most);
            for objects in [need, need + 1, 180, 210, most] {
                let caps = leaving(objects);
                let on = |s: &[Shaft]| put(s, objects).map(sets);
                let chosen = resolve(&d.plans, wish, site, caps).ok().map(sets);
                assert!(chosen >= on(&cheap), "seed {} with {objects}", d.seed);
                moved += usize::from(chosen > on(&seen));
            }
        }
        assert!(moved > 0);
    }

    #[test]
    fn a_survey_can_lay_pale_floors() {
        use super::super::sheet::{BLIND, PALE};
        let plans = control();
        let built = |pale_floor| {
            let mut choices = Choices::surveyed();
            choices.exterior.pale_floor = pale_floor;
            resolve(&plans, choices, Site::SURVEY, GAME).unwrap()
        };
        let count = |h: &House, of: &dyn Fn(&Extra) -> bool| {
            let pieces = h.shell.pieces.iter();
            pieces.filter(|p| of(p)).count()
        };
        let [usual, pale] = [false, true].map(built);
        // A blind is 5.36 x 2.6 m. As long as the house inside its glass,
        // 27.6 m, it is 13.4 m wide, so two cover the 17.6 m between the
        // glass on each floor.
        let blind = |p: &Extra| p.model == mm3(BLIND);
        assert_eq!([&usual, &pale].map(|h| count(h, &blind)), [2 * 2; 2]);
        // Marble looking up from one of the two floors of the house.
        let marble = |p: &Extra| {
            let deep = |[a, b]: [[f32; 3]; 2]| b[2] < 5. && b[2] - a[2] < 0.6 && b[1] - a[1] > 18.;
            p.model == mm3(PALE) && facade::bounds(p).is_some_and(|b| deep(b.1))
        };
        assert_eq!([&usual, &pale].map(|h| count(h, &marble)), [2 * 4, 0]);
    }

    /// The control house by hand, from its 28 x 18 m floors and its three
    /// attached garage bays, 12 x 11 m. A leaf is 2.95 x 1.517 m and a deck
    /// panel 6 x 3.6 m, both only scaled as a whole.
    #[test]
    fn the_control_house_has_the_decks_and_plates_its_measurements_ask_for() {
        let plans = control();
        let h = resolve(&plans, Choices::surveyed(), Site::SURVEY, GAME).unwrap();
        // The terraces make a floor 21.6 m deep. A leaf as long as that is
        // 8.7 m wide, so four on each of two floors. On the roof a leaf as
        // long as the house is 11.4 m deep, so two. Across the garage, 11.4 x
        // 9.8 m, a leaf is 3.9 m wide, so three on its roof.
        //
        // A sheet of plaster is 2.44 x 1.22 m. As long as the house it is
        // 14.5 m deep and 0.21 m thick, so two make the edge of a floor. A
        // ceiling is 0.16 m thick, and both together make the white edge of
        // the upper floor, with the ceiling at 3.63 m. A ceiling is at most
        // 9.2 times its size. As deep as the house with its terraces a sheet
        // is 10.9 m wide then, so three on each of two. In the garage, 12.5 x
        // 12.1 m with its overhang, one as long as that is 6.2 m wide, so two,
        // and as many on its floor.
        //
        // A blind is 5.36 x 2.6 m. Between the glass, 27.6 x 17.6 m, one as
        // long as that is 13.4 m wide, so two on each of two floors.
        let flat = |p: &&Extra| {
            let Some((_, [a, b])) = facade::bounds(p) else {
                return false;
            };
            p.role == Role::Finish && b[2] - a[2] < 0.6 && b[0] - a[0] > 3.5 && b[1] - a[1] > 9.
        };
        assert_eq!(
            h.shell.pieces.iter().filter(flat).count(),
            (2 * 4 + 2 + 3) + (2 * 2 + 2 * 3 + 2 * 2) + 2 * 2
        );
        assert_eq!(h.lights.len(), 24);
        // Nothing of the reviewed rooms and halls was left out for want of
        // objects. The larger aquarium never fitted this room.
        for f in &h.features {
            let larger = matches!(f.want, Some(Want::Tank(_, _, Size::Full)));
            assert_eq!(f.refused.is_some(), larger, "{:?}", f.want);
        }
    }
}
