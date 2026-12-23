//! Walk-in scale model in the Vice Seven lobby. The DLL stores drawings in
//! each story slot without charging the player or granting a full-size home.
#[cfg(test)]
use super::mansionplan::{Design, Roof, RoomKind};
use super::mansionplan::{Plan, WALL_HEIGHT, edit::Layout, table::Table};
use super::mansiontrial::Shown;
#[cfg(test)]
use super::mansiontrial::shown;
use super::piecesize::{Rules, Sizes};
use super::{Prop, PropState, call, mm3};
use crate::modaddr::{Addr, vise};
use crate::shopprompt::{self, Source::Architect};

type Point = [f32; 3];
const DESK: &str = "prop_am_table_conference_01a";
const COLLISION: Addr = vise::ENTITY::SET_ENTITY_COLLISION;
const TOP: f32 = 0.756677;
/// A storey of the model with its roof, for the cameras.
const HEIGHT: f32 = 0.155;
/// Upper face of the base, which is the ground floor of the model.
const BASE: f32 = TOP + 0.049;
/// The most pieces on the table. The fullest floor of the generated drawings
/// has 181 with the cores of its piers, the table with its ground 11, and four
/// pins go on top. A whole house has up to 281 and goes without the rest.
const LIMIT: usize = 210;
/// The object table which the scripts of the game share has 400 entries, 12
/// of them in use in an empty mansion test. The maker of the props waits
/// rather than touch what it keeps for the game, so the model has to fit
/// beside that.
const _: () = assert!(LIMIT as i32 + super::RESERVE_FOR_GAME + 12 <= 400);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Piece {
    model: u64,
    at: Point,
    heading: f32,
    tilt: f32,
    pitch: f32,
    scale: f32,
}

impl Piece {
    fn of(p: &Prop) -> Self {
        Self {
            model: p.model,
            at: p.at,
            heading: p.heading,
            tilt: p.tilt,
            pitch: p.pitch,
            scale: p.office_scale,
        }
    }

    fn matches(self, p: &Prop) -> bool {
        p.office && Self::of(p) == self
    }

    fn make(self, now: u64) -> Prop {
        let mut p = Prop::new(self.model, self.at, self.heading, true, None, u64::MAX, now);
        p.office = true;
        p.office_scale = self.scale;
        p.tilt = self.tilt;
        p.pitch = self.pitch;
        p
    }
}

#[derive(Clone, Copy)]
struct Site {
    floor: Point,
    yaw: f32,
}

/// The pieces on the table.
fn ours(p: &Prop) -> bool {
    p.office
}

impl Site {
    /// A piece of the model at the wrong size stands life-size in the office.
    fn sizes(self) -> Rules<'static> {
        Rules {
            name: "architect",
            ours,
            near: self.floor,
            reach: 6.,
            glow: Some(GLOW),
            player: None,
            goes: &|_| true,
        }
    }

    fn parse(s: &str) -> Option<Self> {
        let v: Vec<f32> = s
            .split(',')
            .map(|n| n.trim().parse())
            .collect::<Result<_, _>>()
            .ok()?;
        let [x, y, z, yaw]: [f32; 4] = v.try_into().ok()?;
        if ![x, y, z, yaw].into_iter().all(f32::is_finite)
            || x.abs() > 10000.
            || y.abs() > 10000.
            || z.abs() > 500.
            || yaw.abs() > 360.
        {
            return None;
        }
        Some(Self {
            floor: [x, y, z],
            yaw,
        })
    }

    fn point(self, [x, y, z]: Point) -> Point {
        let (s, c) = self.yaw.to_radians().sin_cos();
        [
            self.floor[0] + x * c - y * s,
            self.floor[1] + x * s + y * c,
            self.floor[2] + z,
        ]
    }

    fn distance(self, p: Point) -> f32 {
        let (s, c) = self.yaw.to_radians().sin_cos();
        let (dx, dy) = (p[0] - self.floor[0], p[1] - self.floor[1]);
        let x = ((dx * c + dy * s).abs() - 1.821).max(0.);
        let y = ((-dx * s + dy * c).abs() - 0.668).max(0.);
        x.hypot(y)
    }
}

#[path = "shoparchitectbuilder.rs"]
mod builder;
#[path = "shoparchitectdesk.rs"]
mod desk;
#[path = "shoparchitectdraw.rs"]
mod draw;
pub(super) use desk::{NOT_SOLD, SOLD_FLOORS};
pub(super) use draw::room_label;
#[cfg(test)]
#[path = "shoparchitectmenu_tests.rs"]
mod menu_tests;
#[path = "shoparchitectmodel.rs"]
mod model;
#[path = "shoparchitectproven.rs"]
mod proven;
#[path = "shoparchitectsave.rs"]
mod save;
pub(super) use draw::room_label as room_name;
pub(crate) const MAX_DRAFT_RECORDS: usize = 1 + 3 * desk::MAX_FLOORS;

// Preserve records from newer releases and damaged drawings exactly as
// the story slot supplied them. Saving unrelated progress must not erase one.
#[derive(Clone, Default)]
struct Records {
    lines: Vec<String>,
    protected: bool,
}

impl Records {
    fn import(lines: &[String]) -> Self {
        let lines: Vec<_> = lines
            .iter()
            .filter(|l| l.split_ascii_whitespace().next() == Some("pm_architect"))
            .cloned()
            .collect();
        let protected = !lines.is_empty() && save::read(&lines).is_none();
        Self { lines, protected }
    }
}

static SLOT: Mutex<Records> = Mutex::new(Records {
    lines: Vec::new(),
    protected: false,
});

pub(crate) fn save_lines() -> Vec<String> {
    SLOT.lock().unwrap_or_else(|e| e.into_inner()).lines.clone()
}

/// Build only the committed drawing. A missing or protected record must
/// never materialize as a preset or an unsaved edit from the desk.
/// `LARP_MANSION_PLAN` names a drawing for a survey, which leaves the one in
/// the save alone.
pub(super) fn saved_plans(stack: bool) -> Result<Vec<Plan>, String> {
    plans(&saved_layouts(stack)?)
}

/// The same with the choices of the player.
pub(super) fn saved_layouts(stack: bool) -> Result<Vec<Layout>, String> {
    if let Some(path) = super::switch("LARP_MANSION_PLAN") {
        let layouts = file_layouts(&path, Some(stack))?;
        tracing::info!("mansion trial: {} floors from {path}", layouts.len());
        return Ok(layouts);
    }
    let snapshot = SLOT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    trial_layouts(&snapshot, Some(stack))
}

#[cfg(test)]
pub(super) fn plan_file(path: &str, stack: Option<bool>) -> Result<Vec<Plan>, String> {
    plans(&file_layouts(path, stack)?)
}

/// The active drawing of a file with the same lines as a saved one.
pub(super) fn file_layouts(path: &str, stack: Option<bool>) -> Result<Vec<Layout>, String> {
    trial_layouts(&file_records(path)?, stack)
}

fn file_records(path: &str) -> Result<Records, String> {
    // The largest drawing the desk can save has 58 lines of up to 4 KB.
    const LIMIT: u64 = 256 * 1024;
    let size = std::fs::metadata(path).map_err(|e| format!("plan file {path}: {e}"))?;
    if !size.is_file() || size.len() > LIMIT {
        return Err(format!("plan file {path} is not a drawing"));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("plan file {path}: {e}"))?;
    let lines: Vec<_> = text.lines().map(str::to_owned).collect();
    Ok(Records::import(&lines))
}

/// Drawings for a run of the desk, `30=path|90=path`. Each one lies on the
/// desk from its second of the world clock.
fn desk_files() -> Vec<(u64, String)> {
    desk_steps("LARP_DESK_PLANS")
}

/// Other numbers for `ROOM_GAIN` and `DIMMED` in a run of the desk, each from
/// its second on, `90=16,0.4|95=8,0.2`.
fn desk_lights() -> Vec<(u64, [f32; 2])> {
    let steps = desk_steps("LARP_DESK_LIGHT").into_iter();
    steps
        .filter_map(|(at, numbers)| {
            let (gain, dimmed) = numbers.split_once(',')?;
            let [gain, dimmed] = [gain, dimmed].map(|n| n.trim().parse::<f32>().ok());
            let gain = gain.filter(|g| (0.0..=100.).contains(g))?;
            let dimmed = dimmed.filter(|d| (0.0..=1.).contains(d))?;
            Some((at, [gain, dimmed]))
        })
        .collect()
}

fn desk_steps(name: &str) -> Vec<(u64, String)> {
    let steps = super::switch(name).unwrap_or_default();
    steps
        .split('|')
        .filter_map(|step| {
            let (at, path) = step.split_once('=')?;
            let at: f64 = at.trim().parse().ok()?;
            Some(((at * 1000.) as u64, path.trim().to_owned()))
        })
        .collect()
}

fn plans(layouts: &[Layout]) -> Result<Vec<Plan>, String> {
    layouts
        .iter()
        .map(|l| l.plan().map_err(|e| desk::reason(e).into()))
        .collect()
}

#[cfg(test)]
fn trial_plans(snapshot: &Records, stack: Option<bool>) -> Result<Vec<Plan>, String> {
    plans(&trial_layouts(snapshot, stack)?)
}

fn trial_layouts(snapshot: &Records, stack: Option<bool>) -> Result<Vec<Layout>, String> {
    if snapshot.protected {
        return Err("protected drawing in this slot".into());
    }
    let draft = save::read(&snapshot.lines).ok_or("no valid drawing in this slot")?;
    // Never substitute one storey for the complete building, or allow a
    // multi-level inspection to pass by falling back to a single floor.
    if stack.is_some_and(|s| s != (draft.floors() > 1)) {
        return Err(format!(
            "{} floors do not match the requested inspection",
            draft.floors()
        ));
    }
    Ok(draft.layouts().cloned().collect())
}

/// The lines of the saved drawing. None of them while one cannot be read.
pub(super) fn drawn_lines() -> Vec<String> {
    let slot = SLOT.lock().unwrap_or_else(|e| e.into_inner());
    if slot.protected { Vec::new() } else { slot.lines.clone() }
}

/// The floors of the drawing in `lines` that lay on the desk last.
pub(super) fn layouts(lines: &[String]) -> Option<Vec<Layout>> {
    save::read(lines).map(|d| d.layouts().cloned().collect())
}

/// The lines the desk would save for these floors.
pub(super) fn lines_of(layouts: &[Layout]) -> Vec<String> {
    let mut d = Draft {
        current: layouts[0].clone(),
        ..Draft::default()
    };
    d.levels[0].inactive = layouts[1..].to_vec();
    save::lines(&d)
}

/// What the floors above the first cost, as the desk says it.
pub(super) fn floor_fees(floors: usize) -> i64 {
    desk::quote(floors, crate::shopconfig::money(crate::shopconfig::K::MANSION_FLOOR)).0
}

pub(crate) fn valid_draft(lines: &[String]) -> bool {
    save::read(lines).is_some()
}

pub(crate) fn restore(lines: &[String], protect_draft: bool) {
    let mut incoming = Records::import(lines);
    incoming.protected |= protect_draft;
    if incoming.protected {
        tracing::warn!("architect: preserving an unreadable plan, editing disabled for this save");
    }
    *SLOT.lock().unwrap_or_else(|e| e.into_inner()) = incoming;
}

fn remember(draft: &Draft, generation: u64) -> bool {
    let lines = save::lines(draft);
    if lines.is_empty() {
        return false;
    }
    // A test has no save.
    if cfg!(test) {
        return true;
    }
    let mut slot = SLOT.lock().unwrap_or_else(|e| e.into_inner());
    if slot.protected || !crate::modsave::ready() || generation != crate::modsave::generation() {
        return false;
    }
    slot.lines = lines;
    crate::modsave::queue_architect_draft(generation);
    true
}

// Temporary desk lighting is submitted once a frame, independently of the
// slower room scan. Holding a screen prompt must never leave a light behind.
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
static LIT: AtomicBool = AtomicBool::new(false);
static LAMP: Mutex<Option<DeskLighting>> = Mutex::new(None);

/// Lights of the small lamps in a model. A real lamp lights its room from 2 m
/// away, the same lamp in a model from 8 cm. At full power it was a white ball
/// as large as a chair.
const GLOW: f32 = 0.02;
/// Power of a lamp over the desk, see `model::Canopy`. `LARP_DESK_LAMP` tries
/// another one.
const LAMP_POWER: f32 = 1800.;
/// Power of the lamps in the model over what is true to scale. True to scale
/// they give a room a fifth of its light, too little to tell two choices apart.
const ROOM_GAIN: f32 = 8.;
/// The terrace lies under a roof, so one more lamp lights the garden from over
/// the camera there: how far over it, and its share of a lamp over the desk.
const FRONT: [f32; 2] = [0.25, 0.9];
/// What is left of the lamps over the desk while the player chooses the light.
const DIMMED: f32 = 0.4;
/// Seconds in which a lamp over the desk goes from full to dark.
const FADE: f32 = 0.6;

struct DeskLighting {
    power: f32,
    canopy: model::Canopy,
    last: Option<u32>,
    tanks: [Option<TankLight>; 2],
    /// The lamps of the house in the model.
    rooms: Vec<model::Glow>,
    gain: f32,
    dimmed: f32,
    /// The player chooses the light.
    choosing: bool,
    /// The lamp in front of the garden.
    front: Option<Point>,
    /// Share of `power` which the lamps over the desk have now.
    share: f32,
    drawn: Option<std::time::Instant>,
}

#[derive(Clone, Copy)]
struct TankLight {
    at: Point,
    range: f32,
    power: f32,
}

impl DeskLighting {
    fn over(canopy: model::Canopy, power: f32) -> Self {
        Self {
            power,
            canopy,
            last: None,
            tanks: [None; 2],
            rooms: Vec::new(),
            gain: ROOM_GAIN,
            dimmed: DIMMED,
            choosing: false,
            front: None,
            share: 1.,
            drawn: None,
        }
    }

    /// Goes on from one frame to the next, `seconds` later.
    fn fade(&mut self, seconds: f32) {
        let to = if self.choosing { self.dimmed } else { 1. };
        let step = seconds / FADE;
        self.share += (to - self.share).clamp(-step, step);
    }

    /// Pieces of the model come or go, so its lamps would hang in the air.
    fn clear(&mut self) {
        self.tanks = [None; 2];
        self.rooms.clear();
    }

    // Recompute on a model change only. Use the pieces on the table, since a
    // crowded model may go without the tank.
    fn focus<'a>(&mut self, pieces: impl Iterator<Item = &'a Piece>) {
        let [tank, sand] = [model::TANK, model::SAND].map(mm3);
        // The lying sand of a styled tank stands for its case.
        let mut tanks = pieces.filter(|p| p.model == tank || p.model == sand && p.pitch == 0.);
        self.tanks = std::array::from_fn(|_| {
            let p = tanks.next()?;
            let [x, y, z] = p.at;
            let (scale, heading) = if p.model == sand {
                (p.scale * model::CASE_OF_SAND, p.heading - 90.)
            } else {
                (p.scale, p.heading)
            };
            // The viewing pane is at local -0.167 and the rim at +0.333.
            // Nest the source inside the glass, about equally far from
            // both. Its sphere stops before the stand and the rear pane,
            // keeping the polished wall behind the tank out of the wash.
            let (s, c) = heading.to_radians().sin_cos();
            let forward = 0.060 * scale;
            Some(TankLight {
                at: [x + s * forward, y - c * forward, z + 0.228 * scale],
                range: 0.205 * scale,
                // The closest front glass is now 0.107 from the source
                // instead of 0.443. Reduce power with distance squared.
                power: 1.5 * scale * scale,
            })
        });
    }
}

fn illuminate(canopy: Option<model::Canopy>) {
    LIT.store(canopy.is_some(), Ordering::Release);
    *LAMP.lock().unwrap_or_else(|e| e.into_inner()) = canopy.map(|canopy| {
        let power = super::switch("LARP_DESK_LAMP")
            .and_then(|v| v.trim().parse().ok())
            .filter(|p| (0.0..=5000.).contains(p))
            .unwrap_or(LAMP_POWER);
        DeskLighting::over(canopy, power)
    });
}

/// # Safety
/// Runs from a live script callback, before the room maker throttles its updates.
pub(super) unsafe fn frame(image: usize) {
    const LIGHT: Addr = vise::GRAPHICS::DRAW_LIGHT_WITH_RANGE;
    if !LIT.load(Ordering::Acquire) {
        return;
    }
    let light = image + LIGHT;
    let counter = image + super::stretch::GET_FRAME_COUNT;
    if light == 0 || counter == 0 {
        return;
    }
    let Ok(mut guard) = LAMP.try_lock() else {
        return;
    };
    let Some(desk) = guard.as_mut() else {
        return;
    };
    let frame = unsafe { call(counter, &[])[0] as u32 };
    if desk.last == Some(frame) {
        return;
    }
    desk.last = Some(frame);
    let now = std::time::Instant::now();
    let since = desk.drawn.replace(now).map(|t| now - t);
    desk.fade(since.unwrap_or_default().as_secs_f32());
    let power = desk.power * desk.share * desk.canopy.share;
    let over = desk.canopy.at.map(|at| (at, power));
    let front = desk.front.map(|at| (at, desk.power * FRONT[1]));
    for (at, power) in over.into_iter().chain(front) {
        let p = super::place(at);
        unsafe {
            call(
                light,
                &[
                    p[0],
                    p[1],
                    255,
                    246,
                    234,
                    desk.canopy.range.to_bits() as u64,
                    power.to_bits() as u64,
                ],
            );
        }
    }
    for lamp in &desk.rooms {
        let p = super::place(lamp.at);
        let [r, g, b] = lamp.color;
        unsafe {
            call(
                light,
                &[
                    p[0],
                    p[1],
                    r,
                    g,
                    b,
                    lamp.range.to_bits() as u64,
                    (lamp.power * desk.gain).to_bits() as u64,
                ],
            );
        }
    }
    for tank in desk.tanks.iter().flatten() {
        let p = super::place(tank.at);
        unsafe {
            call(
                light,
                &[
                    p[0],
                    p[1],
                    42,
                    200,
                    247,
                    tank.range.to_bits() as u64,
                    tank.power.to_bits() as u64,
                ],
            );
        }
    }
}

use super::mansionplan::Side;
use super::mansiontrial::{Blocked, Ends, stairs};
use desk::{Draft, Field, Revision, Session};

/// The stairs on one floor, or what is in their way on any of them.
type FlightView = Result<Ends, Blocked>;

/// Derived from the selected draft with the solver of the builder. Never
/// serialize a route or use the ability to place stairs as a test of whether a
/// saved plan can be read.
struct Flights {
    /// Side of the first flight, if the player chose one.
    side: Option<Side>,
    /// Empty for a house of one floor.
    plans: Vec<Plan>,
    found: Result<Vec<Ends>, Blocked>,
}

impl Default for Flights {
    fn default() -> Self {
        Self::of(None, Vec::new())
    }
}

impl Flights {
    fn of(side: Option<Side>, plans: Vec<Plan>) -> Self {
        let found = stairs(&plans, side);
        Self { side, plans, found }
    }

    fn view(&self, level: usize) -> FlightView {
        let at = |found: &Vec<Ends>| found.get(level).copied().unwrap_or_default();
        self.found.as_ref().map(at).map_err(|&b| b)
    }

    fn with_plan(&self, level: usize, plan: &Plan) -> FlightView {
        if self.plans.get(level).is_none_or(|p| p == plan) {
            return self.view(level);
        }
        let mut plans = self.plans.clone();
        plans[level] = plan.clone();
        Self::of(self.side, plans).view(level)
    }

    fn prepare(draft: &Draft, plan: &Plan, previous: Option<&Self>) -> Result<Self, &'static str> {
        let count = draft.floors();
        if count == 1 {
            return Ok(Self::default());
        }
        let mut plans = Vec::with_capacity(count);
        for (i, layout) in draft.layouts().enumerate() {
            plans.push(if i == draft.level() {
                plan.clone()
            } else {
                layout.plan().map_err(desk::reason)?
            });
        }
        let side = draft.current.choice.stair;
        // Another floor on the desk changes nothing, and a search which finds
        // no place takes a while.
        let same = |old: &&Self| old.side == side && old.plans == plans;
        match previous.filter(same) {
            Some(old) => Ok(Self {
                side,
                found: old.found.clone(),
                plans,
            }),
            None => Ok(Self::of(side, plans)),
        }
    }
}

use builder::Builder;
use larp_hle::settings::shop::{self as menu, furniture as ui};
use model::Views;

struct Retiring {
    entity: [u64; 2],
    model: u64,
    at: Point,
    owner: u32,
    since: u64,
    retries: u8,
}
impl Retiring {
    /// Ends a piece. Its object is only deleted later.
    fn of(p: &mut Prop, now: u64) -> Option<Self> {
        p.until = now;
        (p.state == PropState::Made).then_some(Self {
            entity: p.entity,
            model: p.model,
            at: p.at,
            owner: p.thread,
            since: now,
            retries: 0,
        })
    }

    fn due(&self, thread: u32, now: u64) -> bool {
        self.owner == thread
            && self.retries < 2
            && now.saturating_sub(self.since) >= 1700 + 1000 * u64::from(self.retries)
    }
    fn matches(&self, position: Point) -> bool {
        self.at
            .iter()
            .zip(position)
            .all(|(a, b)| (a - b).abs() < 0.035)
    }
}

/// How far the pieces of the wanted model are.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Standing {
    made: usize,
    failed: usize,
    /// Still being made after 6 s. It takes its place when it comes.
    late: usize,
    /// Asked for or being made.
    coming: usize,
    /// A piece of an earlier model still stands. One which is still being made
    /// is deleted before anybody sees it, so nothing waits for that.
    old: bool,
    /// The table itself is missing.
    no_desk: bool,
}

impl Standing {
    fn of(props: &[Prop], now: u64) -> Self {
        let mut on = Self::default();
        for p in props.iter().filter(|p| p.office) {
            if p.until <= now {
                on.old |= matches!(p.state, PropState::Asked | PropState::Made);
                continue;
            }
            match p.state {
                PropState::Made => on.made += 1,
                PropState::Failed => on.failed += 1,
                PropState::Late => on.late += 1,
                PropState::Asked | PropState::Making => on.coming += 1,
                PropState::Deleted => {}
            }
            let gap = matches!(p.state, PropState::Failed | PropState::Late);
            on.no_desk |= gap && p.model == mm3(DESK);
        }
        on
    }

    /// Whether to ask for the failed pieces again, all of them at once.
    fn retry(&self) -> bool {
        self.failed > 0 && self.coming == 0
    }

    /// A piece which does not come leaves a gap. The rest does not wait for it.
    fn settled(&self, need: usize) -> bool {
        self.made + self.failed + self.late == need && !self.old
    }
}

/// How long the object of a lost piece is looked for, in ms, and how often.
const LOST: u64 = 3000;
const LOOK: u64 = 200;

/// The game sometimes clears a task away while it still makes the piece (11 of
/// 187 in HomeScout 20261223-142954-727). Then the task says nothing any more,
/// but the object may come all the same, life-size and where every piece waits.
/// Nobody else would move or delete it. `native` is where the types of all such
/// tasks are.
pub(super) fn lost(p: &Prop, native: usize) -> bool {
    let kind = super::read_u64(p.task).unwrap_or(0) as usize;
    p.office && p.entity == [0; 2] && !(native..native + 0x400_0000).contains(&kind)
}

/// Whether a lost piece is given up. The model asks for it again then.
pub(super) fn give_up(p: &Prop, now: u64) -> bool {
    now > p.since + LOST
}

/// Finds the objects of lost pieces and gives them to their pieces. Returns
/// whether it has looked.
///
/// # Safety
/// On the live script thread which asked for the pieces.
pub(super) unsafe fn find_lost(
    image: usize,
    native: usize,
    thread: u32,
    props: &mut [Prop],
    going: &[([u64; 2], u64, u64)],
    now: u64,
) -> bool {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let all = props.iter().enumerate().filter(|(_, p)| {
        matches!(p.state, PropState::Making | PropState::Late)
            && p.thread == thread
            && lost(p, native)
    });
    let all: Vec<_> = all.map(|(i, _)| i).collect();
    let Some(&first) = all.first() else {
        return true;
    };
    // The clock starts again with the game.
    let next = NEXT.load(Ordering::Relaxed);
    if now < next && next <= now + LOOK {
        return false;
    }
    NEXT.store(now + LOOK, Ordering::Relaxed);
    let models = all.iter().map(|&i| props[i].model).collect();
    // SAFETY: By contract.
    let there = unsafe { super::piecesize::standing(image, props[first].at, 6., &models) };
    let found = claim(props, &all, &there, going);
    if found > 0 {
        tracing::warn!(
            "architect: the game lost {} tasks, found the objects of {found}",
            all.len()
        );
    }
    true
}

/// Every lost piece gets the object of its model which stands under its place
/// and belongs to nobody. Returns how many got one.
fn claim(
    props: &mut [Prop],
    all: &[usize],
    there: &[([u64; 2], u64, Point)],
    going: &[([u64; 2], u64, u64)],
) -> usize {
    let mut found = 0;
    for &i in all {
        let p = &props[i];
        // It could be the object of one which is still being made.
        let other = |(j, q): (usize, &Prop)| {
            !all.contains(&j)
                && q.model == p.model
                && q.entity == [0; 2]
                && matches!(q.state, PropState::Making | PropState::Late)
        };
        if props.iter().enumerate().any(other) {
            continue;
        }
        let free = there.iter().find(|(e, model, at)| {
            *model == p.model
                && (at[0] - p.at[0]).hypot(at[1] - p.at[1]) < 0.02
                && !props.iter().any(|q| q.entity == *e)
                && !going.iter().any(|g| g.0 == *e)
        });
        if let Some(&(entity, ..)) = free {
            props[i].entity = entity;
            found += 1;
        }
    }
    found
}

/// The model follows a change once this many ms went by without another one.
const QUIET: u64 = 350;

/// A house wider than the board. No size the desk allows is.
const MODEL_TOO_LARGE: &str = "This house does not fit the table.";

/// Keep transient walls and pins separate from the confirmed drawing.
/// Changing a corner updates only its pins until the proposal settles.
#[derive(Default)]
struct Preview {
    edit: Option<draw::Change>,
    flight: Option<FlightView>,
    due: Option<u64>,
    /// The settled proposal while its house is being resolved.
    waiting: Option<(Vec<Layout>, Plan)>,
    house: Option<Arc<Shown>>,
    views: Option<Views>,
    corners: Vec<[f32; 2]>,
    pins: Vec<Piece>,
}

impl Preview {
    fn visible<'a>(
        &'a self,
        committed: &'a Views,
        lifted: bool,
    ) -> impl Iterator<Item = &'a Piece> + Clone {
        let views = self.views.as_ref().unwrap_or(committed);
        let house = if lifted { &views.open } else { &views.whole };
        house.iter().chain(&self.pins)
    }

    fn light<'a>(
        &'a self,
        committed: &'a Views,
        lifted: bool,
    ) -> (&'a [model::Glow], model::Canopy) {
        let views = self.views.as_ref().unwrap_or(committed);
        let i = usize::from(!lifted);
        (&views.lamps[i], views.canopy[i])
    }

    #[cfg(test)]
    fn update(
        &mut self,
        site: Site,
        draft: &Draft,
        plan: &Plan,
        drawing: Option<&mut draw::Drawing>,
        now: u64,
    ) -> bool {
        let flights = Flights::prepare(draft, plan, None).unwrap();
        self.settle(&flights, site, draft, plan, drawing, now)
    }

    /// One tick on which the builder answers at once.
    #[cfg(test)]
    fn settle(
        &mut self,
        flights: &Flights,
        site: Site,
        draft: &Draft,
        plan: &Plan,
        mut drawing: Option<&mut draw::Drawing>,
        now: u64,
    ) -> bool {
        let mut builder = Builder::default();
        let d = drawing.as_deref_mut();
        let changed = self.update_view(flights, &mut builder, site, draft, plan, d, now);
        let Some((proposal, _)) = &self.waiting else {
            return changed;
        };
        builder.wait(proposal);
        self.update_view(flights, &mut builder, site, draft, plan, drawing, now)
    }

    fn update_view(
        &mut self,
        flights: &Flights,
        builder: &mut Builder,
        site: Site,
        draft: &Draft,
        plan: &Plan,
        mut drawing: Option<&mut draw::Drawing>,
        now: u64,
    ) -> bool {
        let mut changed = false;
        let edit = drawing
            .as_deref()
            .and_then(|d| d.model_edit(&draft.current));
        if self.edit != edit {
            let look = (self.edit.zip(edit)).is_some_and(|(old, new)| old.same_walls(&new));
            self.edit = edit;
            self.flight = None;
            self.waiting = None;
            self.house = None;
            self.due = edit.map(|_| now + QUIET);
            // The pins follow input immediately. Never leave an earlier
            // proposal under the new pins while waiting for a quiet frame. Other
            // furniture between the same walls takes the place of the last one,
            // so the room does not go back to its old set in between.
            changed = !look && self.views.take().is_some();
        }
        if let Some(edit) = edit.filter(|_| self.due.is_some_and(|at| now >= at)) {
            self.due = None;
            let candidate =
                edit.proposal(&draft.current)
                    .map_err(draw::error)
                    .and_then(|(layout, p)| {
                        if draft.floors() > 1 {
                            layout.check_landing().map_err(draw::error)?;
                        }
                        Ok((layout, p))
                    });
            match candidate {
                Ok((layout, plan)) => {
                    self.flight = Some(flights.with_plan(draft.level(), &plan));
                    if let Some(d) = drawing.as_deref_mut() {
                        d.settle_preview(&plan);
                    }
                    let mut drawing: Vec<_> = draft.layouts().cloned().collect();
                    drawing[draft.level()] = layout;
                    self.waiting = Some((drawing, plan));
                }
                Err(message) => {
                    if let Some(d) = drawing.as_deref_mut() {
                        d.block_preview(message);
                    }
                }
            }
        }
        if let Some((proposal, plan)) = &self.waiting
            && let Some(house) = builder.get(proposal)
        {
            self.views = model::views(site, plan, draft.level(), &house);
            if let Some(v) = &self.views {
                tracing::info!("architect: provisional model {} pieces", v.open.len());
            }
            self.house = Some(house);
            self.waiting = None;
            changed = true;
        }
        let mut corners = Vec::new();
        if let Some(d) = drawing {
            if self.due.is_none() {
                if draft.floors() > 1 {
                    let level = draft.level();
                    let failure = self.flight.unwrap_or_else(|| flights.view(level)).err();
                    d.check_stairs(&draft.current, now, level, failure, |candidate| {
                        flights.with_plan(level, candidate).ok()
                    });
                }
                d.check_resize(&draft.current, now, |layout, candidate| {
                    if draft.floors() > 1 && layout.check_landing().is_err() {
                        return false;
                    }
                    let level = draft.level();
                    let Ok(ends) = self.flight.unwrap_or_else(|| flights.view(level)) else {
                        return false;
                    };
                    flights.with_plan(level, candidate) == Ok(ends)
                });
            }
            if let Some(r) = d.preview() {
                for p in [r.min, [r.min[0], r.max[1]], r.max, [r.max[0], r.min[1]]] {
                    if !corners.contains(&p) {
                        corners.push(p);
                    }
                }
            } else if d.wall().is_none() && d.looked_at().is_none() {
                corners.push(d.cursor());
            }
        }
        if self.corners != corners {
            self.pins = model::markers(site, plan, &corners);
            self.corners = corners;
            changed = true;
        }
        changed
    }
}

// Cache the actual pose too. A room index can be reused on another floor
// or in a revised plan, with a different centre and drawing scale.
#[derive(Clone, Copy, Debug, PartialEq)]
enum CameraView {
    Preset(usize),
    Upper([super::mansionplan::Rect; 2]),
    Row(Facing, model::Pose),
    Room(usize, model::Pose),
}

/// The views which the player turns through. The right-hand blueprint occupies
/// just under a quarter of a widescreen view, so eye and aim are shifted
/// together to keep the entire garage visible.
const PRESETS: [model::Pose; 4] = [
    ([0.90, -0.73, 2.20], [0.30, 0.23, 0.90], 63.),
    (model::DRAW_EYE, [0.39, 0., 0.90], 53.),
    ([-0.44, -1.39, 2.18], [0.32, -0.21, 0.90], 59.),
    ([0.32, -1.27, 1.45], [0.32, 0., 0.90], 71.),
];

/// A row whose choice shows from one side only. The desk turns there.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Facing {
    /// The garden lies under a roof and behind the house.
    Garden,
    /// Every style has the same roof. Without it the player sees walls and
    /// furniture.
    Style,
}

impl Facing {
    fn of(row: Field) -> Option<Self> {
        match row {
            Field::Garden => Some(Self::Garden),
            Field::Style => Some(Self::Style),
            _ => None,
        }
    }
}

impl CameraView {
    fn pose(self, plan: &Plan) -> model::Pose {
        match self {
            Self::Room(_, pose) | Self::Row(_, pose) => pose,
            Self::Upper(_) => model::upper_view(plan).unwrap_or(PRESETS[0]),
            Self::Preset(i) => PRESETS.get(i).copied().unwrap_or(PRESETS[0]),
        }
    }
}

pub(super) struct Office {
    site: Site,
    interior: u32,
    draft: Draft,
    slot: Option<u64>,
    protected: bool,
    editing: Option<Session>,
    camera: Option<CameraView>,
    plan: Plan,
    preview: Preview,
    flights: Flights,
    builder: Builder,
    /// The house of the drawing, or None while it is being resolved.
    house: Option<Arc<Shown>>,
    /// Not before this, since the player may go on to the next choice.
    raise_at: u64,
    views: Views,
    active: bool,
    ready: bool,
    lifted: bool,
    /// The model faces the camera with what this row chooses. Holds whether the
    /// roof is off afterwards.
    facing: Option<(Facing, bool)>,
    /// The player has to stay on that row until then, or to leave it.
    face_at: u64,
    /// Design slots whose pitched roof was spoken of.
    roof_told: [bool; 3],
    prompt: bool,
    auto_lift: Vec<u64>,
    files: Vec<(u64, String)>,
    lights: Vec<(u64, [f32; 2])>,
    retiring: Vec<Retiring>,
    sizes: Sizes,
    retry_at: u64,
    retried: bool,
    outside_since: Option<u64>,
    check_at: u64,
}

impl Office {
    pub(super) fn requested() -> Option<Self> {
        let (site, interior) = if let Some(coords) = super::switch("LARP_ROOMS_OFFICE") {
            let room =
                super::switch("LARP_ROOMS_OFFICE_ROOM").unwrap_or_else(|| "0x47501".to_string());
            let id = u32::from_str_radix(room.trim_start_matches("0x"), 16)
                .ok()
                .filter(|&r| r != 0)?;
            (Site::parse(&coords)?, id)
        } else if env!("CARGO_PKG_NAME") == "phonemod" {
            (
                Site {
                    floor: [-1054.53, -1050.52, 1.74],
                    yaw: 160.,
                },
                0x92501,
            )
        } else {
            return None;
        };
        let draft = Draft::default();
        let plan = draft.current.plan().ok()?;
        let stand = model::table(site, &plan, 1, false);
        let canopy = model::canopy(site, &plan, 1)?;
        tracing::info!(
            "architect: preview at {:?} yaw {} with {} pieces",
            site.floor,
            site.yaw,
            stand.len()
        );
        Some(Self {
            site,
            interior,
            draft,
            slot: None,
            protected: false,
            editing: None,
            camera: None,
            plan,
            preview: Preview::default(),
            flights: Flights::default(),
            builder: Builder::default(),
            house: None,
            raise_at: 0,
            views: Views {
                open: stand.clone(),
                whole: stand,
                canopy: [canopy; 2],
                ..Default::default()
            },
            active: false,
            ready: false,
            lifted: false,
            facing: None,
            face_at: 0,
            roof_told: [false; 3],
            prompt: false,
            auto_lift: super::times("LARP_ROOMS_OFFICE_LIFT"),
            files: desk_files(),
            lights: desk_lights(),
            retiring: Vec::new(),
            sizes: Sizes::default(),
            retry_at: 0,
            retried: false,
            outside_since: None,
            check_at: 0,
        })
    }

    fn load_slot(&mut self, props: &mut Vec<Prop>, now: u64) {
        let generation = crate::modsave::generation();
        if self.slot == Some(generation) || !crate::modsave::ready() {
            return;
        }
        self.close();
        let lines = save_lines();
        self.protected = SLOT.lock().unwrap_or_else(|e| e.into_inner()).protected;
        let incoming = save::read(&lines).unwrap_or_default();
        if !self.lay(incoming, props, now) {
            self.protected = true;
            self.lay(Draft::default(), props, now);
        }
        self.slot = Some(generation);
        tracing::info!("architect: slot loaded {} rooms", self.draft.rooms());
    }

    /// Put another drawing on the desk, or leave the old one if this one has
    /// no plan.
    fn lay(&mut self, draft: Draft, props: &mut Vec<Prop>, now: u64) -> bool {
        if draft == self.draft {
            return true;
        }
        let Ok(plan) = draft.current.plan() else {
            return false;
        };
        let Ok(flights) = Flights::prepare(&draft, &plan, None) else {
            return false;
        };
        self.draft = draft;
        self.flights = flights;
        self.plan = plan;
        self.preview = Preview::default();
        self.house = None;
        self.raise_at = now;
        self.lifted = false;
        self.facing = None;
        self.roof_told = [false; 3];
        self.retried = false;
        self.retry_at = now + 1500;
        if self.active {
            self.raise(props, now);
        }
        true
    }

    /// The next drawing of a test run, once its time has come.
    fn lay_file(&mut self, props: &mut Vec<Prop>, now: u64) {
        let due = self.files.first().map(|f| f.0).zip(menu::world_ms());
        if self.slot.is_none() || self.editing.is_some() || due.is_none_or(|(at, t)| t < at) {
            return;
        }
        let (_, path) = self.files.remove(0);
        let draft = file_records(&path).map(|r| save::read(&r.lines));
        let laid = draft.is_ok_and(|d| d.is_some_and(|d| self.lay(d, props, now)));
        tracing::info!("architect: file {path} on the desk {laid}");
    }

    fn withdraw(&mut self) {
        if self.prompt {
            shopprompt::offer(Architect, None);
            shopprompt::pressed(Architect);
            self.prompt = false;
        }
    }

    /// Put the house of the drawing on the table as soon as it is resolved.
    /// The last one stands there until then.
    fn raise(&mut self, props: &mut Vec<Prop>, now: u64) {
        if self.house.is_some() || now < self.raise_at {
            return;
        }
        let drawing: Vec<_> = self.draft.layouts().cloned().collect();
        let Some(house) = self.builder.get(&drawing) else {
            return;
        };
        let level = self.draft.level();
        if let Some(views) = model::views(self.site, &self.plan, level, &house) {
            tracing::info!(
                "architect: model of floor {} with {} pieces, whole house {} with {} of {} floors, left out {:?}, room for {}, not proven {:?}",
                level + 1,
                views.open.len(),
                views.whole.len(),
                views.floors.unwrap_or(self.draft.floors()),
                self.draft.floors(),
                views.left_out,
                model::MODEL_BUDGET,
                views.unproven
            );
            self.views = views;
        }
        self.house = Some(house);
        self.retried = false;
        self.retry_at = now + 1500;
        self.sync(props, now);
    }

    /// The lamps over the desk give way to the ones in the model while the
    /// player chooses the light, and the garden has a lamp of its own.
    fn dim(&mut self) {
        let choosing = self
            .editing
            .as_ref()
            .is_some_and(|s| s.drawing.is_none() && self.draft.field(s.cursor) == Field::Light);
        let due = self.lights.first().map(|l| l.0).zip(menu::world_ms());
        let numbers = due
            .is_some_and(|(at, t)| t >= at)
            .then(|| self.lights.remove(0).1);
        if let Some(lamp) = LAMP.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            lamp.choosing = choosing;
            lamp.front = match self.camera {
                Some(CameraView::Row(Facing::Garden, ([x, y, z], ..))) => {
                    Some(self.site.point([x, y, z + FRONT[0]]))
                }
                _ => None,
            };
            if let Some([gain, dimmed]) = numbers {
                (lamp.gain, lamp.dimmed) = (gain, dimmed);
                tracing::info!(
                    "architect: {} lamps in the model at x{gain}, the desk at x{dimmed}",
                    lamp.rooms.len()
                );
            }
        }
    }

    /// Turns to what the row of the player chooses. Nothing moves for one who
    /// only passes that row.
    fn face(&mut self, props: &mut Vec<Prop>, now: u64) {
        let session = self.editing.as_ref();
        let session = session.filter(|s| s.drawing.is_none() && s.confirm.is_none());
        let here = session.and_then(|s| Facing::of(self.draft.field(s.cursor)));
        if here == self.facing.map(|f| f.0) {
            self.face_at = now + QUIET;
        } else if now >= self.face_at {
            let after = self.facing.map_or(self.lifted, |f| f.1);
            self.facing = here.map(|f| (f, after));
            if self.lifted != here.map_or(after, |f| f == Facing::Style) {
                self.roof(props, now, false);
            }
        }
    }

    /// See `Views::floors`, for the model which stands on the table.
    fn partial(&self) -> Option<usize> {
        let views = self.preview.views.as_ref().unwrap_or(&self.views);
        views.floors.filter(|_| !self.lifted)
    }

    /// The camera of the row which the model faces.
    fn facing_view(&self) -> Option<CameraView> {
        let (row, _) = self.facing?;
        let pose = match row {
            Facing::Garden => model::garden_view(&self.plan),
            Facing::Style => {
                let floors = self.partial().unwrap_or(self.draft.floors());
                let [walls, house] = model::heights(&self.plan, floors)?;
                model::street_view(&self.plan, if self.lifted { walls } else { house })
            }
        };
        pose.map(|pose| CameraView::Row(row, pose))
    }

    fn sync(&mut self, props: &mut Vec<Prop>, now: u64) {
        // Another colour of the lamps leaves every piece where it is.
        let mut moved = false;
        let wanted = self
            .preview
            .visible(&self.views, self.lifted)
            .filter(|_| self.active);
        for p in props.iter_mut().filter(|p| p.office && p.until > now) {
            if !wanted.clone().any(|q| q.matches(p)) {
                moved = true;
                self.retiring.extend(Retiring::of(p, now));
            }
        }
        props.retain(|p| {
            !p.office || p.until > now || !matches!(p.state, PropState::Deleted | PropState::Failed)
        });
        for q in wanted {
            if !props
                .iter()
                .any(|p| p.until > now && p.state != PropState::Deleted && q.matches(p))
            {
                moved = true;
                props.push(q.make(now));
            }
        }
        if moved && let Some(lamp) = LAMP.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            lamp.clear();
        }
        self.ready = false;
    }

    /// A piece which the game draws at the wrong size may not stay. It leaves
    /// a gap, which counts as a piece that could not be made.
    fn remove(&mut self, props: &mut Vec<Prop>, wrong: &[usize], now: u64) {
        for &i in wrong {
            let mut gap = Piece::of(&props[i]).make(now);
            gap.state = PropState::Failed;
            self.retiring.extend(Retiring::of(&mut props[i], now));
            props.push(gap);
        }
        self.ready &= wrong.is_empty();
    }

    // Only the thread that made an office prop may retry its deletion.
    // Verify identity and location each time in case a handle was recycled.
    unsafe fn clear_retired(&mut self, image: usize, thread: u32, now: u64, props: &[Prop]) {
        self.retiring.retain_mut(|old| {
            let [a, b] = old.entity;
            if unsafe {
                call(image + super::DOES_ENTITY_EXIST, &[a, b])[0] & 255 == 0
                    || call(image + super::GET_ENTITY_MODEL, &[a, b])[0] != old.model
            } {
                return false;
            }
            if now.saturating_sub(old.since) > 4000 {
                tracing::warn!("architect: model cleanup timed out for {:x?}", old.entity);
                return false;
            }
            if !old.due(thread, now) {
                return true;
            }
            if let Some(p) = props
                .iter()
                .find(|p| p.state == PropState::Made && p.entity == old.entity)
            {
                return p.office && p.until <= now;
            }
            let pos =
                unsafe { super::unplace(&call(image + super::GET_ENTITY_COORDS, &[a, b, 1])) };
            if !old.matches(pos) {
                return false;
            }
            old.retries += 1;
            let mut handle = old.entity;
            unsafe {
                call(image + super::DELETE_OBJECT, &[handle.as_mut_ptr() as u64]);
            }
            true
        });
    }

    /// # Safety
    /// Called from the rooms step, on a live script thread with a valid player.
    pub(super) unsafe fn tick(
        &mut self,
        image: usize,
        me: [u64; 2],
        thread: u32,
        pos: Point,
        props: &mut Vec<Prop>,
        now: u64,
    ) {
        unsafe {
            self.clear_retired(image, thread, now, props);
        }
        let d = self.site.distance(pos);
        let inside = d < 12.
            && (pos[2] - self.site.floor[2] - 1.).abs() < 1.5
            && image + COLLISION != 0
            && image + super::SET_OBJECT_SCALE != 0
            && unsafe { call(image + super::GET_INTERIOR_FROM_ENTITY, &me) }[0] as u32
                == self.interior;
        // A portal transition can lose the interior for one or two ticks.
        if inside {
            self.load_slot(props, now);
            self.outside_since = None;
        } else if self.active {
            self.close();
            if now < *self.outside_since.get_or_insert(now) + 800 {
                return;
            }
        }
        if inside != self.active {
            self.preview = Preview::default();
            self.retried = false;
            self.retry_at = now + 1500;
            self.active = inside;
            illuminate(inside.then_some(self.views.canopy[1]));
            self.lifted = false;
            self.facing = None;
            self.sync(props, now);
            tracing::info!("architect: desk active {inside}");
        }
        if !inside {
            self.withdraw();
            return;
        }
        let live = |entity: [u64; 2], model: u64| unsafe {
            call(image + super::DOES_ENTITY_EXIST, &entity)[0] & 255 != 0
                && call(image + super::GET_ENTITY_MODEL, &entity)[0] == model
        };
        if self.editing.is_none() && !self.preview.corners.is_empty() {
            self.preview = Preview::default();
            self.sync(props, now);
        }
        self.lay_file(props, now);
        self.dim();
        self.face(props, now);
        self.raise(props, now);
        if now >= self.check_at {
            self.check_at = now + 750;
            let mut missing = false;
            for p in props
                .iter_mut()
                .filter(|p| p.office && p.until > now && p.state == PropState::Made)
            {
                if !live(p.entity, p.model) {
                    p.state = PropState::Deleted;
                    p.until = now;
                    missing = true;
                }
            }
            if missing {
                self.sync(props, now);
            }
        }
        // SAFETY: By contract.
        let wrong = unsafe { self.sizes.check(image, props, &self.site.sizes(), now) };
        self.remove(props, &wrong, now);
        let need = self.preview.visible(&self.views, self.lifted).count();
        let on = Standing::of(props, now);
        let Standing { made, failed, .. } = on;
        if on.retry() && !self.retried && now >= self.retry_at {
            self.retried = true;
            tracing::warn!("architect: retrying {failed} missing pieces");
            props.retain(|p| !p.office || p.state != PropState::Failed);
            self.sync(props, now);
            return;
        }
        let settled =
            on.settled(need) && self.sizes.sound(props, ours, now) && self.retiring.is_empty();
        let usable = settled && !on.no_desk && (failed == 0 || self.retried);
        if usable && !self.ready && self.house.is_some() {
            self.ready = true;
            if let Some(lamp) = LAMP.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                let (rooms, canopy) = self.preview.light(&self.views, self.lifted);
                (lamp.rooms, lamp.canopy) = (rooms.to_vec(), canopy);
                if self.lifted && failed + on.late == 0 {
                    lamp.focus(self.preview.visible(&self.views, self.lifted));
                }
            }
            let (used, all) = super::script_pool(image).unwrap_or_default();
            tracing::info!(
                "architect: {} ready {made}/{need} failed {failed}, {used} of {all} script objects in use, {} kept for the game, {} late",
                if self.lifted { "open" } else { "covered" },
                super::RESERVE_FOR_GAME,
                on.late
            );
        }
        let can_use = d < 1.35
            && crate::modsave::ready()
            && self.slot == Some(crate::modsave::generation())
            && !menu::phone()
            && menu::screen() == menu::Screen::Away
            && !menu::phone_page_open()
            && !menu::chooser_on()
            && !crate::shopclock::standing()
            && image + super::GET_ENTITY_HEALTH != 0
            && unsafe { call(image + super::GET_ENTITY_HEALTH, &me)[0] as i32 } > 0;
        if let Some(mut session) = self.editing.take() {
            let active = can_use
                && me == session.player
                && session.generation == crate::shoplayout::generation();
            if let Some(key) = active
                .then(ui::architect_input)
                .flatten()
                .filter(|k| !k.back || session.drawing.is_some() || session.confirm.is_some())
            {
                self.update(&mut session, key, props, now);
                self.point(&mut session, props, now);
                session.model = self.partial();
                let route = self
                    .preview
                    .flight
                    .unwrap_or_else(|| self.flights.view(self.draft.level()));
                // The house of a change which is still being tried belongs to
                // the same board as its rooms. Until it is there the board
                // goes without furniture rather than show it in the old place.
                let house = if self.preview.edit.is_some() {
                    &self.preview.house
                } else {
                    &self.house
                };
                session.show(
                    &self.draft,
                    &self.plan,
                    self.lifted,
                    self.ready,
                    route,
                    house.as_deref(),
                );
                self.editing = Some(session);
            } else {
                self.editing = Some(session);
                self.close();
            }
            return;
        }
        let scheduled = self
            .auto_lift
            .first()
            .copied()
            .zip(menu::world_ms())
            .is_some_and(|(at, t)| t >= at);
        if scheduled && self.ready {
            self.auto_lift.remove(0);
            self.roof(props, now, true);
            return;
        }
        if !can_use || !self.ready {
            self.withdraw();
            return;
        }
        shopprompt::offer(Architect, Some((d, "Hold Y   Design mansion".to_owned())));
        self.prompt = true;
        if !shopprompt::pressed(Architect) {
            return;
        }
        if self.protected {
            menu::status("Design preserved. This version cannot open it.");
            return;
        }
        if ui::open_architect() {
            self.withdraw();
            let mut session = Session::open(me, crate::shoplayout::generation());
            session.tell_roof(&self.draft, &mut self.roof_told);
            session.model = self.partial();
            tracing::info!("architect: desk editor opened");
            if !self.lifted {
                self.roof(props, now, false);
            }
            session.show(
                &self.draft,
                &self.plan,
                self.lifted,
                self.ready,
                self.flights.view(self.draft.level()),
                self.house.as_deref(),
            );
            self.editing = Some(session);
        }
    }

    pub(super) fn close(&mut self) {
        self.withdraw();
        if self.editing.take().is_some() {
            ui::architect_overlay::publish(None);
            ui::close_architect();
            tracing::info!("architect: desk editor closed");
            if let Some(text) = super::house::hint() {
                menu::status(&text);
            }
        }
    }

    fn roof(&mut self, props: &mut Vec<Prop>, now: u64, scripted: bool) {
        self.retry_at = now + 1500;
        self.retried = false;
        self.withdraw();
        self.lifted = !self.lifted;
        self.sync(props, now);
        tracing::info!(
            "architect: roof lifted {} (scripted {scripted})",
            self.lifted
        );
    }

    fn point(&mut self, session: &mut Session, props: &mut Vec<Prop>, now: u64) {
        if self.preview.update_view(
            &self.flights,
            &mut self.builder,
            self.site,
            &self.draft,
            &self.plan,
            session.drawing.as_mut(),
            now,
        ) {
            self.sync(props, now);
        }
    }

    fn update(&mut self, session: &mut Session, key: ui::Input, props: &mut Vec<Prop>, now: u64) {
        let mut revision = Revision::Edit;
        let mut next;
        let mut expose = None;
        let row = self.draft.field(session.cursor);
        let action;
        if let Some(drawing) = session.drawing.as_mut() {
            match drawing.input(&self.draft.current, key) {
                draw::Action::Exit => {
                    session.drawing = None;
                    tracing::info!("architect: drawing false");
                    return;
                }
                draw::Action::Stay => return,
                command @ (draw::Action::Undo | draw::Action::Redo) => {
                    revision = if matches!(command, draw::Action::Undo) {
                        Revision::Undo
                    } else {
                        Revision::Redo
                    };
                    let Some(target) = session.target(revision) else {
                        if let Some(d) = &mut session.drawing {
                            d.rejected(revision.unavailable());
                        }
                        return;
                    };
                    next = target.clone();
                    action = format!("{revision:?}");
                }
                draw::Action::Apply(proposal) => {
                    next = self.draft.clone();
                    next.current = proposal;
                    action = String::from("Draw");
                }
            }
        } else if let Some(choice) = session.confirm {
            if key.back {
                session.confirm = None;
                return;
            }
            if !key.accept {
                return;
            }
            session.confirm = None;
            next = self.draft.clone();
            if choice == Field::Floor {
                if let Err(message) = next.add_floor() {
                    session.warning = Some(message);
                    return;
                }
                action = "AddFloor".into();
            } else {
                next.remove_top();
                action = "RemoveFloor".into();
            }
            expose = Some(true);
        } else {
            let field = session.select(&self.draft, key);
            // The editor's LS edge is independent of the held movement
            // axes. Never let a view toggle apply a room or door change.
            if key.grid
                && field.room_index().is_some()
                && !key.accept
                && !key.catalog
                && !key.store
                && !key.reset
            {
                if session.close_up || self.lifted {
                    session.close_up = !session.close_up;
                }
                return;
            }
            session.adding |= field == Field::Floor && key.catalog;
            // Whether another floor fits is known once the house is resolved.
            if session.adding {
                if let Some(house) = self.house.as_deref() {
                    session.adding = false;
                    match self.draft.next_floor(Some(house)) {
                        Ok(_) => session.confirm = Some(field),
                        // The row already names the rooms.
                        Err(desk::NO_STAIRS) if house.blocked.is_some() => {}
                        Err(why) => session.warning = Some(why),
                    }
                }
                return;
            }
            if field == Field::RemoveFloor && key.accept {
                if self.draft.level() + 1 == self.draft.floors() {
                    session.confirm = Some(field);
                } else {
                    session.warning = Some("Switch to the top floor to remove it.");
                }
                return;
            }
            if key.accept {
                self.facing = None;
                let mut drawing = draw::Drawing::new(&self.draft.current);
                drawing.refresh_fit(&self.plan);
                session.drawing = Some(drawing);
                tracing::info!("architect: drawing true");
                if !self.lifted {
                    self.roof(props, now, false);
                }
                return;
            }
            if key.catalog {
                self.roof(props, now, false);
                self.facing = self.facing.map(|(row, _)| (row, self.lifted));
                return;
            }
            if key.store || key.reset {
                revision = if key.store {
                    Revision::Undo
                } else {
                    Revision::Redo
                };
                let Some(target) = session.target(revision) else {
                    session.warning = Some(revision.unavailable());
                    return;
                };
                next = target.clone();
                action = format!("{revision:?}");
            } else if key.select != 0 {
                if field == Field::View {
                    session.angle =
                        (session.angle as i64 + i64::from(key.select)).rem_euclid(4) as usize;
                    return;
                }
                let shut = self.house.as_deref().is_some_and(|h| h.space.shut);
                if field == Field::Bays && shut {
                    session.warning = Some(desk::NO_GARAGE);
                    return;
                }
                next = self.draft.clone();
                if let Err(e) = next.change(field, key.select) {
                    session.warning = Some(desk::reason(e));
                    return;
                }
                if field == Field::Floor {
                    revision = Revision::Browse;
                }
                action = format!("{field:?}");
            } else {
                return;
            }
            expose = match field {
                Field::Room(_)
                | Field::Floor
                | Field::Stair
                | Field::Opening(_)
                | Field::FrontPosition
                | Field::GardenPosition
                | Field::GaragePosition => Some(true),
                _ => None,
            };
        }
        // Enter on an unchanged room must preserve the redo stack.
        if next == self.draft {
            return;
        }
        // Validate the full proposal before touching the room maker or undo history.
        let prepared = (if next.floors() > 1 {
            next.current.check_landing()
        } else {
            Ok(())
        })
        .and_then(|_| next.current.plan())
        .map_err(desk::reason)
        .and_then(|p| {
            let flights = Flights::prepare(&next, &p, Some(&self.flights))?;
            if !model::fits(&p) {
                return Err(MODEL_TOO_LARGE);
            }
            Ok((p, flights))
        });
        let (plan, flights) = match prepared {
            Ok(q) => q,
            Err(message) => {
                if let Some(d) = session.drawing.as_mut() {
                    d.rejected(message);
                } else {
                    session.warning = Some(message);
                }
                tracing::warn!("architect: rejected {action} {message}");
                return;
            }
        };
        if !remember(&next, session.generation) {
            session.warning = Some("Waiting for your game save.");
            return;
        }
        let previous = std::mem::replace(&mut self.draft, next);
        if revision != Revision::Edit
            && session.drawing.is_some()
            && (previous.current.house != self.draft.current.house
                || previous.level() != self.draft.level()
                || previous.index != self.draft.index)
        {
            session.drawing = Some(draw::Drawing::new(&self.draft.current));
        }
        if let Some(drawing) = &mut session.drawing {
            drawing.refresh_fit(&plan);
        }
        session.record(revision, previous);
        let row = if action == "RemoveFloor" {
            Field::Floor
        } else {
            row
        };
        session.cursor = self.draft.row(row).unwrap_or(session.cursor);
        session.select(&self.draft, ui::Input::default());
        session.tell_roof(&self.draft, &mut self.roof_told);
        self.lifted = expose.unwrap_or(self.lifted);
        self.plan = plan;
        self.flights = flights;
        // The proposal stays on the table until the house of the drawing is
        // resolved, which has happened already if nothing else changed.
        if let Some(shown) = self.preview.views.take() {
            self.views = shown;
        }
        self.preview = Preview::default();
        self.house = None;
        // What was drawn stands on the table already.
        self.raise_at = match session.drawing {
            Some(_) => now,
            None => now + QUIET,
        };
        self.retry_at = now + 1500;
        self.retried = false;
        self.sync(props, now);
        self.raise(props, now);
        tracing::info!(
            "architect: edit {action} rows {} parts {} lifted {}",
            self.draft.rooms(),
            self.views.open.len(),
            self.lifted
        );
        for (i, room) in self.plan.rooms.iter().enumerate() {
            tracing::info!(
                "architect: room {} floor {:?} {:?} {:?} door {:?}",
                i + 1,
                room.floor.min,
                room.floor.max,
                room.spec.kind,
                self.draft.current.rooms[i].door_edge
            );
        }
    }

    fn camera_view(&self) -> Option<CameraView> {
        let session = self.editing.as_ref()?;
        if let Some(d) = &session.drawing {
            let close = d.looked_at().and_then(|i| {
                let pose = model::room_view(&self.plan, i)?;
                Some(CameraView::Room(i, pose))
            });
            // Every press builds the room again. The camera waits only once.
            let close = close.filter(|&v| self.ready || self.camera == Some(v));
            return Some(close.unwrap_or(CameraView::Preset(1)));
        }
        if let Some(view) = self.facing_view() {
            return Some(view);
        }
        if self.lifted
            && let Some(index) = session.focused_room(&self.draft)
        {
            let Some(pose) = model::room_view(&self.plan, index) else {
                return Some(CameraView::Preset(1));
            };
            let view = CameraView::Room(index, pose);
            // Changing furniture can rebuild the same room. Keep its
            // framing stable, but don't enter a new close-up until ready.
            if self.ready || self.camera == Some(view) {
                return Some(view);
            }
        }
        if session.angle == 0 && self.lifted && self.draft.level() > 0 {
            return Some(CameraView::Upper([self.plan.bounds, self.plan.house]));
        }
        Some(CameraView::Preset(session.angle))
    }

    /// Called only from the prop maker thread. Keep the player's body and
    /// normal camera intact, including when an outside survey owns the view.
    pub(super) unsafe fn camera(image: usize, s: &mut super::Rooms) {
        if s.shots.is_some() {
            return;
        }
        let Some(office) = s.office.as_ref() else {
            return;
        };
        let view = office.camera_view();
        if view == office.camera {
            return;
        }
        let site = office.site;
        let whole = |v| matches!(v, Some(CameraView::Upper(_) | CameraView::Preset(0)));
        let refit = whole(office.camera) && whole(view);
        if let Some(frame) = view {
            if office.camera.is_none() && s.cam_on {
                return;
            }
            let (eye, aim, lens) = frame.pose(&office.plan);
            if !unsafe { super::cam_point(image, s, site.point(eye), site.point(aim), lens) } {
                return;
            }
        } else {
            unsafe {
                super::cam_off(image, s);
            }
            if s.cam != 0 {
                unsafe {
                    call(image + super::DESTROY_CAM, &[s.cam as u64, 0]);
                }
                s.cam = 0;
            }
        }
        if let Some(o) = s.office.as_mut() {
            o.camera = view;
        }
        match view {
            Some(CameraView::Room(i, (_, _, lens))) => {
                tracing::info!("architect: close-up room {} fov {lens:.2}", i + 1);
            }
            Some(_) if refit => tracing::info!("architect: reframed whole model"),
            Some(CameraView::Row(row, _)) => {
                let name = if row == Facing::Garden {
                    "garden"
                } else {
                    "style"
                };
                tracing::info!("architect: camera Some({name})");
            }
            Some(CameraView::Upper(_)) => tracing::info!("architect: camera Some(0)"),
            Some(CameraView::Preset(i)) => tracing::info!("architect: camera Some({i})"),
            None => tracing::info!("architect: camera None"),
        }
    }
}

/// # Safety
/// A live office object which has its place, heading and tilt already.
pub(super) unsafe fn pose(image: usize, entity: [u64; 2], p: &Prop) {
    if p.pitch != 0. {
        let r = super::place([p.tilt, p.pitch, p.heading].map(f32::to_radians));
        unsafe {
            call(
                image + super::SET_ENTITY_ROTATION,
                &[entity[0], entity[1], r[0], r[1], 2, 1],
            );
        }
    }
    if (0.0..1.0).contains(&p.office_scale) {
        // SAFETY: The caller vouches for this entity.
        unsafe { super::set_object_scale(image, entity, p.office_scale) };
    }
}

/// # Safety
/// New office object staged below the shop floor. Rotate the solid table
/// before moving it up or a standing customer can get carried onto it.
pub(super) unsafe fn prepare(image: usize, entity: [u64; 2], p: &Prop) {
    if p.model == mm3(DESK) {
        let rot = super::place([0., 0., p.heading.to_radians()]);
        unsafe {
            call(
                image + super::SET_ENTITY_ROTATION,
                &[entity[0], entity[1], rot[0], rot[1], 2, 1],
            );
        }
        return;
    }
    unsafe {
        call(image + COLLISION, &[entity[0], entity[1], 0, 1, 0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desk_aquarium_light_tracks_the_rendered_model_without_frame_work() {
        let site = Site {
            floor: [30., 40., 2.],
            yaw: 90.,
        };
        let mut lamp = DeskLighting::over(Default::default(), LAMP_POWER);
        lamp.last = Some(42);
        let tank = Piece {
            model: mm3(model::TANK),
            at: site.point([0.5, 0.2, 0.85]),
            heading: 90.,
            tilt: 0.,
            pitch: 0.,
            scale: 0.14,
        };
        let desk = Piece {
            model: mm3(DESK),
            ..tank
        };
        let small = Piece {
            scale: 0.07,
            at: [29., 41., 2.9],
            ..tank
        };
        let preview = Preview {
            views: Some(Views {
                open: vec![desk, small, tank, small],
                ..Default::default()
            }),
            ..Default::default()
        };
        lamp.focus(preview.visible(&Views::default(), true));
        let [Some(a), Some(b)] = lamp.tanks else {
            panic!("missing accent")
        };
        assert_eq!(
            a.at,
            [29. + 0.060 * small.scale, 41., 2.9 + 0.228 * small.scale]
        );
        assert_eq!(b.at[0], tank.at[0] + 0.060 * tank.scale);
        assert_eq!(b.at[1], tank.at[1]);
        assert!(b.at[2] < tank.at[2] + 0.333 * tank.scale);
        assert!(b.range < 0.03);
        assert_eq!(b.range, 2. * a.range);
        assert_eq!(b.power, 4. * a.power);
        lamp.focus([desk].iter());
        assert!(lamp.tanks.iter().all(Option::is_none));
        assert_eq!(lamp.last, Some(42));
    }

    #[test]
    fn the_desk_dims_while_the_player_chooses_the_light_and_comes_back() {
        let mut lamp = DeskLighting::over(Default::default(), LAMP_POWER);
        lamp.fade(1.);
        assert_eq!(lamp.share, 1.);
        lamp.choosing = true;
        lamp.fade(0.);
        assert_eq!(lamp.share, 1.);
        // From full to 40 % takes 0.36 s.
        for (seconds, share) in [(0.18, 0.7), (0.12, 0.5), (0.1, 0.4), (5., 0.4)] {
            lamp.fade(seconds);
            assert!((lamp.share - share).abs() < 1e-5, "{}", lamp.share);
        }
        lamp.choosing = false;
        for (seconds, share) in [(0.12, 0.6), (0.3, 1.), (5., 1.)] {
            lamp.fade(seconds);
            assert!((lamp.share - share).abs() < 1e-5, "{}", lamp.share);
        }
    }

    /// A lamp which the player sees in the polished table is a white spot
    /// brighter than the model. Most drawings do not lie in the middle of their
    /// plot, so their lamps don't either.
    #[test]
    fn no_camera_sees_a_lamp_over_the_desk_in_the_table() {
        use super::super::mansiontrial::generated;
        let site = Site {
            floor: [0.; 3],
            yaw: 0.,
        };
        let sizes = [(6, 12), (14, 12), (18, 18), (30, 16), (30, 30), (60, 40)];
        let blank = sizes.into_iter().flat_map(|s| [(s, 0), (s, 3)]);
        let blank = blank.map(|((w, d), bays)| {
            let mut layout = Layout::blank(w, d, Design::default().garage);
            layout.garage.bays = bays;
            vec![layout]
        });
        let drawn = generated().into_iter().map(|(_, layouts)| layouts);
        let mut near = 0;
        for layouts in blank.chain(drawn) {
            for layout in &layouts {
                let plan = layout.plan().unwrap();
                for floors in 1..=3 {
                    let (ground, _) = model::plot(&plan, floors).unwrap();
                    let lamps = [1, floors].map(|n| model::canopy(site, &plan, n).unwrap());
                    for eye in model::eyes(&plan, floors) {
                        for at in lamps.iter().flat_map(|l| l.at) {
                            let [x, y] = model::mirrored(eye, at);
                            // The spot is 5 cm to each side. The table ends
                            // 0.62 m from its middle, and the ground does not.
                            let [a, b] = [ground.min[0], ground.max[0]];
                            assert!(
                                a < x - 0.05 && x + 0.05 < b || y.abs() > 0.67,
                                "{eye:?}: {x} {y} {ground:?}"
                            );
                            near += usize::from(x.abs() > 0.60 && y.abs() < 0.67);
                        }
                    }
                }
            }
        }
        assert!(near > 100, "{near}");
    }

    /// One more lamp lights the terrace, about half as strong as the four light
    /// a roof, and no glass or polished stone shows it to the camera.
    #[test]
    fn a_lamp_over_the_camera_lights_the_garden() {
        for (w, d) in [(6, 12), (18, 18), (30, 30), (60, 40)] {
            let layout = Layout::blank(w, d, Design::default().garage);
            let plan = layout.plan().unwrap();
            let (eye, aim, _) = model::garden_view(&plan).unwrap();
            let lamp = [eye[0], eye[1], eye[2] + FRONT[0]];
            let away: Point = std::array::from_fn(|i| lamp[i] - aim[i]);
            let square: f32 = away.iter().map(|v| v * v).sum();
            let front = FRONT[1] * away[1] / (square * square.sqrt());
            assert!((0.4..0.7).contains(&(front / 1.352)), "{front}");
            // The glass behind the terrace is upright, along the house.
            let [walls, _] = model::heights(&plan, 1).unwrap();
            let glass = (eye[2] + lamp[2]) * 0.5;
            assert!(glass > BASE + 2. * walls, "{glass}");
            let [_, y] = model::mirrored(eye, lamp);
            assert!(y > 0.67, "{y}");
        }
    }

    #[test]
    fn lamps_over_the_desk_light_the_house_evenly() {
        let site = Site {
            floor: [0.; 3],
            yaw: 0.,
        };
        let sizes = [(6, 12), (14, 12), (18, 18), (30, 16), (30, 30), (60, 40)];
        for ((w, d), bays) in sizes.into_iter().flat_map(|s| [(s, 0), (s, 3)]) {
            for (floors, upstairs) in [(1, false), (2, true), (3, false)] {
                let mut layout = Layout::blank(w, d, Design::default().garage);
                layout.garage.bays = bays;
                layout.upstairs = upstairs;
                let plan = layout.plan().unwrap();
                let lamps = model::canopy(site, &plan, floors).unwrap();
                let light = |p: Point, n: Point| -> f32 {
                    let one = |at: &Point| {
                        let to: Point = std::array::from_fn(|i| at[i] - p[i]);
                        let away = to.iter().map(|v| v * v).sum::<f32>();
                        let straight: f32 = (0..3).map(|i| to[i] * n[i]).sum();
                        straight.max(0.) / (away * away.sqrt())
                    };
                    lamps.at.iter().map(one).sum::<f32>() * lamps.share
                };
                let house = model::footprint(&plan).unwrap();
                let middle = house.center();
                let top = lamps.at[0][2] - 0.79;
                let roof = light([middle[0], middle[1], top], [0., 0., 1.]);
                // As one lamp of full power 0.86 m over it.
                assert!((roof - 1.352).abs() < 0.002, "{roof}");
                let mut spread = [f32::MAX, 0.];
                for i in 0..=6 {
                    for j in 0..=6 {
                        let t = [i, j].map(|v| v as f32 / 6.);
                        let p = [0, 1].map(|k| house.min[k] + (house.max[k] - house.min[k]) * t[k]);
                        let e = light([p[0], p[1], top], [0., 0., 1.]) / roof;
                        spread = [spread[0].min(e), spread[1].max(e)];
                    }
                }
                let wall =
                    |y: f32, out: f32| light([middle[0], y, top - 0.08], [0., out, 0.]) / roof;
                let walls = [wall(house.min[1], -1.), wall(house.max[1], 1.)];
                assert!(
                    spread[0] > 0.8 && spread[1] < 1.3,
                    "{w}x{d} {bays} {spread:?}"
                );
                assert!(walls.iter().all(|&e| e > 0.2), "{w}x{d} {bays} {walls:?}");
            }
        }
    }

    #[test]
    fn the_garden_and_the_style_are_seen_from_their_own_side() {
        let mut o = test_office();
        o.lifted = true;
        o.ready = true;
        let mut session = Session::open([1, 2], 3);
        session.angle = 2;
        session.cursor = o.draft.row(Field::Light).unwrap();
        o.editing = Some(session);
        let mut props = Vec::new();
        let key = |o: &mut Office, key: ui::Input, now: u64| {
            let mut session = o.editing.take().unwrap();
            let mut props = Vec::new();
            o.update(&mut session, key, &mut props, now);
            o.editing = Some(session);
        };
        let step = |department| ui::Input {
            department,
            ..Default::default()
        };
        let roof = ui::Input {
            catalog: true,
            ..Default::default()
        };
        let faces =
            |o: &Office, row| matches!(o.camera_view(), Some(CameraView::Row(r, _)) if r == row);
        let garden = |o: &Office| faces(o, Facing::Garden);
        let before = Some(CameraView::Preset(2));
        o.face(&mut props, 1000);
        // Passing the row moves nothing.
        key(&mut o, step(1), 1010);
        o.face(&mut props, 1010);
        o.face(&mut props, 1010 + QUIET - 20);
        key(&mut o, step(1), 1010 + QUIET - 10);
        o.face(&mut props, 2000);
        assert!(o.lifted && o.camera_view() == before);
        key(&mut o, step(-1), 2010);
        o.face(&mut props, 2010);
        assert!(o.lifted);
        o.face(&mut props, 2010 + QUIET);
        assert!(!o.lifted && garden(&o));
        // A garden is chosen in this view.
        let right = ui::Input {
            select: 1,
            ..Default::default()
        };
        key(&mut o, right, 2500);
        o.face(&mut props, 2500);
        assert!(!o.lifted && garden(&o));
        // The roof comes off again behind that row, and the camera goes back.
        key(&mut o, step(-1), 3000);
        for now in [3000, 3000 + QUIET] {
            o.face(&mut props, now);
        }
        assert!(o.lifted && o.camera_view() == before);
        // The player's own press on the roof holds.
        key(&mut o, roof, 4000);
        assert!(!o.lifted);
        key(&mut o, step(1), 4000);
        for now in [4000, 4000 + QUIET] {
            o.face(&mut props, now);
        }
        assert!(!o.lifted && garden(&o));
        key(&mut o, roof, 5000);
        assert!(o.lifted && garden(&o));
        key(&mut o, step(1), 5000);
        for now in [5000, 5000 + QUIET] {
            o.face(&mut props, now);
        }
        assert!(o.lifted && o.camera_view() == before);
        // A style is seen without the roof, whether it was off before or not.
        let rows = [Field::Style, Field::Garden].map(|f| o.draft.row(f).unwrap() as i32);
        let mut now = 6000;
        for lifted in [false, true] {
            if o.lifted != lifted {
                key(&mut o, roof, now);
            }
            let after = rows[1] + 1;
            for (to, row) in [(rows[0], Facing::Style), (rows[1], Facing::Garden)] {
                let from = o.editing.as_ref().unwrap().cursor as i32;
                for _ in 0..(to - from).abs() {
                    key(&mut o, step((to - from).signum()), now);
                }
                o.face(&mut props, now);
                o.face(&mut props, now + QUIET);
                assert!(faces(&o, row) && o.lifted == (row == Facing::Style));
                now += 1000;
            }
            key(&mut o, step(after - rows[1]), now);
            o.face(&mut props, now);
            o.face(&mut props, now + QUIET);
            assert!(o.lifted == lifted && o.camera_view() == before);
            now += 1000;
        }
        // Drawing needs the open floor.
        key(&mut o, roof, now);
        key(&mut o, step(-1), now);
        o.face(&mut props, now);
        o.face(&mut props, now + QUIET);
        let draw = ui::Input {
            accept: true,
            ..Default::default()
        };
        key(&mut o, draw, now + 1000);
        o.face(&mut props, now + 1000);
        o.face(&mut props, now + 1000 + QUIET);
        assert!(o.lifted && o.camera_view() == Some(CameraView::Preset(1)));
    }

    #[test]
    fn desk_aquarium_wash_reaches_the_front_but_stops_before_the_stone() {
        let site = Site {
            floor: [30., 40., 2.],
            yaw: 37.,
        };
        let mut lamp = DeskLighting::over(Default::default(), LAMP_POWER);
        for turn in [0., 90., 180., 270.] {
            for scale in [0.07, 0.14] {
                let tank = Piece {
                    model: mm3(model::TANK),
                    at: site.point([0.5, 0.2, 0.85]),
                    heading: site.yaw + turn,
                    tilt: 0.,
                    pitch: 0.,
                    scale,
                };
                lamp.focus(std::iter::once(&tank));
                let [Some(light), None] = lamp.tanks else {
                    panic!("expected one accent")
                };
                // Undo both rotations in the tank's frame. Recover the
                // unscaled distances to the measured faces of the glass.
                let (s, c) = tank.heading.to_radians().sin_cos();
                let [dx, dy, dz] = std::array::from_fn(|i| (light.at[i] - tank.at[i]) / scale);
                let y = dy * c - dx * s;
                let radius = light.range / scale;
                assert!((dx * c + dy * s).abs() < 0.001);
                assert!((-0.070..-0.050).contains(&y));
                assert!((0.21..0.24).contains(&dz));
                assert!(0.167 + y < radius && y + radius < 0.167 - 0.02);
                assert!(dz - radius > 0.02);
                // Even the nearest pane receives less peak intensity
                // than the old rear light sent toward the front glass.
                let nearest = (0.167 + y).min(0.333 - dz) * scale;
                assert!(light.power > 0. && light.power / nearest.powi(2) < 30. / 0.443f32.powi(2));
            }
        }
    }

    #[test]
    fn cached_flights_follow_floor_selection_and_an_unsaved_preview() {
        use super::super::mansionplan::{
            Finish, Rect, Room, RoomDoor, RoomId, RoomSpec, Row, Side,
            edit::{Edge, Placement},
        };
        let mut d = Draft::default();
        d.add_floor().unwrap();
        let plan = d.current.plan().unwrap();
        let original = Flights::prepare(&d, &plan, None).unwrap();
        let mut edited = d.clone();
        edited.current.rooms.push(Placement {
            room: Room {
                id: RoomId {
                    side: Side::Right,
                    pair: 0,
                    row: Row::Front,
                },
                floor: Rect::between([1., 4.], [6., 9.]),
                spec: RoomSpec {
                    kind: RoomKind::Library,
                    door: RoomDoor::Single,
                    finish: Finish::Oak,
                },
            },
            door_edge: Edge::Right,
            offset_m: 0.,
            choice: Default::default(),
        });
        let second = edited.current.plan().unwrap();
        let side = |end: Option<Rect>| {
            if end.unwrap().center()[0] < 0. {
                Side::Left
            } else {
                Side::Right
            }
        };
        let provisional = original.with_plan(1, &second).unwrap().down;
        assert_eq!(side(provisional), Side::Left);
        assert_eq!(side(original.view(1).unwrap().down), Side::Right);
        let confirmed = Flights::prepare(&edited, &second, Some(&original)).unwrap();
        let mut switched = edited.clone();
        switched.change(Field::Floor, -1).unwrap();
        let ground = switched.current.plan().unwrap();
        let cached = Flights::prepare(&switched, &ground, Some(&confirmed)).unwrap();
        assert_eq!(cached.found, confirmed.found);
        assert_eq!(side(cached.view(0).unwrap().up), Side::Left);
        let saved = save::read(&save::lines(&switched)).unwrap();
        let reopened = Flights::prepare(&saved, &ground, None).unwrap();
        assert_eq!(reopened.found, cached.found);
        // The side the player chose replaces the last answer.
        let mut chosen = d.clone();
        chosen.change(Field::Stair, 1).unwrap();
        assert_eq!(chosen.current.choice.stair, Some(Side::Left));
        let left = Flights::prepare(&chosen, &plan, Some(&original)).unwrap();
        assert_eq!(side(left.view(1).unwrap().down), Side::Left);
    }

    #[test]
    fn unknown_draft_records_survive_a_story_save() {
        let rows = vec![
            "pm_architect 2 plan 5".to_string(),
            "s amount 0".to_string(),
        ];
        let records = Records::import(&rows);
        assert!(records.protected);
        assert_eq!(records.lines, rows[..1]);
        assert!(!Records::import(&[]).protected);
        assert!(!Records::import(&save::lines(&Draft::default())).protected);
    }
    #[test]
    fn full_scale_trial_never_substitutes_just_the_ground_or_a_protected_copy() {
        let mut d = Draft::default();
        let mut snapshot = Records::import(&save::lines(&d));
        assert_eq!(trial_plans(&snapshot, Some(false)).unwrap().len(), 1);
        assert!(trial_plans(&snapshot, Some(true)).is_err());
        snapshot.protected = true;
        assert!(trial_plans(&snapshot, Some(false)).is_err());
        assert!(trial_plans(&snapshot, Some(true)).is_err());
        d.add_floor().unwrap();
        for selected in [1, 0] {
            if selected == 0 {
                d.change(Field::Floor, -1).unwrap();
            }
            let snapshot = Records::import(&save::lines(&d));
            assert!(trial_plans(&snapshot, Some(false)).is_err_and(|e| e.contains("2 floors")));
            let levels = trial_plans(&snapshot, Some(true)).unwrap();
            assert_eq!(levels.len(), 2);
            assert!(!levels[0].doors.is_empty());
            assert!(levels[1].doors.is_empty());
        }
    }

    #[test]
    fn retired_parts_only_retry_at_their_original_site_on_the_owner_thread() {
        let mut part = Retiring {
            entity: [15, 23],
            model: 42,
            at: [100., 0., 1.],
            owner: 7,
            since: 10,
            retries: 0,
        };
        assert!(!part.due(7, 1709));
        assert!(!part.due(6, 1710));
        assert!(part.due(7, 1710));
        part.retries += 1;
        assert!(!part.due(7, 1750));
        assert!(part.due(7, 2710));
        part.retries += 1;
        assert!(!part.due(7, 3050));
        assert!(part.matches([100.001, 0., 1.]));
        assert!(!part.matches([100., 0., 1.2]));
    }
    #[test]
    fn sealed_off_floor_is_blocked_before_apply_and_clears_on_correction() {
        let site = Site {
            floor: [0.; 3],
            yaw: 160.,
        };
        let draft = Draft::default();
        let layout = &draft.current;
        let plan = layout.plan().unwrap();
        let mut view = Preview::default();
        let mut drawing = draw::Drawing::new(layout);
        let key = |select, department, accept| ui::Input {
            select,
            department,
            accept,
            ..Default::default()
        };
        // A full-width room with only one door would block the route to
        // the garden. The quick geometry check alone accepts its footprint.
        drawing.input(layout, key(-6, 0, true));
        drawing.input(layout, key(28, -4, false));
        assert_eq!(drawing.cursor(), [14., 8.]);
        assert!(drawing.model_edit(layout).is_some());
        view.update(site, &draft, &plan, Some(&mut drawing), 10);
        view.update(site, &draft, &plan, Some(&mut drawing), 359);
        assert!(drawing.hint(layout, false).3);
        view.update(site, &draft, &plan, Some(&mut drawing), 360);
        let (_, message, _, ok) = drawing.hint(layout, false);
        assert!(!ok);
        assert!(message.contains("clear route"));
        assert!(view.views.is_none());
        assert_eq!(view.pins.len(), 4);
        view.update(site, &draft, &plan, Some(&mut drawing), 400);
        assert!(view.due.is_none());
        assert!(!drawing.hint(layout, false).3);
        // Open the right side back up without restarting the drawing.
        drawing.input(layout, key(-20, 0, false));
        assert!(drawing.hint(layout, false).3);
        view.update(site, &draft, &plan, Some(&mut drawing), 420);
        view.update(site, &draft, &plan, Some(&mut drawing), 770);
        assert!(view.views.is_some() && drawing.hint(layout, false).3);
        assert_eq!(draft, Draft::default());
    }

    #[test]
    fn tentative_room_waits_for_still_cursor_and_matches_apply_without_mutating_draft() {
        let site = Site {
            floor: [0.; 3],
            yaw: 160.,
        };
        let draft = Draft::default();
        let layout = &draft.current;
        let plan = layout.plan().unwrap();
        let build = |l: &Layout| {
            let house = shown(std::slice::from_ref(l));
            model::views(site, &l.plan().unwrap(), 0, &house).unwrap()
        };
        let original = build(layout);
        let mut view = Preview::default();
        let mut d = draw::Drawing::new(layout);
        let accept = || ui::Input {
            accept: true,
            ..Default::default()
        };
        d.input(layout, accept());
        d.input(
            layout,
            ui::Input {
                select: 1,
                turn: 1.,
                ..Default::default()
            },
        );
        d.input(
            layout,
            ui::Input {
                department: -1,
                turn: 1.,
                ..Default::default()
            },
        );
        assert!(view.update(site, &draft, &plan, Some(&mut d), 100));
        assert_eq!(view.pins.len(), 4);
        assert!(!view.update(site, &draft, &plan, Some(&mut d), 449));
        assert!(view.views.is_none());
        assert!(view.update(site, &draft, &plan, Some(&mut d), 450));
        assert!(!view.update(site, &draft, &plan, Some(&mut d), 1500));
        let proposed = view.views.as_ref().unwrap();
        assert_ne!(proposed, &original);
        assert!(view.visible(&original, true).count() <= LIMIT);
        let mut copy = d.clone();
        let draw::Action::Apply(next) = copy.input(layout, accept()) else {
            panic!("valid room");
        };
        assert_eq!(*proposed, build(&next));
        // The old walls must disappear before the next valid proposal settles.
        d.input(
            layout,
            ui::Input {
                select: 1,
                ..Default::default()
            },
        );
        assert!(view.update(site, &draft, &plan, Some(&mut d), 1510));
        assert_eq!(view.due, Some(1860));
        assert!(view.views.is_none());
        assert_eq!(view.pins.len(), 4);
        d.input(
            layout,
            ui::Input {
                back: true,
                ..Default::default()
            },
        );
        assert!(view.update(site, &draft, &plan, Some(&mut d), 1600));
        assert!(view.views.is_none());
        assert!(view.update(site, &draft, &plan, None, 1700));
        assert!(view.visible(&original, false).eq(original.whole.iter()));
        assert_eq!(draft, Draft::default());
    }

    #[test]
    fn physical_model_stays_on_the_desk() {
        let site = Site::parse("-1316.56,2902.54,10.42,90").unwrap();
        let design = Design {
            roof: Roof::Flat,
            ..Design::default()
        };
        let plan = design.plan().unwrap();
        let house = shown(&[Layout::from_design(&design).unwrap()]);
        let views = model::views(site, &plan, 0, &house).unwrap();
        for ps in [&views.open, &views.whole] {
            assert!(ps.len() <= LIMIT - 4);
            for (i, p) in ps.iter().enumerate() {
                assert_eq!(site.distance(p.at), 0.);
                assert!(p.at[2] >= site.floor[2] && p.at[2] < site.floor[2] + 1.25);
                assert!(!ps[..i].contains(p));
            }
        }
        // The roof is only on the whole house.
        assert!(views.whole.iter().any(|p| !views.open.contains(p)));
        assert!(Site::parse("NaN,0,0,0").is_none());
    }
    fn test_office() -> Office {
        let site = Site {
            floor: [0.; 3],
            yaw: 0.,
        };
        let design = Design {
            roof: Roof::Flat,
            ..Design::default()
        };
        let plan = design.plan().unwrap();
        let layout = Layout::from_design(&design).unwrap();
        let house = shown(std::slice::from_ref(&layout));
        let views = model::views(site, &plan, 0, &house).unwrap();
        Office {
            site,
            interior: 1,
            draft: Draft {
                current: layout,
                ..Draft::default()
            },
            slot: None,
            protected: false,
            editing: None,
            camera: None,
            plan,
            preview: Preview::default(),
            flights: Flights::default(),
            builder: Builder::default(),
            house: Some(Arc::new(house)),
            raise_at: 0,
            views,
            active: true,
            ready: false,
            lifted: false,
            facing: None,
            face_at: 0,
            roof_told: [false; 3],
            prompt: false,
            auto_lift: Vec::new(),
            files: Vec::new(),
            lights: Vec::new(),
            retiring: Vec::new(),
            sizes: Sizes::default(),
            retry_at: 0,
            retried: false,
            outside_since: None,
            check_at: 0,
        }
    }

    #[test]
    fn a_piece_at_the_wrong_size_leaves_and_counts_as_failed() {
        let mut o = test_office();
        let mut props = Vec::new();
        o.sync(&mut props, 0);
        for (p, n) in props.iter_mut().zip(1..) {
            (p.state, p.entity) = (PropState::Made, [9, n]);
        }
        let all = props.len();
        o.ready = true;
        o.remove(&mut props, &[], 50);
        assert!(o.ready);
        o.remove(&mut props, &[20], 50);
        assert!(!o.ready);
        assert_eq!((props[20].until, o.retiring[0].entity), (50, [9, 21]));
        let wanted = Piece::of(&props[20]);
        let there = |props: &[Prop], state| {
            let on = props.iter().filter(|p| p.until > 50 && p.state == state);
            on.count()
        };
        assert_eq!(there(&props, PropState::Made), all - 1);
        assert_eq!(there(&props, PropState::Failed), 1);
        // The gap stays. Only the one retry of a model asks for it again.
        o.sync(&mut props, 60);
        assert_eq!(there(&props, PropState::Asked), 0);
        props.retain(|p| p.state != PropState::Failed);
        o.sync(&mut props, 70);
        let again: Vec<_> = props
            .iter()
            .filter(|p| p.state == PropState::Asked)
            .collect();
        assert!(again.len() == 1 && wanted.matches(again[0]));
    }

    #[test]
    fn a_piece_which_does_not_come_never_holds_the_desk() {
        let mut o = test_office();
        let mut props = Vec::new();
        o.sync(&mut props, 0);
        let need = props.len();
        for (p, n) in props.iter_mut().zip(1..) {
            (p.state, p.entity) = (PropState::Made, [9, n]);
        }
        assert!(Standing::of(&props, 50).settled(need));
        // One which is still being made may come any moment.
        props[20].state = PropState::Making;
        assert!(!Standing::of(&props, 50).settled(need));
        // After 6 s it leaves a gap, and nobody asks for a second one.
        props[20].state = PropState::Late;
        let on = Standing::of(&props, 50);
        assert!(on.settled(need) && !on.retry() && !on.no_desk);
        // The failed ones are asked for together, once no other can fail.
        props[21].state = PropState::Failed;
        props[22].state = PropState::Making;
        assert!(!Standing::of(&props, 50).retry());
        props[22].state = PropState::Failed;
        let on = Standing::of(&props, 50);
        assert_eq!((on.made, on.late, on.failed), (need - 3, 1, 2));
        assert!(on.retry() && on.settled(need));

        // Pieces of the last floor: only one which stands there or is still
        // waiting to be asked for keeps the new one back.
        for (state, holds) in [
            (PropState::Making, false),
            (PropState::Late, false),
            (PropState::Failed, false),
            (PropState::Made, true),
            (PropState::Asked, true),
        ] {
            let mut last = Piece::of(&props[30]).make(10);
            (last.state, last.until) = (state, 40);
            props.push(last);
            assert_eq!(Standing::of(&props, 50).settled(need), !holds, "{state:?}");
            props.pop();
        }

        // Without a table there is nothing to stand on.
        let desk = props.iter().position(|p| p.model == mm3(DESK)).unwrap();
        props[desk].state = PropState::Failed;
        assert!(Standing::of(&props, 50).no_desk);
    }

    #[test]
    fn a_lost_piece_gets_the_object_which_the_game_made_for_it() {
        let task = [0x7000_0000_1000_u64, 0];
        let mut o = test_office();
        let mut props = Vec::new();
        o.sync(&mut props, 0);
        props.truncate(8);
        for (i, p) in props.iter_mut().enumerate() {
            (p.state, p.thread, p.since) = (PropState::Making, 6, 100);
            p.task = task.as_ptr() as usize;
            (p.model, p.at) = (7, [i as f32 * 0.03, 0., 0.8]);
        }
        // The type of a good task is in the Native module.
        assert!(!lost(&props[0], 0x7000_0000_0000));
        assert!(lost(&props[0], 0x7100_0000_0000));
        props[0].task = 0;
        assert!(lost(&props[0], 0x7000_0000_0000));
        props[0].office = false;
        assert!(!lost(&props[0], 0x7100_0000_0000));
        props[0].office = true;
        assert!(!give_up(&props[0], 100 + LOST) && give_up(&props[0], 101 + LOST));

        // Pieces 0 to 2 are lost. Every piece waits 3 m under its place, and a
        // tall one has its origin higher up.
        let below = |i: usize, z: f32| ([9, 90 + i as u64], 7, [i as f32 * 0.03, 0.001, z]);
        let there = [
            below(2, -2.2),
            below(1, 0.4),
            below(5, -2.2),
            below(0, -2.2),
        ];
        let all = [0, 1, 2];
        // While others of this model are being made nobody can tell them apart.
        assert_eq!(claim(&mut props, &all, &there, &[]), 0);
        for p in &mut props[3..] {
            p.state = PropState::Made;
        }
        props[5].entity = [9, 95];
        // One which was just deleted may be there for a moment.
        assert_eq!(claim(&mut props, &all, &there, &[([9, 90], 7, 90)]), 2);
        assert_eq!(props[0].entity, [0; 2]);
        assert_eq!([props[1].entity, props[2].entity], [[9, 91], [9, 92]]);
        // It has one now, so it is not lost any more.
        assert!(!lost(&props[1], 0x7100_0000_0000));
        // Nothing of another model or place is taken.
        let mut other = [below(3, -2.2), below(0, -2.2)];
        other[1].1 = 8;
        assert_eq!(claim(&mut props, &[0], &other, &[]), 0);
        // Two pieces never share an object.
        props[1].entity = [0; 2];
        props[1].at = props[0].at;
        assert_eq!(claim(&mut props, &[0, 1], &[below(0, -2.2)], &[]), 1);
    }

    #[test]
    fn room_close_up_follows_the_desk_without_editing_the_draft_or_preset() {
        let mut office = test_office();
        let mut session = Session::open([1, 2], 3);
        session.angle = 2;
        session.record(Revision::Undo, Draft::default());
        let count = office.draft.rooms();
        session.cursor = office.draft.floor_row() - count * 2;
        office.editing = Some(session);
        let original = office.draft.clone();
        let views = office.views.clone();
        let toggle = ui::Input {
            grid: true,
            ..Default::default()
        };
        let step = |department| ui::Input {
            department,
            ..Default::default()
        };
        let send = |office: &mut Office, key| {
            let mut session = office.editing.take().unwrap();
            let mut props = Vec::new();
            office.update(&mut session, key, &mut props, 10);
            assert!(props.is_empty());
            office.editing = Some(session);
            office.camera_view()
        };
        let ordinary = Some(CameraView::Preset(2));
        office.ready = true;
        assert_eq!(send(&mut office, toggle), ordinary);
        office.lifted = true;
        office.ready = false;
        assert_eq!(send(&mut office, toggle), ordinary);
        // The press counts, the camera waits for the model.
        office.ready = true;
        assert!(matches!(office.camera_view(), Some(CameraView::Room(0, _))));
        assert_eq!(send(&mut office, toggle), ordinary);
        assert_eq!(send(&mut office, step(1)), ordinary);
        let detail = send(&mut office, toggle);
        assert!(matches!(detail, Some(CameraView::Room(1, _))));
        assert_eq!(send(&mut office, ui::Input::default()), detail);
        office.camera = detail;
        office.ready = false;
        assert_eq!(office.camera_view(), detail);
        office.ready = true;
        assert!(matches!(
            send(&mut office, step(-1)),
            Some(CameraView::Room(0, _))
        ));
        assert_eq!(send(&mut office, step(count as i32 + 1)), detail);
        assert_eq!(send(&mut office, toggle), ordinary);
        assert_eq!(send(&mut office, toggle), detail);
        assert_eq!(send(&mut office, step(count as i32 - 1)), ordinary);
        assert_eq!(send(&mut office, step(-1)), ordinary);
        assert_eq!(office.draft, original);
        assert_eq!(office.views, views);
        assert!(office.ready && office.lifted);
        let session = office.editing.take().unwrap();
        assert_eq!(session.target(Revision::Redo), Some(&Draft::default()));
        assert!(session.target(Revision::Undo).is_none());
        assert_eq!(office.camera_view(), None);
    }

    #[test]
    fn the_last_set_stays_on_the_table_until_the_next_one_is_there() {
        let o = test_office();
        let draft = o.draft.clone();
        let mut rooms = draft.current.rooms.iter();
        let room = rooms
            .position(|p| p.room.spec.kind == RoomKind::Living)
            .unwrap();
        let mut d = draw::Drawing::new(&draft.current);
        d.look(&draft.current, draft.current.rooms[room].room.floor);
        let key = |select, department, accept| ui::Input {
            select,
            department,
            accept,
            ..Default::default()
        };
        d.input(&draft.current, key(0, 0, true));
        d.input(&draft.current, key(0, -4, false));
        assert_eq!(d.set_of(), Some(room));
        let mut view = Preview::default();
        let mut now = 0;
        let mut seen: Vec<Vec<Piece>> = Vec::new();
        for press in 0..3 {
            d.input(&draft.current, key(1, 0, false));
            let on = |v: &Preview| v.views.as_ref().map(|v| v.open.clone());
            assert!(!view.update(o.site, &draft, &o.plan, Some(&mut d), now));
            assert_eq!(on(&view), seen.last().cloned());
            assert!(view.house.is_none());
            now += QUIET;
            assert!(view.update(o.site, &draft, &o.plan, Some(&mut d), now));
            assert!(view.house.is_some());
            let new = on(&view).unwrap();
            assert!(!seen.contains(&new) && new != o.views.open, "{press}");
            seen.push(new);
        }
        // Back on its own set, the house of the drawing is on the table again.
        d.input(&draft.current, key(1, 0, false));
        assert!(view.update(o.site, &draft, &o.plan, Some(&mut d), now));
        assert!(view.views.is_none());
        // Between other walls nothing old stays.
        d.input(&draft.current, key(1, 0, false));
        view.update(o.site, &draft, &o.plan, Some(&mut d), now);
        now += QUIET;
        view.update(o.site, &draft, &o.plan, Some(&mut d), now);
        assert!(view.views.is_some());
        d.input(&draft.current, key(0, -3, false));
        d.input(&draft.current, key(1, 0, false));
        assert!(view.update(o.site, &draft, &o.plan, Some(&mut d), now));
        assert!(view.views.is_none());
    }

    #[test]
    fn the_camera_goes_to_the_room_whose_look_is_being_chosen() {
        let mut o = test_office();
        o.lifted = true;
        o.ready = true;
        let layout = o.draft.current.clone();
        let mut session = Session::open([1, 2], 3);
        session.drawing = Some(draw::Drawing::new(&layout));
        o.editing = Some(session);
        let above = Some(CameraView::Preset(1));
        assert_eq!(o.camera_view(), above);
        let press = |o: &mut Office, key: ui::Input| {
            let d = o.editing.as_mut().unwrap().drawing.as_mut().unwrap();
            d.input(&layout, key);
            o.camera_view()
        };
        let pad = |select, department| ui::Input {
            select,
            department,
            ..Default::default()
        };
        let d = o.editing.as_mut().unwrap().drawing.as_mut().unwrap();
        d.look(&layout, layout.rooms[0].room.floor);
        let accept = ui::Input {
            accept: true,
            ..Default::default()
        };
        assert_eq!(press(&mut o, accept), above);
        // The rows of the look stand together, before the last one.
        let near = press(&mut o, pad(0, -2));
        assert!(matches!(near, Some(CameraView::Room(0, _))));
        assert_eq!(press(&mut o, pad(0, -1)), near);
        assert_eq!(press(&mut o, pad(0, -1)), near);
        // It stays while the room is being built again, but it does not start
        // for a room which is not there yet.
        o.ready = false;
        assert_eq!(press(&mut o, pad(1, 0)), above);
        o.camera = near;
        assert_eq!(press(&mut o, pad(1, 0)), near);
        o.ready = true;
        assert_eq!(press(&mut o, pad(0, 3)), above);
    }

    #[test]
    fn four_quick_presses_give_the_fourth_choice_and_one_model() {
        let mut o = test_office();
        o.lifted = true;
        let mut session = Session::open([1, 2], 3);
        let mut props = Vec::new();
        let right = ui::Input {
            select: 1,
            ..Default::default()
        };
        let whole = |d: &Draft| d.layouts().cloned().collect::<Vec<_>>();
        // Never all the way round to the first choice.
        let choices = [(Field::Garden, 4), (Field::Light, 3), (Field::Bays, 3)];
        let mut now = 1000;
        for (built, (field, presses)) in choices.into_iter().enumerate() {
            session.cursor = o.draft.row(field).unwrap();
            let before = o.draft.clone();
            let mut said = vec![o.draft.describe(field, 0, None).0];
            for press in 1..=presses {
                // The second press found the model being built in the game.
                assert!(press == 1 || !o.ready);
                o.update(&mut session, right, &mut props, now);
                let mut wanted = before.clone();
                for _ in 0..press {
                    wanted.change(field, 1).unwrap();
                }
                assert_eq!(o.draft, wanted, "{field:?} {press}");
                let words = o.draft.describe(field, 0, None).0;
                assert_ne!(said.last(), Some(&words));
                said.push(words);
                for _ in 0..6 {
                    now += 50;
                    o.update(&mut session, ui::Input::default(), &mut props, now);
                    o.raise(&mut props, now);
                }
                assert_eq!(o.builder.jobs, built, "{field:?} {press}");
            }
            now += QUIET;
            o.raise(&mut props, now);
            assert_eq!(o.builder.jobs, built + 1);
            let house = o.builder.wait(&whole(&o.draft));
            o.raise(&mut props, now);
            assert!(o.house.as_ref().is_some_and(|h| Arc::ptr_eq(h, &house)));
            assert_eq!(o.builder.jobs, built + 1);
            let wanted = model::views(o.site, &o.plan, 0, &house).unwrap();
            assert_eq!(o.views, wanted);
            let chosen = whole(&o.draft);
            // One step back for each press.
            for _ in 0..presses {
                assert!(session.target(Revision::Undo).is_some());
                let undo = ui::Input {
                    store: true,
                    ..Default::default()
                };
                o.update(&mut session, undo, &mut props, now);
            }
            assert_eq!(o.draft.current, before.current);
            assert!(session.target(Revision::Undo).is_none());
            for _ in 0..presses {
                let redo = ui::Input {
                    reset: true,
                    ..Default::default()
                };
                o.update(&mut session, redo, &mut props, now);
            }
            assert_eq!(whole(&o.draft), chosen);
            assert_ne!(o.draft, before);
            session = Session::open([1, 2], 3);
            // This drawing was resolved already.
            now += QUIET;
            o.raise(&mut props, now);
            assert!(o.house.is_some());
            assert_eq!(o.builder.jobs, built + 1);
        }
    }

    #[test]
    fn a_floor_asked_for_while_the_house_is_built_comes_after_it() {
        let mut o = test_office();
        o.draft.current = Layout::blank(14, 12, o.draft.current.garage);
        o.house = Some(Arc::new(shown(std::slice::from_ref(&o.draft.current))));
        let mut session = Session::open([1, 2], 3);
        session.cursor = o.draft.floor_row();
        let mut props = Vec::new();
        let add = ui::Input {
            catalog: true,
            ..Default::default()
        };
        let house = o.house.take();
        o.update(&mut session, add, &mut props, 10);
        o.update(&mut session, ui::Input::default(), &mut props, 20);
        assert!(session.confirm.is_none() && session.warning.is_none());
        o.house.clone_from(&house);
        o.update(&mut session, ui::Input::default(), &mut props, 30);
        assert_eq!(session.confirm, Some(Field::Floor));
        assert_eq!(o.draft.floors(), 1);
        let yes = ui::Input {
            accept: true,
            ..Default::default()
        };
        assert!(!o.ready);
        o.update(&mut session, yes, &mut props, 40);
        assert_eq!(o.draft.floors(), 2);
        // Another key takes it back.
        o.house = None;
        o.update(&mut session, add, &mut props, 50);
        let down = ui::Input {
            department: 1,
            ..Default::default()
        };
        o.update(&mut session, down, &mut props, 60);
        o.house = house;
        o.update(&mut session, ui::Input::default(), &mut props, 70);
        assert!(session.confirm.is_none());
    }

    #[test]
    fn a_new_board_ratio_replaces_the_previous_miniature_even_at_the_same_pivot() {
        let mut office = test_office();
        office.views.whole.truncate(1);
        let mut props = Vec::new();
        office.views.whole[0].scale = 0.05;
        office.sync(&mut props, 1);
        assert_eq!(props.len(), 1);
        assert_eq!(props[0].office_scale, 0.05);
        assert!(props[0].nosnap && props[0].office);
        props[0].state = PropState::Made;
        office.sync(&mut props, 2);
        assert_eq!(props.len(), 1);
        office.views.whole[0].scale = 0.04;
        office.sync(&mut props, 3);
        assert_eq!(props.len(), 2);
        assert_eq!(props[0].until, 3);
        assert!(office.views.whole[0].matches(&props[1]));
        assert!(!office.views.whole[0].matches(&props[0]));
        assert_eq!(props[1].office_scale, 0.04);
    }

    #[test]
    fn taking_off_roof_keeps_model_and_expires_unfinished_work() {
        let mut o = test_office();
        let Views { open, whole, .. } = o.views.clone();
        let covers = whole.iter().filter(|p| !open.contains(p)).count();
        assert!(covers > 0);
        let mut props = Vec::new();
        o.sync(&mut props, 1);
        assert_eq!(props.len(), whole.len());
        for p in &mut props {
            p.state = PropState::Made;
        }
        o.lifted = true;
        o.sync(&mut props, 2);
        assert_eq!(props.iter().filter(|p| p.until == 2).count(), covers);
        assert_eq!(o.retiring.len(), covers);
        o.retiring.clear();
        props.retain(|p| p.until > 2);
        o.lifted = false;
        o.sync(&mut props, 3);
        let up = props.iter().filter(|p| p.until > 3).count();
        assert_eq!(up, whole.len());
        o.active = false;
        o.sync(&mut props, 4);
        assert!(props.iter().all(|p| p.until <= 4));
    }
}
