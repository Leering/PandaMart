//! Private QA. Stream a region, then find a road with the game's road query.
//! No coordinate writes during a walk. For the new garage entrances,
//! the regular entry and exit prompts are exercised after the walk.
use crate::modaddr::vise;
use super::*;
use crate::{business, shopempire, shopentry, shopisland};
use std::sync::OnceLock;
type Point = [f32; 3];
const SET_FOCUS: Addr = vise::STREAMING::SET_FOCUS_POS_AND_VEL;
const CLEAR_FOCUS: Addr = vise::STREAMING::CLEAR_FOCUS;
const LOAD: Addr = vise::STREAMING::LOAD_SCENE_START_SPHERE;
const LOADED: Addr = vise::STREAMING::IS_LOAD_SCENE_LOADED;
const STOP: Addr = vise::STREAMING::LOAD_SCENE_STOP;
const ON_ROAD: Addr = vise::PATH::IS_POINT_ON_ROAD;
const ROAD: Addr = vise::PATH::GET_CLOSEST_VEHICLE_NODE_WITH_HEADING;
const STRAIGHT: Addr = vise::TASK::TASK_GO_STRAIGHT_TO_COORD;
const WALK_TO: Addr = vise::TASK::TASK_GO_TO_COORD_ANY_MEANS;
const WALKING: Addr = vise::TASK::IS_PED_WALKING;
const RUNNING: Addr = vise::TASK::IS_PED_RUNNING;
const SPRINTING: Addr = vise::TASK::IS_PED_SPRINTING;

fn xyz([x, y, z, _]: [f32; 4]) -> Point {
    [x, y, z]
}
fn horizontal(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
// Roadwalk IDs also cover businesses, operations and special entrances.
// Keep previously recorded routes stable as new ways are appended.
fn way(i: usize) -> Option<&'static shopentry::Way> {
    let index = match i {
        0..=33 => i,
        55..=57 => 34 + i - 55,
        62..=63 => 37 + i - 62,
        _ => return None,
    };
    shopentry::WAYS.get(index)
}
fn site(i: usize) -> (&'static str, Point) {
    if let Some(w) = way(i) {
        return (w.name, xyz(w.street()));
    }
    match i {
        34..=47 => {
            let b = &business::BUSINESSES[i - 34];
            (b.name, xyz(b.spot))
        }
        48..=54 => {
            let o = &shopempire::OPS[i - 48];
            (o.name, o.entrance())
        }
        58 => ("Northern Airfield", hangar::PICKUP),
        59 => ("Parking lot", lot::ORIGIN),
        61 => (gallery::NAME, gallery::ENTRANCE),
        _ => ("Private island", shopisland::SITE),
    }
}
fn reached(i: usize, p: Point) -> bool {
    if let Some(w) = way(i) {
        return w.approach(p).1.is_some();
    }
    let (_, to) = site(i);
    match i {
        34..=47 => business::near(p, business::BUSINESSES[i - 34].spot),
        48..=54 => {
            horizontal(p, to) < shopempire::NEAR && (p[2] - to[2]).abs() < shopempire::NEAR_Z
        }
        61 => dist(p, to) < 2.15,
        _ => horizontal(p, to) < 2.5 && (p[2] - to[2]).abs() < 2.5,
    }
}
#[derive(Default)]
struct Trial {
    path: Vec<Point>,
    leg: usize,
    hint: Option<Point>,
    index: usize,
    phase: u8,
    since: u64,
    scene: bool,
    search: usize,
    respawned: bool,
    survey: bool,
    id: usize,
    target: Point,
    overview: u8,
    road: Point,
    start: Point,
    last: Point,
    last_at: u64,
    changed_at: u64,
    anchor: Point,
    best: f32,
    walk: f32,
    moved: f32,
    good_since: Option<u64>,
    retries: u32,
    next_log: u64,
}
impl Trial {
    fn phase(&mut self, phase: u8, t: u64) {
        self.phase = phase;
        self.since = t;
    }
    fn end(&mut self, i: usize, t: u64, p: Point, why: &str) {
        let why = if why == "reached" && self.survey {
            "check_road_photo"
        } else {
            why
        };
        let outcome = if why == "reached" { "PASS" } else { "FAIL" };
        let name = site(i).0;
        tracing::info!(
            "roadwalk: {outcome} {i} {name} {why} at {p:.2?} nearest {:.2} walked {:.2} moved {:.2} w{t}",
            self.best,
            self.walk,
            self.moved
        );
        *self = Self {
            index: self.index + 1,
            since: t + 550,
            ..Default::default()
        };
    }
}

// Expand the road search each tick. A sparse set of probes misses roads
// around the motel and the Watson gate. The game's returned node (not the
// probe coordinate) supplies the ground-level start even for explicit hints.
unsafe fn road(image: usize, to: Point, hint: Option<Point>, search: usize) -> Option<Point> {
    let from = hint.unwrap_or(to);
    let mut best = None;
    let mut cost = f32::INFINITY;
    let mut candidates = 0;
    let ring = search % 12;
    let radius = [
        16., 27., 41., 55., 70., 87., 103., 120., 137., 156., 177., 200.,
    ][ring];
    let count = if ring < 3 { 32 } else { 64 };
    for j in 0..=count {
        let angle = std::f32::consts::TAU * (j as f32 + 0.125 * search as f32) / count as f32;
        let r = if j == count { 0. } else { radius };
        let x = from[0] + r * angle.cos();
        let y = from[1] + r * angle.sin();
        let q = [x, y, if search / 12 % 2 == 1 { -201. } else { from[2] }];
        // Check local streets as well as the main roads used for rides.
        // Otherwise the nearest eligible node may sit on a raised freeway.
        for flags in [0, 1] {
            let Some((p, _)) = (unsafe { rides::node_with_flags(image, q, flags) }) else {
                continue;
            };
            if hint.is_some_and(|h| horizontal(h, p) > 18.) {
                continue;
            }
            let d = horizontal(p, to);
            if !(10.0..=280.0).contains(&d) || (p[2] - to[2]).abs() > 36. {
                continue;
            }
            let score = hint.map_or((d - 16.).abs() + 1.8 * (p[2] + 1. - to[2]).abs(), |h| {
                dist(h, p)
            });
            candidates += 1;
            if score < cost {
                cost = score;
                best = Some(p);
            }
        }
    }
    // Road nodes can be very sparse in this area. The road surface itself
    // also counts if the title identifies it as road at the ray-hit floor.
    if best.is_none_or(|p| horizontal(p, to) > 42.)
        && image + ON_ROAD != 0
        && image + LOS_PROBE != 0
        && image + SHAPE_RESULT != 0
        && ring < 5
    {
        for j in 0..=16 {
            let theta = std::f32::consts::TAU * (j as f32 + 0.25 * (search / 12) as f32) / 16.;
            let r = if j == 16 { 0. } else { radius };
            let x = from[0] + r * theta.cos();
            let y = from[1] + r * theta.sin();
            if (x - to[0]).hypot(y - to[1]) < 10. {
                continue;
            }
            // SAFETY: same world ray and vector ABI as the room survey.
            let Some((_, p)) =
                (unsafe { ray(image, [x, y, from[2] + 6.], [x, y, from[2] - 14.], 1) })
            else {
                continue;
            };
            if (p[0] - x).abs() > 0.2 || (p[1] - y).abs() > 0.2 || (p[2] - from[2]).abs() > 13. {
                continue;
            }
            let d = horizontal(p, to);
            if !(10.0..=280.0).contains(&d) {
                continue;
            }
            let score = hint.map_or((d - 16.).abs() + 1.8 * (p[2] + 1. - to[2]).abs(), |h| {
                dist(h, p)
            });
            if hint.is_some_and(|h| horizontal(h, p) > 18.) {
                continue;
            }
            if score < cost && unsafe { call(image + ON_ROAD, &place(p))[0] & 255 != 0 } {
                cost = score;
                best = Some(p);
                candidates = 0;
            }
        }
        if candidates == 0 && best.is_some() {
            tracing::info!("roadwalk: verified by road surface probe");
        }
    }
    if candidates > 0 {
        tracing::info!(
            "roadwalk: ring {ring} on sweep {} returned {candidates} road candidates",
            search / 12
        );
    }
    best
}

fn hints(key: &str, id: usize) -> Vec<Point> {
    let raw = switch(key).unwrap_or_default();
    raw.split('|')
        .filter_map(|r| r.split_once(':'))
        .filter(|(i, _)| i.parse::<usize>() == Ok(id))
        .flat_map(|(_, coords)| coords.split([';', '/']))
        .filter_map(|q| {
            let [x, y, z]: [&str; 3] = q.split(',').collect::<Vec<_>>().try_into().ok()?;
            let p: Point = [x.parse().ok()?, y.parse().ok()?, z.parse().ok()?];
            p.iter()
                .all(|v| v.is_finite() && v.abs() < 20000.)
                .then_some(p)
        })
        .collect()
}
unsafe fn straight(image: usize, [a, b]: [u64; 2], point: Point) {
    let [xy, z] = place(point);
    let pace = u64::from(1.0f32.to_bits()) | (30_000u64 << 32);
    unsafe {
        call(
            image + STRAIGHT,
            &[
                a,
                b,
                xy,
                z,
                pace,
                1,
                u64::from(40_000.0f32.to_bits()),
                0,
                0,
                0,
                0,
                0,
            ],
        );
    }
}

// The long-range task can try to take a car beyond 50 metres. Keep
// consecutive destinations close enough to remain a walking task.
fn short_legs(start: Point, via: &[Point], to: Point) -> Vec<Point> {
    let mut result = Vec::new();
    let mut a = start;
    for &b in via.iter().chain(std::iter::once(&to)) {
        let n = (dist(a, b) / 38.).ceil() as usize;
        for k in 1..n {
            result.push(std::array::from_fn(|j| {
                a[j] + (b[j] - a[j]) * k as f32 / n as f32
            }));
        }
        result.push(b);
        a = b;
    }
    result.pop();
    result
}

unsafe fn walk(image: usize, me: [u64; 2], point: Point) {
    let [xy, z] = place(point);
    unsafe {
        call(
            image + WALK_TO,
            &[
                me[0],
                me[1],
                xy,
                z,
                u64::from(1f32.to_bits()),
                0,
                0,
                0,
                0,
                0,
            ],
        );
    }
}

static RUN: OnceLock<std::sync::Mutex<Trial>> = OnceLock::new();

// One north-up view of the actual driveway during the road spawn. This
// documents fences and alternate approaches without moving the player.
// Only the rooms maker can own the camera. Release before the start photo.
pub(super) unsafe fn overview(image: usize, rooms: &mut Rooms, t: u64) {
    let Some(run) = RUN.get() else { return };
    let mut s = run.lock().unwrap_or_else(|e| e.into_inner());
    let age = t.saturating_sub(s.since);
    if s.phase != 2 || age >= 1650 {
        if matches!(s.overview, 1 | 2) {
            unsafe { cam_off(image, rooms) };
            s.overview = 3;
        }
        return;
    }
    if s.overview == 0 && !rooms.cam_on && !s.respawned && age < 850 {
        let to = s.target;
        let x = (to[0] + s.road[0]) * 0.5;
        let y = (to[1] + s.road[1]) * 0.5;
        let z = to[2];
        let h = (horizontal(to, s.road) + 53.).clamp(88., 180.);
        if unsafe { cam_point(image, rooms, [x, y - 2., z + h], [x, y, z], 60.) } {
            s.overview = 1;
        }
    }
    if s.overview == 1 && age >= 1050 {
        shot("roadwalk overview");
        tracing::info!("roadwalk: overview {} w{t}", s.id);
        s.overview = 2;
    }
}

// In the signed garage hall the player reports no interior ID, even
// though the room at his feet is ready. Check the floor and ceiling
// measured behind the shutter in 195533-925 at both ends of a 1 s hold.
unsafe fn pegassi_hall(image: usize, p: Point, expected: u32) -> bool {
    let [x, y, z] = p;
    if image + LOS_PROBE == 0
        || image + SHAPE_RESULT == 0
        || image + IS_INTERIOR_READY == 0
        || dist(p, [3.0, -1002.5, 5.33]) > 0.4
    {
        return false;
    }
    // SAFETY: same live game and maker-thread native bindings as the walk.
    unsafe {
        let room = call(image + GET_INTERIOR_AT_COORDS, &place(p))[0] as u32;
        let ready =
            room == expected && call(image + IS_INTERIOR_READY, &[room as u64])[0] & 255 != 0;
        let floor = ray(image, p, [x, y, z - 2.], 1);
        let ceiling = ray(image, p, [x, y, z + 4.], 1);
        tracing::info!(
            "roadwalk: hall {room:#x} ready {ready} floor {floor:.2?} ceiling {ceiling:.2?}"
        );
        ready
            && floor.is_some_and(|(_, q)| (q[2] - 4.30).abs() < 0.15)
            && ceiling.is_some_and(|(_, q)| (q[2] - 8.53).abs() < 0.25)
    }
}

pub(super) unsafe fn tick(image: usize, me: [u64; 2], p: Point, t: u64) {
    static IDS: OnceLock<Vec<usize>> = OnceLock::new();
    let ids = IDS.get_or_init(|| {
        if switch("LARP_TEST_DND").as_deref() != Some("1") {
            return vec![];
        }
        switch("LARP_PROPERTY_WALK")
            .unwrap_or_default()
            .split(',')
            .filter_map(|v| v.parse::<usize>().ok())
            .filter(|i| *i <= 63)
            .collect()
    });
    if ids.is_empty() || t < 12500 {
        return;
    }
    let mut s = RUN
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if s.index >= ids.len() {
        if s.index == ids.len() {
            tracing::info!("roadwalk: done");
            s.index += 1;
        }
        return;
    }
    let i = ids[s.index];
    let (name, to) = site(i);
    if t < s.since {
        return;
    }
    let age = t - s.since;
    if [
        LOAD,
        LOADED,
        STOP,
        SET_FOCUS,
        CLEAR_FOCUS,
        FREEZE_ENTITY_POSITION,
        ROAD,
        STRAIGHT,
        WALK_TO,
        WALKING,
        RUNNING,
        SPRINTING,
        cruise::IS_PED_ON_FOOT,
        REQUEST_COLLISION_AT_COORD,
        SET_ENTITY_COORDS,
        CLEAR_PED_TASKS_NOW,
    ]
    .iter()
    .any(|&a| image + a == 0)
    {
        s.end(i, t, p, "unavailable");
        return;
    }
    // SAFETY: the existing rooms maker supplied a current local player.
    // All calls below use the same layouts as the normal shop telemetry.
    unsafe {
        match s.phase {
            0 => {
                s.hint = hints("LARP_PROPERTY_ROADS", i).first().copied();
                s.path = hints("LARP_PROPERTY_PATHS", i);
                let q = place(to);
                call(image + CLEAR_PED_TASKS_NOW, &[me[0], me[1], 0, 0]);
                // NEW_LOAD_SCENE alone loads geometry but remote path nodes
                // can stay unloaded. Keep focus until the player is on the road.
                call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 1]);
                call(image + REQUEST_COLLISION_AT_COORD, &q);
                call(image + SET_FOCUS, &[q[0], q[1], 0, 0]);
                s.scene =
                    call(image + LOAD, &[q[0], q[1], u64::from(140f32.to_bits()), 0])[0] & 255 != 0;
                tracing::info!(
                    "roadwalk: begin {i} {name} target {to:.2?} scene {} w{t}",
                    s.scene
                );
                s.phase(1, t);
            }
            1 => {
                if age < 1300 || (s.scene && age < 2400 && call(image + LOADED, &[])[0] & 255 == 0)
                {
                    return;
                }
                let node = if i == 60 {
                    Some(shopisland::LANDING)
                } else {
                    let candidate = road(image, to, s.hint, s.search);
                    s.search += 1;
                    candidate
                };
                if node.is_none() && age < if s.hint.is_some() { 4600 } else { 8400 } {
                    call(image + REQUEST_COLLISION_AT_COORD, &place(to));
                    return;
                }
                if s.scene {
                    call(image + STOP, &[]);
                    s.scene = false;
                }
                // A surveyed street coordinate can be checked in person when
                // distant nodes do not stream. This requires separate photo
                // review if the road query still fails after arrival.
                let node = node.or_else(|| {
                    let start = s
                        .hint
                        .filter(|&q| (10.0..=150.).contains(&horizontal(q, to)))?;
                    s.survey = true;
                    tracing::info!("roadwalk: checking surveyed street {i} {start:.2?}");
                    Some(start)
                });
                let Some(node) = node else {
                    call(image + CLEAR_FOCUS, &[]);
                    call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
                    s.end(i, t, p, "no_road");
                    return;
                };
                s.road = node;
                s.id = i;
                s.target = to;
                let [x, y, z] = node;
                let q = place([x, y, z + 0.45]);
                call(image + REQUEST_COLLISION_AT_COORD, &q);
                call(
                    image + SET_ENTITY_COORDS,
                    &[me[0], me[1], q[0], q[1], 0, 0, 0, 0, 0],
                );
                call(image + CLEAR_FOCUS, &[]);
                call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
                tracing::info!(
                    "roadwalk: spawn {i} {node:.2?} range {:.2} w{t}",
                    horizontal(to, node)
                );
                s.phase(2, t);
            }
            2 => {
                // A remote stream can keep the ped frozen even after an
                // immediate release. Wait for gravity to settle before walking.
                if age < 2100 {
                    call(image + REQUEST_COLLISION_AT_COORD, &place(s.road));
                    call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
                    return;
                }
                if !s.respawned && (dist(p, s.road) > 3. || (p[2] - s.road[2] - 1.48).abs() < 0.035)
                {
                    // A title-side warp or a frozen spawn. Before starting the
                    // trial, put the player back on the very same road node.
                    let [x, y, z] = s.road;
                    let q = place([x, y, z + 0.15]);
                    call(image + CLEAR_PED_TASKS_NOW, &[me[0], me[1], 0, 0]);
                    call(
                        image + SET_ENTITY_COORDS,
                        &[me[0], me[1], q[0], q[1], 0, 0, 0, 0, 0],
                    );
                    call(image + FREEZE_ENTITY_POSITION, &[me[0], me[1], 0]);
                    tracing::info!("roadwalk: reset {i} before walk at same road w{t}");
                    s.respawned = true;
                    s.phase(2, t);
                    return;
                }
                if horizontal(p, s.road) > 4.
                    || (p[2] - s.road[2]).abs() > 3.
                    || call(image + cruise::IS_PED_ON_FOOT, &me)[0] & 255 == 0
                {
                    if age > 5500 {
                        s.end(i, t, p, "unstable_start");
                    }
                    return;
                }
                if let Some(w) = way(i) {
                    tracing::info!("roadwalk: deed {i} owned {}", shopentry::owned(w.key));
                }
                if s.survey {
                    let ground = [p[0], p[1], p[2] - 1.];
                    if image + ON_ROAD != 0 && call(image + ON_ROAD, &place(ground))[0] & 255 != 0 {
                        tracing::info!("roadwalk: confirmed surveyed street {i}");
                        s.survey = false;
                    }
                }
                s.path = short_legs(p, &s.path, to);
                s.start = p;
                s.last = p;
                s.last_at = t;
                s.changed_at = t;
                s.anchor = p;
                s.best = dist(to, p);
                shot("roadwalk start");
                walk(image, me, s.path.first().copied().unwrap_or(to));
                tracing::info!("roadwalk: start {i} {p:.2?} w{t}");
                s.phase(3, t);
            }
            4..=7 => {
                if age < 1000 {
                    return;
                }
                let inside = if i == 61 {
                    gallery::landing()
                } else if let Some(w) = way(i) {
                    xyz(w.inside())
                } else {
                    s.end(i, t, p, "missing_way");
                    return;
                };
                let here = call(image + GET_INTERIOR_FROM_ENTITY, &me)[0] as u32;
                let anchor = way(i).map_or(inside, |w| xyz(w.shell_anchor()));
                let expected = call(image + GET_INTERIOR_AT_COORDS, &place(anchor))[0] as u32;
                let enter = format!("Hold Y   Enter {name}");
                let leave = if i == 61 {
                    String::from("Hold Y   Return to street")
                } else {
                    format!("Hold Y   Leave {name}")
                };
                let standing = call(image + cruise::IS_PED_ON_FOOT, &me)[0] & 255 != 0;
                let back = standing && reached(i, p) && (i == 61 || dist(p, s.last) < 1.25);
                let within = if i == 61 {
                    standing && dist(p, inside) < 0.4
                } else {
                    standing
                        && expected != 0
                        && dist(inside, p) < 2.0
                        && (here == expected
                            || (i == 57
                                && here == 0
                                && matches!(s.phase, 5 | 6)
                                && pegassi_hall(image, p, expected)))
                };
                if t >= s.next_log {
                    tracing::info!(
                        "roadwalk: door {i} phase {} {p:.2?} interior {here:#x} expected {expected:#x} w{t}",
                        s.phase
                    );
                    s.next_log = t + 1000;
                }
                use crate::shopprompt::test_door;
                if s.phase == 4 && back && test_door(&enter, true) {
                    s.phase(5, t);
                } else if s.phase == 5 && within && test_door(&leave, false) {
                    shot("roadwalk inside");
                    tracing::info!("roadwalk: inside {i} {p:.2?} interior {here:#x} w{t}");
                    s.phase(6, t);
                } else if s.phase == 6 && within && test_door(&leave, true) {
                    s.phase(7, t);
                } else if s.phase == 7 && back && test_door(&enter, false) {
                    shot("roadwalk exit");
                    tracing::info!("roadwalk: exit {i} {p:.2?} w{t}");
                    let arrived = s.last;
                    s.end(i, t, arrived, "reached");
                } else if age
                    > (if i == 61 && s.phase == 4 {
                        35000
                    } else {
                        12500
                    })
                {
                    shot("roadwalk failed door");
                    s.end(i, t, p, "door_check");
                }
            }
            _ => {
                let d = dist(to, p);
                let step = horizontal(p, s.last);
                let dt = t.saturating_sub(s.last_at);
                let foot = call(image + cruise::IS_PED_ON_FOOT, &me)[0] & 255 != 0;
                let gait =
                    [WALKING, RUNNING, SPRINTING].map(|a| call(image + a, &me)[0] & 255 != 0);
                if t >= s.next_log {
                    tracing::info!(
                        "roadwalk: step {i} {p:.2?} d {d:.2} foot {foot} gait {gait:?} w{t}"
                    );
                    s.next_log = t + 500;
                }
                if !foot
                    || step > 0.9 + dt as f32 * 0.006
                    || (p[2] - s.last[2]).abs() > 2.5
                    || dt > 1100
                {
                    shot("roadwalk interrupted");
                    s.end(i, t, p, "discontinuity");
                    return;
                }
                if gait[0] {
                    s.walk += step;
                }
                s.moved += step;
                s.last = p;
                s.last_at = t;
                s.best = s.best.min(d);
                if dist(s.anchor, p) > 0.45 {
                    s.changed_at = t;
                    s.anchor = p;
                }
                if reached(i, p) {
                    if t - *s.good_since.get_or_insert(t) >= 700
                        && s.walk > 3.0
                        && horizontal(s.start, p) > 5.0
                    {
                        if matches!(i, 16 | 55..=57 | 61..=63) {
                            // Save the end of the measured walk before using
                            // either door. Never walk-task the interior.
                            call(image + CLEAR_PED_TASKS_NOW, &[me[0], me[1], 0, 0]);
                            shot("roadwalk entrance");
                            tracing::info!("roadwalk: entrance {i} {p:.2?} w{t}");
                            s.phase(4, t);
                        } else {
                            s.end(i, t, p, "reached");
                        }
                        return;
                    }
                } else {
                    s.good_since = None;
                }
                let goal = s.path.get(s.leg).copied().unwrap_or(to);
                if s.leg < s.path.len() && horizontal(goal, p) < 1.2 && (goal[2] - p[2]).abs() < 1.8
                {
                    s.leg += 1;
                    s.retries = 0;
                    s.changed_at = t;
                    let next = s.path.get(s.leg).copied().unwrap_or(to);
                    tracing::info!("roadwalk: next {i} {next:.2?} w{t}");
                    walk(image, me, next);
                } else if t - s.changed_at > 2600 && s.retries == 0 {
                    s.retries += 1;
                    if horizontal(goal, p) < 40.0 {
                        straight(image, me, goal);
                    } else {
                        walk(image, me, goal);
                    }
                }
                if t - s.changed_at > 6600
                    || age
                        > 14000 + (dist(to, s.start) * 1600.) as u64 + 10000 * s.path.len() as u64
                {
                    shot("roadwalk blocked");
                    s.end(i, t, p, "blocked");
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_walking_legs_short_and_keep_the_stairs() {
        let start = [121., 1., 9.];
        let stairs = [[2., 12., 4.], [3., 12., 7.]];
        let end = [6., 14., 7.];
        let mut route = short_legs(start, &stairs, end);
        assert!(route.ends_with(&stairs));
        route.insert(0, start);
        route.push(end);
        assert!(route.windows(2).all(|s| dist(s[0], s[1]) <= 38.01));
        assert!(short_legs([1., 2., 3.], &[], [2., 3., 4.]).is_empty());
    }

    #[test]
    fn each_walk_targets_the_entrance_and_avoids_the_wrong_floor() {
        assert_eq!(shopentry::WAYS.len(), 39);
        assert_eq!(business::BUSINESSES.len(), 14);
        assert_eq!(shopempire::OPS.len(), 7);
        for i in 0..=63 {
            let (name, p) = site(i);
            assert!(reached(i, p), "{name}");
            assert!(!reached(i, [p[0], p[1], p[2] + 8.]), "{name}");
        }
        assert_eq!(site(22).1, xyz(shopentry::WATSON_GATE));
        assert_eq!(way(62).unwrap().key, shopentry::STARFISH_MANSION);
        assert_eq!(way(63).unwrap().key, shopentry::TALLALOKO_BUNGALOW);
        assert!(!reached(33, [-1137.22, 207.24, 3.01]));
    }
}
