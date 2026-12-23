//! Records the ground at each place of a candidate list. LARP_PLOT_SURVEY is
//! the list, LARP_PLOT_IDS the ids wanted from it (all when it is not set) and
//! LARP_PLOT_OUT the results file. Without the first and last nothing here
//! runs. It moves the player, reads the world and takes pictures. It makes no
//! objects.
use crate::modaddr::vise;
use super::super::{
    Addr, GET_ENTITY_MODEL, LOS_PROBE, Rooms, SHAPE_RESULT, air, call, cam_off, cam_point, place, rides, switch, unplace,
};
use super::{
    BARRED, CROWN, Candidate, Cell, DEEP, FOOTPRINTS, Field, Fit, GARAGE, GRID, HEADROOM, INDOORS, OBJECT, Point, ROAD,
    Record, Refusal, TERRACE, Thing, Tile, View, WADE, WATER, YARD, best, candidates, flat, judge, sea_level,
};
use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// Verified with these cells in shoplottest.rs, shopbribes.rs, shopair.rs and
// shoproadwalk.rs.
const GET_COORDS: Addr = vise::ENTITY::GET_ENTITY_COORDS;
const SET_COORDS: Addr = vise::ENTITY::SET_ENTITY_COORDS;
const FREEZE: Addr = vise::ENTITY::FREEZE_ENTITY_POSITION;
const INVINCIBLE: Addr = vise::ENTITY::SET_ENTITY_INVINCIBLE;
const REQUEST_COLLISION: Addr = vise::STREAMING::REQUEST_COLLISION_AT_COORD;
const INTERIOR_AT: Addr = vise::INTERIOR::GET_INTERIOR_AT_COORDS;
const WATER_HEIGHT: Addr = vise::WATER::GET_WATER_HEIGHT;
const ON_ROAD: Addr = vise::PATH::IS_POINT_ON_ROAD;
const GET_WANTED: Addr = vise::PLAYER::GET_PLAYER_WANTED_LEVEL;
const SET_WANTED: Addr = vise::PLAYER::SET_PLAYER_WANTED_LEVEL;
const CLEAR_WANTED: Addr = vise::PLAYER::CLEAR_PLAYER_WANTED_LEVEL;

/// The map, fixed objects and trees. Cars and people move on.
const FIXED: u64 = 1 | 16 | 256;
/// With vehicles, for the ground of the house itself. The first survey put a
/// house among the parked aircraft of Northern Airfield, which stay.
const PARKED: u64 = FIXED | 2;
/// Run 252 measured ground 110 m from the player once the area was loaded.
const REACH: f32 = 100.;
/// Samples start this far above the place, under the ceiling of `ground`.
const ABOVE: f32 = 60.;
/// The maker thread comes by every 100 ms. This leaves the frame most of it.
const BUDGET: Duration = Duration::from_millis(10);
const SETTLE: u64 = 8000;
const NEAR_SETTLE: u64 = 5000;
const GIVE_UP: u64 = 45_000;
/// While a save loads the title puts the player at its start. That undid the
/// first move of runs vk-services-homescout-20261221-234429-554 and
/// 20261222-014015-776: he stood on the beach of the save while Starfish
/// Island was measured, and only the ground he was near is loaded. So he is put
/// back whenever he is this far from his place, once a second.
const STRAY: f32 = 5.;
const STRAYS: u32 = 60;
/// A square of missing samples is given up after this long.
const TILE_LIMIT: u64 = 10_000;
/// No square is begun later than this after he arrived.
const TILES_END: u64 = 120_000;
const WATCH: u64 = 60_000;
/// Police may add stars for this long before they are called off. An arrest
/// would end the survey.
const ALARM: u64 = 5000;
/// A near look may find a wall or a tree that the 2 m grid missed.
const ROUNDS: u8 = 4;
/// Four sides, from the road and from above.
const PICTURES: usize = 6;

type Me = [u64; 2];
type Views = Vec<([f32; 2], View)>;
/// Model and place in decimetres of what rays met, with the samples below it.
type Things = BTreeMap<(u64, [i32; 3]), Vec<usize>>;

enum Stage {
    Arrive,
    Region(usize),
    /// Missing samples, asked for again from the middle of each square.
    Again { tiles: VecDeque<Tile>, next: usize, moved: bool },
    Look(usize, [f32; 36]),
    Search(Option<JoinHandle<Result<Fit, Refusal>>>),
    /// Samples again, then rays up between them.
    Near { fit: Fit, todo: Vec<usize>, next: usize },
    Frames { list: VecDeque<(String, Point, Point)>, asked: Option<bool> },
    Watch,
}

struct Job {
    place: Candidate,
    stage: Stage,
    /// World time at which the stage began, and at which he arrived.
    since: u64,
    arrived: u64,
    field: Field,
    /// Whether the ground itself answered at each sample, not only the sea.
    bed: Vec<bool>,
    /// Water levels met.
    levels: Vec<f32>,
    things: Things,
    /// Where he has to be, and how often and when he was put back.
    post: Point,
    strays: u32,
    put: u64,
    views: Views,
    fits: Vec<Result<Fit, Refusal>>,
    round: u8,
    /// Whether squares were visited, and the last one he stood in.
    tiled: bool,
    stood: Option<[f32; 2]>,
    road: Option<Point>,
    wanted: i32,
    next_wanted: u64,
    alarm: Option<u64>,
}

struct Survey {
    waiting: VecDeque<Candidate>,
    total: usize,
    out: PathBuf,
    home: Point,
    job: Option<Job>,
}

enum State {
    New,
    Off,
    On(Box<Survey>),
}

static STATE: Mutex<State> = Mutex::new(State::New);

/// # Safety
/// As `call`, on the maker thread.
pub(in super::super) unsafe fn tick(image: usize, me: Me, s: &mut Rooms, world: u64) {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if matches!(*state, State::New) {
        // SAFETY: by contract.
        *state = match unsafe { start(image, me) } {
            Some(survey) => State::On(Box::new(survey)),
            None => State::Off,
        };
    }
    let State::On(survey) = &mut *state else { return };
    // SAFETY: by contract.
    if unsafe { survey.step(image, me, s, world) } {
        *state = State::Off;
    }
}

/// # Safety
/// As `call`.
unsafe fn start(image: usize, me: Me) -> Option<Survey> {
    let (list, out) = (switch("LARP_PLOT_SURVEY")?, switch("LARP_PLOT_OUT")?);
    let all = std::fs::read_to_string(&list).map_err(|e| e.to_string()).and_then(|t| candidates(&t));
    let all = match all {
        Ok(all) => all,
        Err(why) => {
            tracing::error!("plots: the list {list} cannot be read: {why}");
            return None;
        }
    };
    let ids = switch("LARP_PLOT_IDS");
    let waiting: VecDeque<_> =
        all.into_iter().filter(|c| ids.as_ref().is_none_or(|v| v.split(',').any(|id| id.trim() == c.id))).collect();
    let needs = [
        GET_COORDS, SET_COORDS, FREEZE, INVINCIBLE, REQUEST_COLLISION, INTERIOR_AT, WATER_HEIGHT, ON_ROAD, GET_WANTED,
        SET_WANTED, CLEAR_WANTED, LOS_PROBE, SHAPE_RESULT, GET_ENTITY_MODEL,
    ];
    if let Some(i) = needs.iter().position(|a| image + *a == 0) {
        tracing::error!("plots: game function {i} of the survey is missing in this build");
        return None;
    }
    // SAFETY: by contract.
    let home = unsafe { unplace(&call(image + GET_COORDS, &[me[0], me[1], 1])) };
    tracing::info!("plots: survey of {} places into {out}, from {home:.1?}", waiting.len());
    Some(Survey { total: waiting.len(), waiting, out: out.into(), home, job: None })
}

/// The player at `p`, held there and out of harm.
///
/// # Safety
/// As `call`.
unsafe fn stand(image: usize, me: Me, p: Point) {
    let q = place([p[0], p[1], p[2] + 1.]);
    // SAFETY: by contract.
    unsafe {
        call(image + REQUEST_COLLISION, &q);
        call(image + SET_COORDS, &[me[0], me[1], q[0], q[1], 0, 0, 0, 0, 0]);
        call(image + FREEZE, &[me[0], me[1], 1]);
        call(image + INVINCIBLE, &[me[0], me[1], 1]);
    }
}

/// # Safety
/// As `call`.
unsafe fn calm(image: usize, me: Me) {
    // SAFETY: by contract.
    unsafe {
        call(image + SET_WANTED, &[me[0], me[1], 0]);
        call(image + CLEAR_WANTED, &[me[0], me[1]]);
    }
}

/// # Safety
/// As `call`.
unsafe fn water(image: usize, [x, y, z]: Point) -> Option<f32> {
    let q = place([x, y, z]);
    let mut out = [0u64; 4];
    // SAFETY: by contract; the output has room for a whole vector.
    let wet = unsafe { call(image + WATER_HEIGHT, &[q[0], q[1], out.as_mut_ptr() as u64])[0] & 255 != 0 };
    let w = f32::from_bits(out[0] as u32);
    (wet && w.is_finite()).then_some(w)
}

/// Where a line from `a` to `b` meets something, and what that is. It is 0
/// for the map itself.
///
/// # Safety
/// As `call`.
unsafe fn met(image: usize, me: Me, a: Point, b: Point, mask: u64) -> Result<Option<(Point, Me)>, ()> {
    let (a, b) = (place(a), place(b));
    let (mut hit, mut end, mut normal, mut entity) = ([0u64; 4], [0u64; 4], [0u64; 4], [0u64; 4]);
    // SAFETY: by contract. Every output has room for a whole vector.
    let status = unsafe {
        let ray = call(image + LOS_PROBE, &[a[0], a[1], b[0], b[1], mask, me[0], me[1], 0])[0];
        let out = [&mut hit, &mut end, &mut normal, &mut entity].map(|v| v.as_mut_ptr() as u64);
        call(image + SHAPE_RESULT, &[ray, out[0], out[1], out[2], out[3], 0])[0] as u32
    };
    if status != 2 { Err(()) } else { Ok((hit[0] as u32 != 0).then(|| (unplace(&end), [entity[0], entity[1]]))) }
}

/// Notes `entity` as standing over sample `i`.
///
/// # Safety
/// As `call`.
unsafe fn note(image: usize, things: &mut Things, entity: Me, i: usize) {
    if entity == [0; 2] {
        return;
    }
    // SAFETY: by contract, with what the ray of this tick has met.
    let (model, at) = unsafe {
        let model = call(image + GET_ENTITY_MODEL, &[entity[0], entity[1]])[0];
        (model, unplace(&call(image + GET_COORDS, &[entity[0], entity[1], 1])))
    };
    if model != 0 {
        things.entry((model, at.map(|v| (v * 10.).round() as i32))).or_default().push(i);
    }
}

struct Sample {
    cell: Option<Cell>,
    /// Whether the ground itself answered, not only the sea.
    bed: bool,
    level: Option<f32>,
    /// What the ray up from the ground met.
    entity: Me,
}

impl Sample {
    fn keep(self, i: usize, field: &mut Field, bed: &mut [bool], levels: &mut Vec<f32>) {
        (field.cells[i], bed[i]) = (self.cell, self.bed);
        levels.extend(self.level);
    }
}

/// The ground at a sample with what `mask` finds above it.
///
/// # Safety
/// As `call`.
unsafe fn sample(image: usize, me: Me, [x, y]: [f32; 2], z: f32, mask: u64) -> Sample {
    // SAFETY: by contract, throughout.
    unsafe {
        let ground = air::ground(image, [x, y, z + ABOVE]);
        let wet = water(image, [x, y, ground.unwrap_or(z) + 1.]);
        let Some(ground) = ground else {
            let cell = wet.map(|w| Cell { z: w, above: HEADROOM, flags: WATER | DEEP });
            return Sample { cell, bed: false, level: wet, entity: [0; 2] };
        };
        let level = wet.filter(|w| *w > ground + 0.05);
        let from = ground + 0.4;
        let Ok(hit) = met(image, me, [x, y, from], [x, y, ground + f32::from(HEADROOM)], mask) else {
            return Sample { cell: None, bed: true, level, entity: [0; 2] };
        };
        let above = hit.map_or(HEADROOM, |(p, _)| (p[2] - ground).clamp(0., f32::from(HEADROOM) - 1.) as u8);
        let mut flags = 0;
        if let Some(w) = level {
            flags |= if w - ground > WADE { WATER | DEEP } else { WATER };
        }
        // The native answers for a circle of 15 to 27 m around an interior. At
        // Star Point more than half of that was street and garden.
        if above < HEADROOM && call(image + INTERIOR_AT, &place([x, y, ground + 1.]))[0] as u32 != 0 {
            flags |= INDOORS;
        }
        if call(image + ON_ROAD, &place([x, y, ground]))[0] & 255 != 0 {
            flags |= ROAD;
        }
        Sample { cell: Some(Cell { z: ground, above, flags }), bed: true, level, entity: hit.map_or([0; 2], |h| h.1) }
    }
}

/// Of 25 points spread over the region up to its corners, those where neither
/// ground nor sea answers.
///
/// # Safety
/// As `call`.
unsafe fn silent(image: usize, at: Point) -> usize {
    (0..25)
        .filter(|i| {
            let p = [i % 5, i / 5].map(|k| (k as f32 - 2.) * REACH * 0.5);
            let (x, y) = (at[0] + p[0], at[1] + p[1]);
            // SAFETY: by contract.
            unsafe { air::ground(image, [x, y, at[2] + ABOVE]).is_none() && water(image, [x, y, at[2] + 1.]).is_none() }
        })
        .count()
}

/// How much can be seen from `eye` towards `heading`, from 0 to 1.
///
/// # Safety
/// As `call`.
unsafe fn look(image: usize, me: Me, eye: Point, heading: f32) -> f32 {
    let r = heading.to_radians();
    let to = |d: f32, z: f32| [eye[0] - r.sin() * d, eye[1] + r.cos() * d, z];
    // SAFETY: by contract, throughout.
    unsafe {
        let open = match air::probe_against(image, eye, to(200., eye[2] - 2.), me, FIXED, 0) {
            Ok(None) => 200.,
            Ok(Some(p)) => super::super::dist(eye, p),
            Err(_) => 0.,
        };
        let (mut wet, mut fall, mut known) = (0., 0., 0.);
        for k in 1..=20 {
            let p = to(k as f32 * 20., eye[2]);
            let ground = air::ground(image, [p[0], p[1], eye[2] + ABOVE]);
            let sea = water(image, p).filter(|w| ground.is_none_or(|g| *w > g));
            wet += if sea.is_some() { 0.05 } else { 0. };
            if let Some(z) = sea.or(ground) {
                fall += eye[2] - z;
                known += 1.;
            }
        }
        // The eye is 7 m up, which is not a fall of the land.
        View::score(open, wet, if known > 0. { fall / known - 7. } else { 0. })
    }
}

/// Things on the ground of `fit`, from its yard to its terrace. Lines 1 m
/// apart at knee height and at 3 m find trunks, posts, fences and parked
/// vehicles.
///
/// # Safety
/// As `call`.
unsafe fn between_walls(image: usize, me: Me, fit: &Fit) -> Vec<(Point, Me)> {
    let left = fit.size.width * 0.5 + if fit.garage[0] { GARAGE } else { 0. };
    let right = fit.size.width * 0.5 + if fit.garage[1] { GARAGE } else { 0. };
    let (near, far) = (-YARD, fit.size.depth + TERRACE);
    let across = (0..=(far - near) as i32).map(|i| near + i as f32).map(|v| ([-left, v], [right, v]));
    let along = (0..=(left + right) as i32).map(|i| i as f32 - left).map(|u| ([u, near], [u, far]));
    let mut hits = Vec::new();
    for (a, b) in across.chain(along) {
        for h in [0.5, 3.] {
            let (a, b) = (fit.point(a[0], a[1], h), fit.point(b[0], b[1], h));
            // SAFETY: by contract.
            match unsafe { met(image, me, a, b, PARKED) } {
                Ok(None) => {}
                Ok(Some(hit)) => hits.push(hit),
                Err(()) => hits.push((a, [0; 2])),
            }
        }
    }
    hits
}

/// Rays up from the ground every metre, over the house and terrace with
/// CROWN around them. The grid of 2 m passes between the branches of a small
/// tree. The sample of ray `k`, the height above the ground where it meets
/// something, and what that is. None after the last ray.
///
/// # Safety
/// As `call`.
unsafe fn crown(image: usize, me: Me, field: &Field, fit: &Fit, k: usize) -> Option<Option<(usize, u8, Me)>> {
    let across = (fit.size.width + 2. * CROWN) as usize + 1;
    let along = (fit.size.depth + TERRACE + 2. * CROWN) as usize + 1;
    if k >= across * along {
        return None;
    }
    let u = (k % across) as f32 - CROWN - fit.size.width * 0.5;
    let [x, y, _] = fit.point(u, (k / across) as f32 - CROWN, 0.);
    let Some((i, c)) = field.nearest([x, y]).and_then(|i| Some((i, field.cells[i]?))) else { return Some(None) };
    // 1 m up it is clear of the slope between two samples.
    let (from, to) = ([x, y, c.z + 1.], [x, y, c.z + f32::from(HEADROOM)]);
    // SAFETY: by contract.
    let hit = unsafe { met(image, me, from, to, PARKED) }.ok().flatten();
    Some(hit.map(|(p, what)| (i, (p[2] - c.z).clamp(0., f32::from(HEADROOM) - 1.) as u8, what)))
}

/// The road nearest to `at`: a traffic node, else measured road surface.
///
/// # Safety
/// As `call`.
unsafe fn road(image: usize, at: Point, field: &Field) -> Option<Point> {
    let near = |p: &Point| flat([p[0], p[1]], [at[0], at[1]]);
    let node = [0, 1]
        .into_iter()
        // SAFETY: by contract.
        .filter_map(|flags| unsafe { rides::node_with_flags(image, at, flags) })
        .map(|(p, _)| p)
        .filter(|p| near(p) < 250.);
    let surface = field.cells.iter().enumerate().filter_map(|(i, c)| {
        // The lanes of boats count as road too. At Watson Bay one crosses the
        // lagoon 68 m from the house, and the street is 122 m away.
        let c = c.filter(|c| c.flags & (ROAD | WATER) == ROAD)?;
        let [x, y] = field.at(i);
        Some([x, y, c.z])
    });
    let nearest = |a: Point, b: Point| if near(&b) < near(&a) { b } else { a };
    node.reduce(nearest).or_else(|| surface.reduce(nearest))
}

/// The capture saves the next frame under this name.
fn frame(name: &str) {
    let Some(dir) = switch("LARP_CAPTURE") else { return };
    let dir = PathBuf::from(dir);
    let part = dir.join("now.tmp");
    if std::fs::write(&part, name).and_then(|()| std::fs::rename(&part, dir.join("now"))).is_err() {
        tracing::warn!("plots: frame {name} not asked for");
    }
}

impl Survey {
    fn write(&self, text: &str) {
        let file = std::fs::OpenOptions::new().create(true).append(true).open(&self.out);
        if let Err(e) = file.and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_data())) {
            tracing::error!("plots: {} not written: {e}", self.out.display());
        }
    }

    /// Whether the survey is over.
    ///
    /// # Safety
    /// As `call`, on the maker thread.
    unsafe fn step(&mut self, image: usize, me: Me, s: &mut Rooms, world: u64) -> bool {
        let Some(job) = &mut self.job else {
            // SAFETY: by contract.
            unsafe { calm(image, me) };
            let Some(place) = self.waiting.pop_front() else {
                tracing::info!("plots: survey done, {} places", self.total);
                // SAFETY: by contract.
                unsafe {
                    stand(image, me, self.home);
                    call(image + FREEZE, &[me[0], me[1], 0]);
                    call(image + INVINCIBLE, &[me[0], me[1], 0]);
                }
                return true;
            };
            tracing::info!("plots: {} of {}: {} at {:?}", self.total - self.waiting.len(), self.total, place.id, place.at);
            // SAFETY: by contract.
            unsafe { stand(image, me, place.at) };
            let field = Field::around([place.at[0], place.at[1]], REACH);
            self.job = Some(Job {
                bed: vec![false; field.cells.len()],
                levels: Vec::new(),
                things: Things::new(),
                post: place.at,
                strays: 0,
                put: world,
                field,
                place,
                stage: Stage::Arrive,
                since: world,
                arrived: world,
                views: Vec::new(),
                fits: Vec::new(),
                round: 0,
                tiled: false,
                stood: None,
                road: None,
                wanted: 0,
                next_wanted: 0,
                alarm: None,
            });
            return false;
        };
        // SAFETY: by contract.
        let Some(end) = (unsafe { job.step(image, me, s, world) }) else { return false };
        let id = job.place.id.clone();
        self.job = None;
        self.write(&end);
        tracing::info!("plots: {id} written, {} places left", self.waiting.len());
        false
    }
}

impl Job {
    fn go(&mut self, stage: Stage, world: u64) {
        self.stage = stage;
        self.since = world;
    }

    /// The lines of this place once it is finished.
    ///
    /// # Safety
    /// As `call`, on the maker thread.
    unsafe fn step(&mut self, image: usize, me: Me, s: &mut Rooms, world: u64) -> Option<String> {
        let id = self.place.id.clone();
        let at = self.place.at;
        // SAFETY: by contract, throughout.
        unsafe {
            if world >= self.next_wanted {
                self.next_wanted = world + 1000;
                let level = call(image + GET_WANTED, &[me[0], me[1]])[0] as i32;
                if level > self.wanted {
                    self.wanted = level;
                    tracing::warn!("plots: {id}: wanted level {level} after {} s", (world - self.arrived) / 1000);
                }
                if level <= 0 {
                    self.alarm = None;
                } else if world >= *self.alarm.get_or_insert(world) + ALARM {
                    calm(image, me);
                    self.alarm = None;
                }
            }
            let here = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
            if flat([here[0], here[1]], [self.post[0], self.post[1]]) > STRAY {
                if world < self.put + 1000 {
                    return None;
                }
                if self.strays == STRAYS {
                    tracing::warn!("plots: {id}: he does not stay at {:?}", self.post);
                    return Some(format!("place {id} {} {} {}\nend {id} moved away\n", at[0], at[1], at[2]));
                }
                tracing::warn!("plots: {id}: the game moved him to {here:.1?}, put back to {:.1?}", self.post);
                stand(image, me, self.post);
                (self.strays, self.put, self.since) = (self.strays + 1, world, world);
                return None;
            }
            let begun = Instant::now();
            match &mut self.stage {
                Stage::Arrive => {
                    call(image + REQUEST_COLLISION, &place(at));
                    if world < self.since + SETTLE {
                        return None;
                    }
                    let ground = air::ground(image, [at[0], at[1], at[2] + 2.]);
                    let stands = ground.is_some_and(|z| (z - at[2]).abs() < 4.);
                    let silent = silent(image, at);
                    let late = world >= self.since + GIVE_UP;
                    if stands && (silent <= 1 || late) {
                        tracing::info!("plots: {id}: {silent} of 25 points silent after {} ms", world - self.since);
                        self.go(Stage::Region(0), world);
                    } else if late {
                        tracing::warn!("plots: {id}: no ground after 45 s, found {ground:?}");
                        return Some(format!("place {id} {} {} {}\nend {id} no ground\n", at[0], at[1], at[2]));
                    }
                }
                Stage::Region(next) => {
                    while *next < self.field.cells.len() && begun.elapsed() < BUDGET {
                        let p = self.field.at(*next);
                        let s = sample(image, me, p, at[2], FIXED);
                        note(image, &mut self.things, s.entity, *next);
                        s.keep(*next, &mut self.field, &mut self.bed, &mut self.levels);
                        *next += 1;
                    }
                    if *next == self.field.cells.len() {
                        let known = self.field.cells.iter().flatten().count();
                        tracing::info!("plots: {id}: {known} of {next} samples, {} ms", world - self.since);
                        let missing: Vec<_> = (0..*next).filter(|&i| self.field.cells[i].is_none()).collect();
                        // First from where he stands.
                        let tiles = VecDeque::from([([at[0], at[1]], missing)]);
                        self.go(Stage::Again { tiles, next: 0, moved: false }, world);
                    }
                }
                Stage::Again { tiles, next, moved } => {
                    let done = tiles.front().is_none_or(|(_, cells)| cells.is_empty());
                    if done && !*moved {
                        self.field.close_gaps();
                        *tiles = self.field.tiles(&self.bed).into();
                        *moved = true;
                        self.tiled = !tiles.is_empty();
                        if self.tiled {
                            tracing::info!("plots: {id}: {} squares have ground missing", tiles.len());
                        }
                    } else if done {
                        self.field.close_gaps();
                        self.field.sea = sea_level(self.levels.clone(), self.field.cells.len());
                        self.road = road(image, at, &self.field);
                        self.field.island = self.field.sea.is_some() && self.road.is_none();
                        tracing::info!("plots: {id}: highest water {:?}, nearest road {:?}", self.field.sea, self.road);
                        tracing::info!(
                            "plots: {id}: {} samples missing at the end, {} reached on foot, {} s after arrival",
                            self.field.cells.iter().filter(|c| c.is_none()).count(),
                            self.field.reached(at).iter().filter(|r| **r).count(),
                            (world - self.arrived) / 1000
                        );
                        self.post = at;
                        stand(image, me, self.post);
                        self.go(Stage::Look(0, [0.; 36]), world);
                        return None;
                    }
                    let Some((middle, cells)) = tiles.front() else { return None };
                    if *next == 0 {
                        if *moved && self.stood != Some(*middle) {
                            if world >= self.arrived + TILES_END {
                                tracing::warn!("plots: {id}: {} squares left out, too late", tiles.len());
                                tiles.clear();
                                return None;
                            }
                            // Of the known ground the nearest, or the height
                            // of the place. He is held there and cannot fall.
                            let near = (0..self.field.cells.len())
                                .filter(|&i| self.field.cells[i].is_some_and(|c| c.flags & super::NOTHING == 0))
                                .min_by(|&a, &b| {
                                    flat(self.field.at(a), *middle).total_cmp(&flat(self.field.at(b), *middle))
                                });
                            let z = near.and_then(|i| self.field.cells[i]).map_or(at[2], |c| c.z);
                            self.post = [middle[0], middle[1], z];
                            stand(image, me, self.post);
                            self.stood = Some(*middle);
                            self.since = world;
                            return None;
                        }
                        let p = self.field.at(cells[cells.len() / 2]);
                        call(image + REQUEST_COLLISION, &place([p[0], p[1], at[2]]));
                        let waited = world - self.since;
                        let answers = sample(image, me, p, at[2], FIXED).cell.is_some();
                        if waited < NEAR_SETTLE || (*moved && !answers && waited < TILE_LIMIT) {
                            return None;
                        }
                    }
                    while *next < cells.len() && begun.elapsed() < BUDGET {
                        let i = cells[*next];
                        let s = sample(image, me, self.field.at(i), at[2], FIXED);
                        note(image, &mut self.things, s.entity, i);
                        s.keep(i, &mut self.field, &mut self.bed, &mut self.levels);
                        *next += 1;
                    }
                    if *next == cells.len() {
                        tiles.pop_front();
                        *next = 0;
                        self.since = world;
                    }
                }
                Stage::Look(next, scores) => {
                    if self.tiled && world < self.since + NEAR_SETTLE {
                        return None;
                    }
                    // The place and four points 50 m around it.
                    const FROM: [[f32; 2]; 5] = [[0., 0.], [50., 0.], [-50., 0.], [0., 50.], [0., -50.]];
                    while *next < 36 * FROM.len() && begun.elapsed() < BUDGET {
                        let (from, k) = (FROM[*next / 36], *next % 36);
                        let p = [at[0] + from[0], at[1] + from[1]];
                        let ground = self.field.nearest(p).and_then(|i| self.field.cells[i]);
                        let Some(g) = ground.filter(|c| c.flags & BARRED == 0) else {
                            *next += 36 - k;
                            continue;
                        };
                        scores[k] = look(image, me, [p[0], p[1], g.z + 7.], k as f32 * 10.);
                        if k == 35 {
                            self.views.push((p, View(*scores)));
                        }
                        *next += 1;
                    }
                    if *next >= 36 * FROM.len() {
                        self.go(Stage::Search(None), world);
                    }
                }
                Stage::Search(work) => match work {
                    None => {
                        let (field, views) = (self.field.clone(), self.views.clone());
                        let size = FOOTPRINTS[self.fits.len()];
                        *work = Some(std::thread::spawn(move || best(&field, at, &views, size)));
                    }
                    Some(thread) if thread.is_finished() => {
                        let Some(thread) = work.take() else { return None };
                        match thread.join().unwrap_or(Err(Refusal::Unmeasured)) {
                            Ok(fit) => {
                                self.post = fit.point(0., fit.size.depth * 0.5, 0.);
                                stand(image, me, self.post);
                                let middle = fit.point(0., (fit.size.depth + TERRACE - YARD) * 0.5, 0.);
                                let reach = (fit.size.width * 0.5 + GARAGE).hypot((fit.size.depth + TERRACE + YARD) * 0.5) + GRID;
                                let todo = (0..self.field.cells.len())
                                    .filter(|&i| flat(self.field.at(i), [middle[0], middle[1]]) <= reach)
                                    .collect();
                                self.go(Stage::Near { fit, todo, next: 0 }, world);
                            }
                            Err(why) => self.settled(image, me, Err(why), world),
                        }
                    }
                    Some(_) => {}
                },
                Stage::Near { fit, todo, next } => {
                    let fit = *fit;
                    if world < self.since + NEAR_SETTLE {
                        call(image + REQUEST_COLLISION, &place(fit.door));
                        return None;
                    }
                    loop {
                        if begun.elapsed() >= BUDGET {
                            return None;
                        }
                        if let Some(&i) = todo.get(*next) {
                            let s = sample(image, me, self.field.at(i), at[2], PARKED);
                            note(image, &mut self.things, s.entity, i);
                            s.keep(i, &mut self.field, &mut self.bed, &mut self.levels);
                        } else {
                            let Some(hit) = crown(image, me, &self.field, &fit, *next - todo.len()) else { break };
                            if let Some((i, above, what)) = hit
                                && let Some(c) = &mut self.field.cells[i]
                            {
                                c.above = c.above.min(above);
                                note(image, &mut self.things, what, i);
                            }
                        }
                        *next += 1;
                    }
                    self.field.sea = sea_level(self.levels.clone(), self.field.cells.len());
                    for (p, what) in between_walls(image, me, &fit) {
                        if let Some(i) = self.field.nearest([p[0], p[1]])
                            && let Some(c) = &mut self.field.cells[i]
                        {
                            c.flags |= OBJECT;
                            note(image, &mut self.things, what, i);
                        }
                    }
                    let door = [fit.door[0], fit.door[1]];
                    match judge(&self.field, &self.field.reached(at), fit.size, door, fit.yaw) {
                        Ok(near) => {
                            let near = Fit { view: fit.view, score: fit.score, ..near };
                            tracing::info!("plots: {id}: {:?} fits: {near:?}", fit.size);
                            self.settled(image, me, Ok(near), world);
                        }
                        Err(why) if self.round + 1 < ROUNDS => {
                            tracing::info!("plots: {id}: {:?} refused near by ({why}), next place", fit.size);
                            self.round += 1;
                            self.go(Stage::Search(None), world);
                        }
                        Err(why) => self.settled(image, me, Err(why), world),
                    }
                }
                Stage::Frames { list, asked } => {
                    // The first picture waits for the detail around him.
                    let ready = if list.len() == PICTURES { 4000 } else { 1500 };
                    let Some((name, from, to)) = list.front().cloned() else {
                        cam_off(image, s);
                        self.go(Stage::Watch, world);
                        return None;
                    };
                    match asked {
                        None => {
                            if !cam_point(image, s, from, to, 65.) {
                                tracing::warn!("plots: {name}: no camera");
                            }
                            *asked = Some(false);
                            self.since = world;
                        }
                        // As the frames of shoplottest.rs: 1.5 s to settle
                        // and 0.6 s for the capture.
                        Some(false) if world >= self.since + ready => {
                            frame(&name);
                            *asked = Some(true);
                        }
                        Some(true) if world >= self.since + ready + 600 => {
                            list.pop_front();
                            *asked = None;
                        }
                        Some(_) => {}
                    }
                }
                Stage::Watch if world >= self.arrived + WATCH => {
                    let record = Record {
                        id,
                        at,
                        field: self.field.clone(),
                        things: std::mem::take(&mut self.things)
                            .into_iter()
                            .map(|((model, at), mut cells)| {
                                cells.sort_unstable();
                                cells.dedup();
                                Thing { model, at: at.map(|v| v as f32 / 10.), cells }
                            })
                            .collect(),
                        views: std::mem::take(&mut self.views),
                        road: self.road,
                        fits: std::array::from_fn(|i| self.fits[i].map_err(|why| why.to_string())),
                        wanted: (self.wanted, ((world - self.arrived) / 1000) as u32),
                    };
                    return Some(record.write());
                }
                Stage::Watch => {}
            }
        }
        None
    }

    /// One footprint is decided. After the last come the pictures: from the
    /// middle of the largest house that fits, or of the place itself, towards
    /// each side, one from the road and one from above.
    ///
    /// # Safety
    /// As `call`.
    unsafe fn settled(&mut self, image: usize, me: Me, fit: Result<Fit, Refusal>, world: u64) {
        if let Err(why) = &fit {
            tracing::info!("plots: {}: {:?} refused: {why}", self.place.id, FOOTPRINTS[self.fits.len()]);
        }
        self.fits.push(fit);
        self.round = 0;
        if self.fits.len() < FOOTPRINTS.len() {
            self.go(Stage::Search(None), world);
            return;
        }
        let at = self.place.at;
        let shown = self.fits.iter().rev().find_map(|f| f.ok()).unwrap_or(Fit {
            size: FOOTPRINTS[0],
            door: at,
            yaw: 0.,
            street_z: at[2],
            low: at[2],
            high: at[2],
            garage: [false; 2],
            view: 0.,
            score: 0.,
        });
        let mid = shown.size.depth * 0.5;
        // SAFETY: by contract.
        unsafe {
            self.post = shown.point(0., mid, 0.);
            stand(image, me, self.post);
            self.road = road(image, shown.door, &self.field);
        }
        let eye = shown.point(0., mid, 3.);
        let mut list: VecDeque<_> = [("front", 0., -60.), ("right", 60., mid), ("back", 0., 60. + mid), ("left", -60., mid)]
            .into_iter()
            .map(|(side, u, v)| (format!("plot-{}-{side}", self.place.id), eye, shown.point(u, v, 0.)))
            .collect();
        let from = self.road.map_or_else(|| shown.point(0., -45., 8.), |[x, y, z]| [x, y, z + 3.]);
        list.push_back((format!("plot-{}-road", self.place.id), from, shown.point(0., mid, 4.)));
        // The neighbours, and what is parked. 70 m up as in shoplottest.rs.
        list.push_back((format!("plot-{}-above", self.place.id), shown.point(0., mid - 12., 70.), shown.point(0., mid, 0.)));
        self.go(Stage::Frames { list, asked: None }, world);
    }
}
