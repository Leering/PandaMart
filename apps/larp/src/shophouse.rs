//! The player's own house: the drawing saved at the design office at full size
//! on a building plot. A preview is free. A bought one is in the save of the
//! mod (shophousedeed.rs) and stands while the player is near.
//!
//! shophousestate.rs decides what happens and this file carries it out. It
//! keeps still while a test switch has the house of shopmansiontrial.rs.
use super::architect;
use super::mansiontrial::{EMPTY_STREET, Ready, Size, Trial, files, models::{Fail, Passes, Title}, ready};
use super::plots::{PLOTS, Plot, Point, Stance, flat};
use super::{Prop, building, call, place, script_pool, site_made, vehicles_near};
use crate::modaddr::{Addr, vise};
use crate::shopconfig::{K, get, int, money};
use crate::shopmoney::{self, Ask};
use crate::shopprompt::{self, Source};
use larp_hle::settings::shop::{plotsale, slip};
use std::sync::Arc;
use std::thread::JoinHandle;

#[path = "shophousedeed.rs"]
mod deed;
#[path = "shophousestate.rs"]
pub(crate) mod state;
#[cfg(test)]
#[path = "shophouse_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "shophouse_plot_tests.rs"]
mod plot_tests;
#[cfg(test)]
#[path = "shophouse_model_tests.rs"]
mod model_tests;

use state::{Deed, Design, Due, Footing, Home, OFFER, Raise, SHOWN, Seen, What, Work, World};
pub(crate) use deed::{note_saved, restore, save_lines};

// All of them are in use elsewhere in the mod with these cells.
const INVENTORY_ID_FROM_PED: Addr = vise::INVENTORY::_INVENTORY_GET_INVENTORY_ID_FROM_PED;
const CUTSCENE: Addr = vise::ANIMSCENE::_IS_CUTSCENE_PLAYING;
const GET_WANTED: Addr = vise::PLAYER::GET_PLAYER_WANTED_LEVEL;
const IN_ANY_VEHICLE: Addr = vise::PED::IS_PED_IN_ANY_VEHICLE;
const SET_ENTITY_COORDS: Addr = vise::ENTITY::SET_ENTITY_COORDS;
const REQUEST_COLLISION: Addr = vise::STREAMING::REQUEST_COLLISION_AT_COORD;

type Answer = Result<(Arc<Design>, Ready), No>;
type Lines = Vec<String>;

/// Why a drawing has no plan.
#[derive(Debug)]
enum No {
    /// For the player to read.
    Said(String),
    /// A floor cannot be a model now.
    Model(Fail),
    /// It is too large for single parts, and it gets no models.
    Large,
}

impl From<String> for No {
    fn from(why: String) -> Self {
        Self::Said(why)
    }
}

impl From<&str> for No {
    fn from(why: &str) -> Self {
        Self::Said(why.into())
    }
}

/// What the floors of a house are made of.
#[derive(Clone)]
enum Of {
    /// The floors have no built-in furniture if the second is true.
    Models(Arc<dyn Title>, bool),
    /// Single parts, in a session without a maker of models.
    Parts,
    /// Single parts in place of the models, which failed for this house.
    ForNow,
}

/// The tries to give one house its models.
#[derive(Default)]
struct Tries {
    failed: usize,
    /// There is no other one before this time.
    next: u64,
    /// Why there is no other one at all.
    over: Option<String>,
}

/// After the first try that failed, and after the second (ms). The third is the
/// last one.
const PAUSES: [u64; 2] = [5_000, 15_000];

/// A house on its way from a drawing to one that can be asked for.
struct Job {
    what: What,
    tight: bool,
    step: Step,
}

enum Step {
    Plan(JoinHandle<Answer>),
    /// The title loads its models.
    Load(Arc<Design>, Box<Ready>),
}

/// Everything of the player's house that lives as long as the game.
#[derive(Default)]
pub(super) struct Own {
    home: Home,
    trial: Trial,
    job: Option<Job>,
    /// Planned, known to the title and not made yet.
    ready: Option<(Arc<Design>, Ready)>,
    /// The lines of the desk, and the drawing in them.
    drawing: (Lines, Option<Arc<Lines>>),
    /// Whether the place shows a line of ours.
    line: bool,
    /// Since when the game shows an objective.
    mission: Option<u64>,
    /// Whether that kept a house away at the last look.
    waits: bool,
    /// When the last objects of a house were still going.
    left: Option<u64>,
    /// What makes the floors of a house one model each.
    title: files::Found,
    /// All waits for the models count the passes. `time` is that of this one.
    passes: Passes,
    time: u64,
    /// When it could work last, or since when it is asked, and whether it can.
    asked: Option<u64>,
    works: bool,
    /// Why it cannot. A house that is planned now has lost a try.
    fault: Option<Fail>,
    tries: Tries,
    /// The floors stand without the guard, and the log says so.
    unguarded: bool,
}

/// The maker of models needs materials from stock models, which the title
/// loads within a second or two.
const MATERIALS: u64 = 10_000;

/// The game counts deleted objects for a moment longer. All 142 of a house were
/// still counted 0.3 ms after the call, and 225 new ones fitted 0.5 s after it
/// (run homescout-20261222-102133-309).
const LETS_GO: u64 = 1_000;

fn still_counted(left: Option<u64>, now: u64) -> bool {
    left.is_some_and(|t| now < t + LETS_GO)
}

/// An objective counts after this long. One of our own lines looks like one
/// for the moment in which the game still draws it after it was changed.
const MISSION: u64 = 2_000;

fn lasts(since: &mut Option<u64>, shows: bool, now: u64) -> bool {
    *since = shows.then(|| since.unwrap_or(now));
    since.is_some_and(|t| now >= t + MISSION)
}

/// The drawing at its place, or what the player can do about it. Reading the
/// ground and trying every place takes up to a second, so this has a thread of
/// its own.
///
/// Only a bought house and one whose models failed can be too large for single
/// parts. A preview of nothing else says what to change in the drawing.
fn planned(what: &What, pool: (i32, u32), of: &Of) -> Answer {
    let (id, lines, was) = match what {
        What::Preview(id, lines) => (*id, lines, None),
        What::Change(d, lines) => (d.plot.as_str(), lines, None),
        What::Owned(d) => (d.plot.as_str(), &d.drawing, Some(&**d)),
    };
    let plot = PLOTS.iter().find(|p| p.id == id).ok_or("This plot is not for sale.")?;
    let layouts = architect::layouts(lines).ok_or("Save the drawing again at the design office.")?;
    if was.is_none() && layouts.len() > architect::SOLD_FLOORS {
        return Err(format!("{} Remove floors at the design office.", architect::NOT_SOLD).into());
    }
    let built = was.map(|d| Stance::known(d.door, d.yaw, d.ground, d.street, d.arrive));
    let plan = |models| ready(plot, &layouts, built.as_ref(), pool, models).map_err(String::from);
    let (ready, without) = match of {
        Of::Models(title, bare) => {
            let mut ready = plan(true)?;
            ready.write_floors(&**title, *bare).map_err(No::Model)?;
            let without = ready.without.clone();
            (ready, without)
        }
        Of::Parts => match plan(false) {
            Ok(ready) => {
                let without = ready.without.clone();
                (ready, without)
            }
            Err(_) if was.is_some() && plan(true).is_ok() => return Err(No::Large),
            Err(why) => return Err(why.into()),
        },
        // The home it is with its models is the one that can be bought.
        Of::ForNow => {
            let without = plan(true)?.without;
            (plan(false).map_err(|_| No::Large)?, without)
        }
    };
    let deed = match what {
        What::Owned(d) => d.clone(),
        What::Preview(..) | What::Change(..) => {
            let s = ready.stance();
            let paid = if let What::Change(old, _) = what { old.price } else { 0 };
            Arc::new(Deed {
                plot: plot.id.to_owned(),
                price: price(plot, &ready.size).max(paid),
                door: s.door,
                yaw: s.yaw,
                ground: s.ground,
                street: s.street,
                arrive: s.arrive,
                drawing: lines.clone(),
            })
        }
    };
    let (near, far) = ready.ground;
    let ground = Footing { near, far, top: ready.top };
    let less = ready.without != without;
    Ok((Arc::new(Design { plot: plot.id, way: plot.way, deed, without, less, ground }), ready))
}

/// Dollars for a house and its plot, by the numbers of pandamart.ini. The
/// building is rounded up to a thousand.
fn price(plot: &Plot, size: &Size) -> u32 {
    let share = |k: K| get(k) / 100.;
    let metre = f64::from(money(K::HOUSE_METRE));
    let style = if size.marble { share(K::HOUSE_MARBLE) } else { 0. };
    let metres = f64::from(size.house) * (1. + style)
        + f64::from(size.small) * share(K::HOUSE_SMALL_SET)
        + f64::from(size.full) * share(K::HOUSE_FULL_SET);
    // To the dollar first, or 295 thousand and a rounding error are 296.
    let building = ((metres * metre).round() / 1000.).ceil() * 1000.;
    let whole = building as i64 + architect::floor_fees(size.floors) + i64::from(money(plot.price));
    whole.clamp(0, 1_000_000_000) as u32
}

/// The nearest plot, and the middle of its ground.
fn nearest(at: Point) -> Option<(&'static Plot, Point)> {
    let away = |p: &(&Plot, Point)| flat([p.1[0], p.1[1]], [at[0], at[1]]);
    PLOTS.iter().map(|p| (p, p.middle())).min_by(|a, b| away(a).total_cmp(&away(b)))
}

/// A place of ours on the map.
#[derive(PartialEq, Debug)]
pub(crate) struct Pin {
    pub at: Point,
    pub name: String,
    pub owned: bool,
}

/// The bought home, or else every plot as soon as there is a drawing for one.
pub(crate) fn pins() -> Vec<Pin> {
    let (home, unread) = deed::with(|r| (r.home.clone(), !r.kept.is_empty()));
    pins_of(home.as_deref(), !unread && !architect::drawn_lines().is_empty())
}

/// What to do with a drawing, for the player who leaves the desk.
pub(super) fn hint() -> Option<String> {
    let layouts = architect::layouts(&architect::drawn_lines());
    let next = if layouts.is_some_and(|l| l.len() > architect::SOLD_FLOORS) {
        architect::NOT_SOLD
    } else {
        next_step()?
    };
    Some(format!("Drawing saved. {next}"))
}

fn next_step() -> Option<&'static str> {
    let Some(home) = deed::with(|r| r.home.clone()) else {
        let plots = pins().iter().any(|p| !p.owned);
        return plots.then_some("Go to a building plot on the map to see it at full size.");
    };
    let drawn = normal(&architect::drawn_lines())?;
    (drawn != *home.drawing).then_some("Go to your home on the map to preview the changes.")
}

/// The lines of the desk also say which floor lay on it last, so they are
/// written anew from the floors alone. None when they are no drawing.
fn normal(lines: &[String]) -> Option<Lines> {
    architect::layouts(lines).map(|l| architect::lines_of(&l))
}

/// The most of them at a time.
pub(crate) fn most_pins() -> usize {
    PLOTS.len()
}

fn pins_of(home: Option<&Deed>, drawn: bool) -> Vec<Pin> {
    let pin = |p: &Plot| match home {
        Some(d) => (d.plot == p.id).then(|| Pin { at: d.door, name: format!("{} Home", p.name), owned: true }),
        None => drawn.then(|| Pin { at: p.middle(), name: format!("{} building plot", p.name), owned: false }),
    };
    PLOTS.iter().filter_map(pin).collect()
}

/// The plot of the owned house, which a new drawing changes.
pub(super) fn plot_id() -> Option<&'static str> {
    let d = deed::with(|r| r.home.clone())?;
    PLOTS.iter().find(|p| p.id == d.plot).map(|p| p.id)
}

impl Own {
    /// A test house has the builder to itself. There is no `Own` beside it,
    /// and nothing else here can take money or write a house down.
    pub(super) fn beside(test: bool) -> Option<Self> {
        (!test).then(Self::default)
    }

    fn title(&mut self) -> Option<Arc<dyn Title>> {
        files::found(&mut self.title)
    }

    /// What the next house is made of. A comparison may want it of single parts.
    fn next(&mut self) -> Of {
        match self.title().filter(|_| self.trial.models_next()) {
            None => Of::Parts,
            Some(_) if self.tries.over.is_some() => Of::ForNow,
            // Without built-ins a floor has a tenth of the data or less, and a home
            // without them is better than none.
            Some(title) => Of::Models(title, self.tries.failed >= PAUSES.len()),
        }
    }

    /// A visit or a preview begins, and its house has all the tries.
    fn begin(&mut self, asked: bool) {
        (self.tries, self.job, self.ready) = (Tries::default(), None, None);
        if let Some(title) = self.title().filter(|_| asked) {
            title.dare();
        }
    }

    /// A try is over and the house has no models. One that failed for good, as
    /// for a fault in the drawing, is the last.
    fn failed(&mut self, why: &Fail) {
        self.asked = None;
        let (time, tries) = (self.time, &mut self.tries);
        tries.failed += 1;
        let pause = PAUSES.get(tries.failed - 1).filter(|_| matches!(why, Fail::Once(_)));
        let next = match pause {
            Some(ms) if tries.failed == PAUSES.len() => {
                format!("the last one is in {} s and leaves the built-in furniture out", ms / 1_000)
            }
            Some(ms) => format!("the next one is in {} s", ms / 1_000),
            None => "there is no other one".into(),
        };
        tracing::warn!("house: try {} FAILED: {why}; {next}", tries.failed);
        match pause {
            Some(ms) => tries.next = time + ms,
            None => tries.over = Some(why.to_string()),
        }
    }

    /// What the player reads about a house that is too large for single parts.
    fn large(&self, what: &What) -> &'static str {
        match what {
            What::Preview(..) | What::Change(..) => "The preview could not be built. Hold Y to try again.",
            What::Owned(_) if self.tries.over.is_some() => state::NOT_BUILT,
            What::Owned(_) if int(K::HOUSE_FLOORS) == 0 => state::TOO_LARGE,
            What::Owned(_) => state::UPDATE,
        }
    }

    /// Asks the maker of models whether it can work. Once a pass before the
    /// step of the home, as long as the player is near a plot or a house of
    /// ours stands: it watches the title in there and keeps the stock models
    /// loaded. It takes ten seconds before the title gets its first file, so it
    /// begins before the player asks for a house.
    ///
    /// Not while a save loads (`loaded` is false). The title gives its models
    /// up then, and may take longer than `MATERIALS` to have them again.
    fn prepare(&mut self, close: bool, loaded: bool, now: u64) {
        let now = self.passes.on(now);
        self.time = now;
        (self.works, self.fault) = (false, None);
        if !close || !loaded {
            self.asked = None;
            return;
        }
        let Some(title) = self.title() else { return };
        let since = *self.asked.get_or_insert(now);
        match title.ready() {
            Ok(true) => (self.asked, self.works) = (Some(now), true),
            Ok(false) if now < since + MATERIALS => {}
            Ok(false) => self.fault = Some("the materials of the models did not load".into()),
            Err(why) => self.fault = Some(why),
        }
    }

    /// The house for a drawing, once it can be asked for: after the title has
    /// loaded its models. Until then nothing of it stands, and an owned house
    /// that is to be changed stands on. So there is never a hole in a house and
    /// never one house inside another. The title takes a file as soon as nobody
    /// has registered another for 10 s, which is at once but for the first one.
    /// Between two tries it does not answer either.
    fn plan(&mut self, what: &What, tight: bool, pool: impl FnOnce() -> Option<(i32, u32)>) -> Option<Result<Arc<Design>, String>> {
        const FAULT: &str = "This drawing cannot be built here.";
        let of = self.next();
        if !self.job.as_ref().is_some_and(|j| j.what == *what && j.tight == tight) {
            if let Of::Models(..) = of {
                if self.time < self.tries.next {
                    return None;
                }
                if let Some(why) = self.fault.take() {
                    self.failed(&why);
                    return None;
                }
                if !self.works {
                    return None;
                }
            }
            let Some(pool) = pool() else { return Some(Err(FAULT.into())) };
            let (job, of) = (what.clone(), of.clone());
            let thread = std::thread::Builder::new().name("house plan".into());
            match thread.spawn(move || planned(&job, pool, &of)) {
                Ok(t) => self.job = Some(Job { what: what.clone(), tight, step: Step::Plan(t) }),
                Err(e) => {
                    tracing::warn!("house: no thread for the plan: {e}");
                    return Some(Err(FAULT.into()));
                }
            }
        }
        let job = self.job.take_if(|j| !matches!(&j.step, Step::Plan(t) if !t.is_finished()))?;
        let (design, mut ready) = match job.step {
            Step::Load(design, ready) => (design, ready),
            Step::Plan(thread) => match thread.join() {
                Ok(Ok((design, ready))) => (design, Box::new(ready)),
                Ok(Err(No::Said(why))) => return Some(Err(why)),
                // No house at all, also where single parts would do. The player
                // decides about the next try.
                Ok(Err(No::Model(Fail::Crashed))) => {
                    tracing::warn!("house: not built, {}", Fail::Crashed);
                    return Some(Err(state::CLOSED.into()));
                }
                Ok(Err(No::Model(why))) => {
                    self.failed(&why);
                    return None;
                }
                Ok(Err(No::Large)) => {
                    tracing::warn!("house: not built, it is too large for single parts");
                    return Some(Err(if tight { state::FULL } else { self.large(what) }.into()));
                }
                Err(_) => {
                    tracing::warn!("house: the plan ended with a fault");
                    return Some(Err(FAULT.into()));
                }
            },
        };
        let title = if let Of::Models(title, _) = &of { Some(&**title) } else { None };
        match ready.known(title, self.time) {
            None => {
                self.job = Some(Job { step: Step::Load(design, ready), ..job });
                return None;
            }
            // Without a job the next pass plans it anew.
            Some(Err(why)) => {
                self.failed(&why);
                return None;
            }
            Some(Ok(())) => {}
        }
        if let (Of::ForNow, Some(why)) = (&of, &self.tries.over) {
            tracing::warn!("house: {why}, so it is built of single parts");
        }
        let d = &design.deed;
        tracing::info!(
            "house: planned at {:?} heading {:.0}, {} m2 for {}, without {:?}",
            d.door, d.yaw, ready.size.house, d.price, design.without
        );
        self.ready = Some((design.clone(), *ready));
        Some(Ok(design))
    }

    /// Has the objects of the planned house made, if the table of the game has
    /// room for them.
    fn raise(&mut self, design: &Arc<Design>, pool: Option<(i32, u32)>, trusted: bool, now: u64) -> Raise {
        let Some((_, ready)) = self.ready.take_if(|r| Arc::ptr_eq(&r.0, design)) else { return Raise::Full };
        // It can have waited for a long time, as for the end of a mission.
        if ready.of_models() {
            let Some(title) = self.title() else { return Raise::Again };
            if let Err(why) = title.pass(Some(false), true, now) {
                self.failed(&why);
                return Raise::Again;
            }
        }
        if self.trial.raise(pool, ready, SHOWN + 20., trusted, now) { Raise::Started } else { Raise::Full }
    }

    /// Once a pass, after the step of the home, also without a house.
    fn watch(&mut self, loaded: bool, props: &[Prop], now: u64) {
        let Some(title) = self.title.clone().flatten() else { return };
        let stand = self.trial.floors_stand(props, now);
        let no = title.pass(stand, loaded, now).err();
        // The house stands or is being made. It stays.
        if let Some(why) = no.as_ref().filter(|_| !self.unguarded) {
            tracing::warn!("house: its floors have no guard: {why}");
        }
        self.unguarded = no.is_some();
    }

    fn work(&mut self, props: &[Prop], now: u64) -> Work {
        let work = self.trial.progress(props, now);
        // The house may stay for some more passes, until a payment is over.
        if work == Work::Again
            && let Some((why, models)) = self.trial.fault()
        {
            if let Some(title) = self.title() {
                models.into_iter().for_each(|m| title.spoiled(m));
            }
            self.failed(&why.into());
        }
        work
    }

    /// The saved drawing of the desk. It is read only when its lines changed.
    fn drawing(&mut self) -> Option<Arc<Lines>> {
        let lines = architect::drawn_lines();
        if lines != self.drawing.0 {
            let drawn = normal(&lines).map(Arc::new);
            self.drawing = (lines, drawn);
        }
        self.drawing.1.clone()
    }

    /// Once a pass.
    ///
    /// # Safety
    /// As `call`, on the script thread of the rooms.
    pub(super) unsafe fn tick(&mut self, image: usize, me: [u64; 2], pos: Point, props: &[Prop], now: u64) {
        let (deed, unread) = deed::with(|r| (r.home.clone(), !r.kept.is_empty()));
        let here = nearest(pos).map(|(p, middle)| (p.id, middle));
        let off = |p: Point| flat([p[0], p[1]], [pos[0], pos[1]]);
        let near = here.is_some_and(|p| off(p.1) <= OFFER);
        // Away from every plot nothing in the game is asked.
        let close = near || !self.home.idle() || deed.as_ref().is_some_and(|d| off(d.door) <= SHOWN);
        let natives = [INVENTORY_ID_FROM_PED, CUTSCENE, GET_WANTED, IN_ANY_VEHICLE, SET_ENTITY_COORDS, REQUEST_COLLISION];
        if close && (natives.iter().any(|&a| image + a == 0) || !Trial::able(image)) {
            return;
        }
        // SAFETY: by contract, with the addresses looked at above.
        let ask = |a: Addr, cells: &[u64]| if close { unsafe { call(image + a, cells)[0] } } else { 0 };
        let objective = close && crate::shophud::title_objective_shows(image);
        let seen = Seen {
            now,
            save: crate::modsave::ready().then(crate::modsave::generation),
            at: pos,
            on_foot: ask(IN_ANY_VEHICLE, &[me[0], me[1], 0, 0, 0]) & 255 == 0,
            mission: lasts(&mut self.mission, objective, now),
            scene: ask(CUTSCENE, &[]) & 255 != 0,
            wanted: ask(GET_WANTED, &me) as i32 > 0,
            villa: site_made(crate::shopisland::MANSION) > 0,
            drawing: if close { self.drawing() } else { None },
            deed,
            unread,
            plot: here,
            pressed: close && shopprompt::pressed(Source::Plot),
            phone: plotsale::on_phone(),
        };
        let waits = seen.mission && !self.home.stands();
        if waits != std::mem::replace(&mut self.waits, waits) {
            tracing::info!("house: {} for the end of a mission", if waits { "waits" } else { "no longer waits" });
        }
        let loaded = seen.save.is_some();
        self.prepare(close, loaded, now);
        let mut home = std::mem::take(&mut self.home);
        let stood = home.stands();
        let line = home.step(&seen, &mut Game { own: self, image, me, props, now });
        if home.stands() && !stood {
            tracing::info!("house: complete, the player at {pos:.1?}");
        }
        self.home = home;
        self.watch(loaded, props, now);
        plotsale::set(self.home.sale().and_then(for_phone));
        if line.is_some() || self.line {
            self.line = line.is_some();
            shopprompt::offer(Source::Plot, line);
        }
        if !self.home.idle() {
            self.trial.attend(pos, now);
        }
    }

    /// # Safety
    /// As `Trial::inspect`, on the maker thread.
    pub(super) unsafe fn inspect(&mut self, image: usize, props: &[Prop], now: u64) {
        // SAFETY: by contract.
        unsafe {
            self.trial.inspect(image, props, now);
            self.trial.look_at_floors(props, now, |[from, to]| building::strike(image, from, to));
            self.trial.veil(image, props, now);
        }
    }
}

/// The key of a plot's page on the phone.
fn page_of(plot: &str) -> Option<u32> {
    let at = PLOTS.iter().position(|p| p.id == plot)?;
    Some(0x5048_0000 | at as u32)
}

fn for_phone(s: &state::Sale) -> Option<plotsale::Sale> {
    let plot = PLOTS.iter().find(|p| p.id == s.plot)?.name.to_owned();
    Some(plotsale::Sale { key: page_of(s.plot)?, plot, change: s.change, price: u64::from(s.price), note: s.note.clone(), not: s.not.clone() })
}

struct Game<'a> {
    own: &'a mut Own,
    image: usize,
    me: [u64; 2],
    props: &'a [Prop],
    now: u64,
}

impl Game<'_> {
    fn inventory(&self) -> u32 {
        // SAFETY: Game lives only within `Own::tick`, on its thread, after the
        // address was looked at.
        unsafe { call(self.image + INVENTORY_ID_FROM_PED, &self.me)[0] as u32 }
    }

    fn pay(&self, ask: Ask) -> Result<u64, String> {
        // SAFETY: as `inventory`.
        unsafe { shopmoney::start(self.image, self.inventory(), ask, "a home on a plot") }
    }
}

impl World for Game<'_> {
    type Slip = slip::Slip;

    fn begin(&mut self, asked: bool) {
        self.own.begin(asked);
    }

    fn plan(&mut self, what: &What, tight: bool) -> Option<Result<Arc<Design>, String>> {
        let image = self.image;
        let pool = || if tight { script_pool(image) } else { Some(EMPTY_STREET) };
        self.own.plan(what, tight, pool)
    }

    fn raise(&mut self, design: &Arc<Design>, preview: bool) -> Raise {
        // An owned house may have the player's cars in its garage.
        if preview && self.blocked(design) {
            return Raise::Blocked;
        }
        // They would count as pieces of this one, and take up its room.
        if !Trial::cleared(self.props) {
            self.own.left = Some(self.now);
            return Raise::Waiting;
        }
        let pool = script_pool(self.image);
        let full = self.own.ready.as_ref().is_some_and(|r| Arc::ptr_eq(&r.0, design) && !r.1.has_room(pool));
        if full && still_counted(self.own.left, self.now) {
            return Raise::Waiting;
        }
        self.own.raise(design, pool, !preview, self.now)
    }

    fn blocked(&mut self, design: &Design) -> bool {
        let [x, y, _] = design.deed.door;
        let reach = 60.;
        vehicles_near(self.image, [x, y, 0.], reach).iter().any(|v| design.holds(v.1, 2.))
    }

    fn work(&mut self) -> Work {
        self.own.work(self.props, self.now)
    }

    fn remove(&mut self) {
        tracing::info!("house: removed");
        self.own.left = Some(self.now);
        self.own.trial.leave();
    }

    fn cash(&mut self) -> i64 {
        // SAFETY: as `inventory`.
        shopmoney::total(&unsafe { shopmoney::stacks(self.image, self.inventory()) })
    }

    fn slip(&mut self, plot: &str, price: u32) -> Option<slip::Slip> {
        slip::take(page_of(plot)?, u64::from(price))
    }

    fn charge(&mut self, slip: slip::Slip) -> Result<u64, String> {
        // SAFETY: as `inventory`.
        unsafe { shopmoney::buy(self.image, self.inventory(), slip, "a home on a plot") }
    }

    fn refund(&mut self, amount: u32) -> Result<u64, String> {
        self.pay(Ask::Income(amount))
    }

    fn moved(&mut self, ticket: u64) -> Option<(i64, String)> {
        shopmoney::take(ticket).map(|o| (o.delta(), o.why()))
    }

    fn part(&mut self, ticket: u64) -> i64 {
        shopmoney::paid_so_far(ticket).unwrap_or(0)
    }

    fn news(&mut self) -> Option<String> {
        deed::with(|r| r.news.take())
    }

    fn due(&mut self, due: Option<Due>) {
        deed::with(|r| r.due = due);
    }

    fn owed(&mut self) -> Option<Due> {
        deed::with(|r| r.due.clone())
    }

    fn record(&mut self, design: &Arc<Design>, old: Option<&Arc<Deed>>) -> bool {
        let done = deed::record(&design.deed, old);
        if done {
            crate::shopmap::refresh();
            // As the other homes do.
            crate::shophome::ask_save();
        }
        done
    }

    /// Only on foot. A car on the marble is let down where it stands.
    fn arrive(&mut self, design: &Design) {
        let [x, y, z] = design.deed.arrive;
        let p = place([x, y, z + 0.3]);
        // SAFETY: as `inventory`. The nine cells of the other doors of the mod.
        unsafe {
            if call(self.image + IN_ANY_VEHICLE, &[self.me[0], self.me[1], 0, 0, 0])[0] & 255 != 0 {
                return;
            }
            call(self.image + REQUEST_COLLISION, &p);
            call(self.image + SET_ENTITY_COORDS, &[self.me[0], self.me[1], p[0], p[1], 0, 0, 0, 0, 0]);
        }
        crate::shophud::note_jump();
        tracing::info!("house: the player was moved to {:?}", design.deed.arrive);
    }

    fn tell(&mut self, text: String) {
        larp_hle::settings::shop::status(&text);
    }
}
