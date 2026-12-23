//! The Motor Gallery. Stream the installation only at its own site.
//! The slow maker owns creation and cleanup. A shared frame clock drives
//! the brushed steel platforms and their matching parked-car exhibits.
use super::building::{self, Action, Building, State};
use super::{Extra, PropState, Rooms, call, lottest::gallery_cars, mm3, place};
use crate::modaddr::{Addr, vise};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU8, Ordering},
};

pub(crate) const KEY: u32 = 0x504d_4701;
pub(crate) const NAME: &str = "The Motor Gallery";
pub(crate) const ABOUT: &str = "We found a better use for your depreciation. Three floors. Eighteen turntables for cars from your garages. Take the lift at Sunrise Premium Autos. Inside, the side lifts change floors. The center lift goes to the street. Display only.";
const TABLE: &str = "prop_am_ld_car_turntable_01a";
pub(super) const LIGHT: Addr = vise::GRAPHICS::DRAW_LIGHT_WITH_RANGE;
const HOUR: Addr = vise::CLOCK::GET_CLOCK_HOURS;
const MINUTE: Addr = vise::CLOCK::GET_CLOCK_MINUTES;
const TIMER: Addr = vise::MISC::GET_GAME_TIMER;
const COUNT: usize = 6;
const LEVELS: usize = 3;
pub(super) const CAPACITY: usize = LEVELS * COUNT;
const PITCH: f32 = 3.90;
const LIFT_SPACING: f32 = 3.70;
const fn height(level: usize) -> f32 {
    level as f32 * PITCH
}
fn bay(i: usize, z: f32) -> Point {
    let [x, y] = BAYS[i % COUNT];
    [x, y, z + height(i / COUNT)]
}
fn floor_at(z: f32) -> Option<usize> {
    let z = z - CENTER[2] - LANDING[2];
    (0..LEVELS).find(|&floor| (z - height(floor)).abs() < PITCH * 0.5)
}
type Point = [f32; 3];
type Handle = [u64; 2];
const EMPTY: Handle = [0; 2];

fn world([x, y, z]: Point) -> Point {
    let (s, c) = YAW.to_radians().sin_cos();
    [
        CENTER[0] + x * c - y * s,
        CENTER[1] + x * s + y * c,
        CENTER[2] + z,
    ]
}

const GALLERY: Building = Building {
    name: "pm_motor_gallery_03",
    min: [-18.81, -12.555, -4.05],
    max: [18.81, 12.555, 11.70],
};

// Require all contact points on the one registered shell before adding
// exhibits. In particular, reject a solid bounding box with no usable room.
fn shell_contacts(mut hit: impl FnMut(Point, Point, Point) -> bool) -> bool {
    for level in 0..LEVELS {
        let mut hit = |mut a: Point, mut b: Point, mut p: Point| {
            for pt in [&mut a, &mut b, &mut p] {
                pt[2] += height(level);
            }
            hit(a, b, p)
        };
        for [x, y] in BAYS.into_iter().chain([
            [-16.8, 0.],
            [0., 0.],
            [16.8, 0.],
            [-16., -11.],
            [16., 11.],
            [-16., 11.],
            [16., -11.],
        ]) {
            if !hit([x, y, 0.7], [x, y, -0.3], [x, y, 0.])
                || !hit([x, y, 2.9], [x, y, 3.85], [x, y, 3.6])
            {
                return false;
            }
        }
        for side in [-1., 1.] {
            for z in [0.3, 1.6, 3.3] {
                for x in [-17., -10., 0., 10., 17.] {
                    if !hit(
                        [x, side * 11.9, z],
                        [x, side * 12.7, z],
                        [x, side * 12.35, z],
                    ) {
                        return false;
                    }
                }
                for y in [-11., -6.1, -5.8, 0., 5.8, 6.1, 11.] {
                    if !hit(
                        [side * 17.4, y, z],
                        [side * 18.2, y, z],
                        [side * 17.86, y, z],
                    ) {
                        return false;
                    }
                }
            }
        }
    }
    true
}

fn stories(scaled: bool, single: bool) -> usize {
    if single || scaled { LEVELS } else { 1 }
}

fn site_parts(scaled: bool, single: bool) -> Vec<Extra> {
    let mut parts = Vec::new();
    let mut add = |model: &str, at: Point, heading: f32, tilt: f32| {
        parts.push(Extra {
            model: mm3(model),
            at: world(at),
            heading: heading + YAW,
            nosnap: true,
            tilt,
            ..Extra::PLAIN
        })
    };
    if single {
        add(GALLERY.name, [0.; 3], 0., 0.);
    } else if scaled {
        tower(&mut add);
    } else {
        // Older hosts without scaling retain the verified ground-floor room.
        shell(&mut add);
    }
    let levels = stories(scaled, single);
    for i in 0..levels * COUNT {
        // Survey measured the model at -0.02515..+0.07486 from its pivot.
        add(TABLE, bay(i, 0.033), 0., 0.);
    }
    for level in 0..levels {
        details(&mut add, level, levels, scaled);
    }
    parts
}

fn headings(ms: u32) -> [f32; CAPACITY] {
    let base = (ms % 48_000) as f32 * (360. / 48_000.);
    std::array::from_fn(|i| {
        (YAW + base + [48., 132., 78., 220., 310., 158.][i % COUNT] + 35. * (i / COUNT) as f32)
            .rem_euclid(360.)
    })
}

// The exhibits have no route to catch up with. After a long pause or a
// missed callback resume from the displayed angle instead of snapping.
#[derive(Default)]
struct TurnClock {
    last: Option<u32>,
    // Keep eighths of a millisecond so a fractional step is never lost.
    ticks: u32,
    intervals: [u32; 8],
    cursor: usize,
}

impl TurnClock {
    fn phase(&self) -> u32 {
        self.ticks / 8
    }

    fn advance(&mut self, ms: u32) -> u32 {
        let Some(last) = self.last.replace(ms) else {
            self.ticks = (ms % 48_000) * 8;
            return self.phase();
        };
        let elapsed = ms.wrapping_sub(last);
        if elapsed == 0 {
            return self.phase();
        }
        // Spread a late update across eight frames. A pause or a timer
        // reset gets one normal step, never the time spent off screen.
        if self.intervals[0] == 0 {
            self.intervals.fill(elapsed.min(50));
        }
        if elapsed <= 100 {
            self.intervals[self.cursor] = elapsed;
            self.cursor = (self.cursor + 1) % self.intervals.len();
        }
        let step = self.intervals.iter().sum::<u32>().min(8 * 50);
        self.ticks = (self.ticks + step) % (48_000 * 8);
        self.phase()
    }
}

#[derive(Default)]
struct Exhibit {
    structure: State,
    // Only the floor that passed the landing probe can admit a visitor.
    support: [Handle; LEVELS],
    visible: bool,
    tables: [Handle; CAPACITY],
    frame: Option<u32>,
    clock: TurnClock,
    trace_motion: bool,
    eye: Point,
    daylight: f32,
    levels: usize,
    probe_at: Option<u64>,
    probed: bool,
    last_report: u64,
    count: usize,
}
static EXHIBIT: Mutex<Option<Exhibit>> = Mutex::new(None);
// Both ordinary script ticks and passive reads already consult this one
// gate. Keep the two sites independent, including during a change of slot.
const GALLERY_BIT: u8 = 1;
pub(super) const MANSION_BIT: u8 = 2;
static VISIBLE: AtomicU8 = AtomicU8::new(0);

fn set_visible(flags: &AtomicU8, bit: u8, on: bool) {
    if on {
        flags.fetch_or(bit, Ordering::Release);
    } else {
        flags.fetch_and(!bit, Ordering::Release);
    }
}

pub(super) fn mansion_lights(on: bool) {
    set_visible(&VISIBLE, MANSION_BIT, on);
}

pub(super) fn visible() -> bool {
    VISIBLE.load(Ordering::Relaxed) != 0
}

/// # Safety
/// Read the clock on the game's live script thread.
pub(super) unsafe fn daylight(image: usize) -> f32 {
    // Outdoor exposure falls substantially at night. Ramp smoothly so
    // the ring light doesn't wash out the paint after sunset.
    if image + HOUR != 0 && image + MINUTE != 0 {
        let h = unsafe { call(image + HOUR, &[])[0] as u32 % 24 } as f32;
        let m = unsafe { call(image + MINUTE, &[])[0] as u32 % 60 } as f32;
        let hour = h + m / 60.;
        0.14 + 0.86 * ((hour - 5.5).min(20.5 - hour) / 2.5).clamp(0., 1.)
    } else {
        0.35
    }
}

/// # Safety
/// Called on the rooms maker thread with the current player and script context.
pub(super) unsafe fn tick(
    image: usize,
    native: usize,
    me: Handle,
    pos: Point,
    rooms: &Rooms,
    now: u64,
) {
    let mut guard = EXHIBIT.lock().unwrap_or_else(|e| e.into_inner());
    let dist = super::dist(pos, CENTER);
    let wanted = dist < if guard.is_some() { 140. } else { 110. } && crate::shopentry::owned(KEY);
    if !wanted {
        if guard.take().is_some() {
            FLOOR_READY.store(false, Ordering::Release);
            set_visible(&VISIBLE, GALLERY_BIT, false);
            super::set_site_extras(KEY, Vec::new());
            super::set_site(KEY, CENTER, 0.);
            tracing::info!("gallery: closed");
        }
        drop(guard);
        unsafe { gallery_cars::tick(image, native, me, now, &[]) };
        return;
    }
    let s = guard.get_or_insert_with(Exhibit::default);
    let scaled = image + super::SET_OBJECT_SCALE != 0;
    if s.structure == State::New {
        super::set_site(KEY, CENTER, 150.);
    }
    let action = unsafe {
        GALLERY.prepare(
            &mut s.structure,
            image,
            KEY,
            CENTER,
            YAW,
            rooms,
            now,
            |shell| {
                shell_contacts(|a, b, target| {
                    building::contact(image, world(a), world(b)).is_some_and(|(entity, p)| {
                        entity == shell && super::dist(p, world(target)) < 0.09
                    })
                })
            },
        )
    };
    match action {
        Action::Wait => return,
        Action::Install { single } => {
            let mut parts = site_parts(scaled, single);
            if image + COLLISION == 0 {
                parts.retain(|part| part.model != mm3(STONE));
            }
            tracing::info!(
                "gallery: opening, {} pieces, single shell {single}",
                parts.len()
            );
            super::set_site_extras(KEY, parts);
        }
        Action::Live => {}
    }
    let single = matches!(s.structure, State::Single(_));
    let levels = stories(scaled, single);
    let active = levels * COUNT;
    let table = mm3(TABLE);
    let floor = mm3(FLOOR);
    let slab = mm3(DECK);
    let end = mm3(MARBLE);
    let wall = mm3(WALL);
    let glass = mm3(GLASS);
    let window = mm3(WINDOW);
    let mut made = 0;
    let mut floors = 0;
    let mut ceilings = 0;
    let mut ends = 0;
    let mut panes = 0;
    let mut supported = [false; LEVELS];
    let mut slabs = 0;
    let mut columns = 0;
    let mut windows = 0;
    let pillar = mm3(PILLAR);
    s.tables.fill(EMPTY);
    let live = |p: &&super::Prop| {
        p.extra == Some(KEY)
            && p.state == PropState::Made
            && p.until > now
            && p.entity[0] != 0
            && p.furniture.is_none()
            && !p.preview
    };
    for p in rooms.props.iter().filter(live) {
        made += 1;
        if p.model == floor && p.tilt == 90. {
            floors += 1;
        }
        if p.model == floor && p.tilt == -90. {
            ceilings += 1;
        }
        if p.model == wall && p.tilt == 0. && p.at[2] >= CENTER[2] - 0.01 {
            ends += 1;
        }
        if p.model == slab && p.tilt == 90. {
            slabs += 1;
        }
        if p.model == end {
            ends += 1;
        }
        if p.model == pillar {
            columns += 1;
        }
        if p.model == glass {
            panes += 1;
        }
        if p.model == window {
            windows += 1;
        }
        if p.model == table
            && let Some(i) = (0..active).find(|&i| super::dist(p.at, world(bay(i, 0.033))) < 0.02)
        {
            s.tables[i] = p.entity;
        }
        for (j, h) in s.support.iter().enumerate() {
            supported[j] |= p.entity == *h;
        }
    }
    let enclosed = if single {
        true
    } else if scaled {
        slabs == 10 * (LEVELS + 1)
            && ends == 6
            && windows == 2 * LEVELS
            && panes == END_PANES
            && columns == 4 * LEVELS
    } else {
        floors == 54 && ceilings == 54 && ends == 6 && panes == 10 + 2 * SIDE_PANES && columns == 4
    };
    let ready = enclosed && s.tables[..active].iter().all(|&h| h != EMPTY);
    if !ready || !supported[..levels].iter().all(|v| *v) {
        s.support = [EMPTY; LEVELS];
        FLOOR_READY.store(false, Ordering::Release);
    }
    if ready
        && !FLOOR_READY.load(Ordering::Acquire)
        && image + super::LOS_PROBE != 0
        && image + super::SHAPE_RESULT != 0
    {
        let mut supports = [EMPTY; LEVELS];
        for (level, target) in supports[..levels].iter_mut().enumerate() {
            let hit = unsafe { landing_hit(image, level) };
            if now >= s.last_report {
                tracing::info!("gallery: landing ray {} {hit:?}", level + 1);
            }
            if let Some((entity, _)) = hit
                && match s.structure {
                    State::Single(h) => h == entity,
                    State::Parts => rooms.props.iter().filter(live).any(|p| {
                        p.entity == entity
                            && p.model == (if scaled { slab } else { floor })
                            && p.tilt == 90.
                    }),
                    _ => false,
                }
            {
                *target = entity;
            }
        }
        if supports[..levels].iter().all(|&h| h != EMPTY) {
            s.support = supports;
            tracing::info!("gallery: landing ready Some({supports:?}), {levels} floors");
            FLOOR_READY.store(true, Ordering::Release);
        }
    }
    if ready && scaled && !single && !s.probed {
        let at = *s.probe_at.get_or_insert(now + 3000);
        if now >= at {
            s.probed = true;
            if super::switch("LARP_TEST_DND").as_deref() == Some("1") {
                s.trace_motion = super::switch("LARP_STRETCH").is_some_and(|v| v.contains("cars:"));
                unsafe { probe_windows(image, rooms) };
            }
        }
    }
    s.daylight = unsafe { daylight(image) };
    s.eye = pos;
    s.levels = levels;
    s.visible = ready && FLOOR_READY.load(Ordering::Acquire) && dist < 65.;
    set_visible(&VISIBLE, GALLERY_BIT, s.visible);
    let angle = headings(s.clock.phase());
    let pads: [_; CAPACITY] = std::array::from_fn(|i| {
        let [a, b, c] = world(bay(i, 0.108));
        [a, b, c, angle[i]]
    });
    let count = unsafe {
        gallery_cars::tick(
            image,
            native,
            me,
            now,
            if s.visible { &pads[..active] } else { &[] },
        )
    };
    if now >= s.last_report || count != s.count {
        tracing::info!(
            "gallery: {made} pieces, {} tables, {count} cars, range {dist:.1}, angle {:.1}",
            s.tables.iter().filter(|&&h| h != EMPTY).count(),
            angle[0]
        );
        s.last_report = now + 5000;
        s.count = count;
    }
}

/// Whether a script call draws the lamps of a house and moves the turntables.
/// The lamps last one frame, and some frames have none of the usual reads, so
/// any call will do for them. The turntables read and turn objects, and wait
/// for a usual read.
pub(super) fn drawn(visible: u8, usual: bool) -> [bool; 2] {
    [
        visible & MANSION_BIT != 0,
        usual && visible & GALLERY_BIT != 0,
    ]
}

/// `usual` says whether the call is one of the reads which most frames have.
///
/// # Safety
/// Called inside the script callback, before room scan throttling.
pub(super) unsafe fn frame(image: usize, usual: bool) {
    let [lamps, tables] = drawn(VISIBLE.load(Ordering::Acquire), usual);
    if lamps {
        unsafe { super::mansiontrial::light_frame(image, usual) };
    }
    if !tables
        || image + super::stretch::GET_FRAME_COUNT == 0
        || image + TIMER == 0
    {
        return;
    }
    let Ok(mut g) = EXHIBIT.try_lock() else {
        return;
    };
    let Some(s) = g.as_mut().filter(|s| s.visible) else {
        return;
    };
    unsafe {
        let frame = call(image + super::stretch::GET_FRAME_COUNT, &[])[0] as u32;
        if s.frame == Some(frame) {
            return;
        }
        s.frame = Some(frame);
        let angles = headings(s.clock.advance(call(image + TIMER, &[])[0] as u32));
        let model = mm3(TABLE);
        for (i, &[a, b]) in s.tables.iter().enumerate() {
            if a == 0
                || call(image + super::DOES_ENTITY_EXIST, &[a, b])[0] & 255 == 0
                || call(image + super::GET_ENTITY_MODEL, &[a, b])[0] != model
            {
                continue;
            }
            let r = place([0., 0., angles[i].to_radians()]);
            call(
                image + super::SET_ENTITY_ROTATION,
                &[a, b, r[0], r[1], 2, 1],
            );
        }
        gallery_cars::animate(image, &angles, s.trace_motion.then_some(frame));
        if image + LIGHT != 0 {
            lighting(s.eye, s.levels, |point, [r, g, b], range, power| {
                let q = place(world(point));
                call(
                    image + LIGHT,
                    &[
                        q[0],
                        q[1],
                        r,
                        g,
                        b,
                        range.to_bits().into(),
                        (power * s.daylight).to_bits().into(),
                    ],
                );
            });
        }
    }
}

pub(crate) const ENTRANCE: Point = [-1636.20, -1807.61, 5.35];
const CENTER: Point = [-1604., -1793., 14.05];
const YAW: f32 = 11.;
const BAYS: [[f32; 2]; COUNT] = [
    [-11., 6.2],
    [-11., -6.2],
    [0., 6.2],
    [0., -6.2],
    [11., 6.2],
    [11., -6.2],
];
const LANDING: Point = [-16.8, 0., 1.0];
const WALL: &str = "prefab_am_wall_partition_04d";
const FLOOR: &str = "prop_am_wall_concrete_backdrop_01b";
const GLASS: &str = "am_ext_glass_bk_04_a";
const PANE_WIDTH: f32 = 1.19336;
const SIDE_PANES: usize = 30;
const WINDOW: &str = "glass_frag_ds13_bnk_2m9_0m32";
const RING: &str = "mint_light_ring_01a";
// A ring of competing spotlights can swap the dominant shadow from one
// side of the car to the other as it turns. Use a fixed source on-axis.
const DOWNLIGHT: &str = "prop_am_light_ceiling_recessed_02a";
const PILLAR: &str = "prefab_am_wall_pillar_01";
const DECK: &str = WALL;
const STONE: &str = "prop_am_bk04_stonepanel_05a_1_517x3m";
const STONE_SCALE: f32 = 8.43;
const STONE_WIDTH: f32 = 1.51709 * STONE_SCALE;
const STONE_FACE: f32 = 0.021484 * STONE_SCALE;
const END_PANES: usize = 3;
const GLASS_SCALE: f32 = 3.46;
const COLLISION: Addr = vise::ENTITY::SET_ENTITY_COLLISION;
const MARBLE: &str = "prop_am_bk04_marble_05a_1m517x3";
const LIFT: &str = "mint_bk04_elevator_door_01a";
const WINDOW_SCALE: f32 = 35.84 / 2.9004;
const WINDOW_Y: f32 = 12.37;
// Seat the bottom edge inside the floor. The scaled frame extends past
// the glazing, so centering it on the joint leaves two overlapping panes.
const WINDOW_Z: f32 = -0.395;
const RING_SCALE: f32 = 3.10;
const SLAB_SCALE: f32 = 2.08;
const END_SCALE: f32 = 4.08;
const SLAB_X: f32 = 3.6 * SLAB_SCALE;
const SLAB_Y: f32 = 6. * SLAB_SCALE;
const SLAB_HALF: f32 = 0.105957 * SLAB_SCALE;
const INVINCIBLE: Addr = vise::ENTITY::SET_ENTITY_INVINCIBLE;

/// # Safety
/// Called by the maker with a live gallery entity.
pub(super) unsafe fn scale_piece(image: usize, entity: Handle, model: u64, tilt: f32) {
    let scale = if model == mm3(STONE) {
        // This stone has only one finished face, on local +X. Turn it
        // upward for floors and downward for ceilings. The solid slabs
        // underneath remain the sole walk and lift landing surfaces.
        if image + COLLISION == 0 {
            return;
        }
        let r = place([0., -tilt.to_radians(), (YAW + 90.).to_radians()]);
        unsafe {
            call(image + COLLISION, &[entity[0], entity[1], 0, 1, 0]);
            call(
                image + super::SET_ENTITY_ROTATION,
                &[entity[0], entity[1], r[0], r[1], 2, 1],
            );
        }
        STONE_SCALE
    } else if model == mm3(GLASS) && image + super::SET_OBJECT_SCALE != 0 {
        GLASS_SCALE
    } else if model == mm3(DECK) && tilt == 90. {
        SLAB_SCALE
    } else if model == mm3(MARBLE) {
        END_SCALE
    } else if model == mm3(WINDOW) {
        WINDOW_SCALE
    } else if model == mm3(RING) {
        RING_SCALE
    } else {
        1.
    };
    if scale != 1. {
        unsafe { super::set_object_scale(image, entity, scale) };
    }
    if (model == mm3(WINDOW) || model == mm3(GLASS) || model == mm3(GALLERY.name))
        && image + INVINCIBLE != 0
    {
        unsafe { call(image + INVINCIBLE, &[entity[0], entity[1], 1]) };
    }
}

// Test only. Verify the hit belongs to our pane, not the rooftop, a chair
// or a neighboring wall. These rays must include glass (options = 0).
unsafe fn probe_windows(image: usize, rooms: &Rooms) {
    let slab = mm3(DECK);
    for level in 0..LEVELS {
        let z = height(level);
        let mut supported = 0;
        for col in -5..=5 {
            for row in -3..=3 {
                let x = col as f32 * 3.28;
                let y = row as f32 * 3.59;
                let a = world([x, y, z + 0.006]);
                let b = world([x, y, z - 0.23]);
                let contact = unsafe { building::contact(image, a, b) };
                if let Some((entity, p)) = contact
                    && (p[2] - CENTER[2] - z).abs() < 0.05
                    && rooms.props.iter().any(|v| {
                        v.extra == Some(KEY)
                            && v.model == slab
                            && v.entity == entity
                            && v.tilt == 90.
                    })
                {
                    supported += 1;
                } else {
                    tracing::info!("gallery: missing floor {level} at {x} {y} contact {contact:?}");
                }
            }
        }
        tracing::info!("gallery: floor grid {supported}/77 level {}", level + 1);
        let mut end_hits = 0;
        for y in [-6., -3., 0., 3., 6.] {
            for h in [0.3, 1.6, 3.3] {
                if let Some((entity, _)) = unsafe {
                    building::contact(image, world([17.35, y, z + h]), world([18.45, y, z + h]))
                } && rooms
                    .props
                    .iter()
                    .any(|p| p.extra == Some(KEY) && p.entity == entity && p.model == mm3(GLASS))
                {
                    end_hits += 1;
                }
            }
        }
        tracing::info!("gallery: end glass {end_hits}/15 level {}", level + 1);
        for side in [-1., 1.] {
            let mut hits = 0;
            for x in [-17., -10., 0., 10., 17.] {
                for h in [0.3, 1.6, 3.3] {
                    let a = world([x, side * (WINDOW_Y - 0.45), z + h]);
                    let b = world([x, side * (WINDOW_Y + 0.45), z + h]);
                    let contact = unsafe { building::contact(image, a, b) };
                    if let Some((entity, _)) = contact
                        && rooms.props.iter().any(|v| {
                            v.extra == Some(KEY)
                                && v.model == mm3(WINDOW)
                                && v.entity == entity
                                && (v.at[2] - CENTER[2] - z - WINDOW_Z).abs() < 0.02
                        })
                    {
                        hits += 1;
                    } else {
                        tracing::info!(
                            "gallery: missing pane {level} side {side} at {x} {h} contact {contact:?}"
                        );
                    }
                }
            }
            tracing::info!(
                "gallery: window {side} collision {hits}/15 level {}",
                level + 1
            );
        }
    }
}

// Double-sided structural panels. Pitch the 6 m width across the room
// and run the 3.6 m height down its length. Keep the walk surface at Z=0
// on each floor and move the middle joint away from the lift landing.
fn tower(add: &mut impl FnMut(&str, Point, f32, f32)) {
    for level in 0..=LEVELS {
        for col in -2..=2 {
            for row in [-0.5, 0.5] {
                // The model starts 5.86 mm before its local origin.
                let x = (col as f32 - 0.5) * SLAB_X + 0.005859 * SLAB_SCALE;
                let y = row * SLAB_Y + 0.06;
                add(DECK, [x, y, height(level) - SLAB_HALF], 90., 90.);
            }
        }
    }
    for side in [-1., 1.] {
        // Full-height end cladding, leaving a glazed opening at the far end.
        for i in 0..4 {
            if side > 0. && (i == 1 || i == 2) {
                continue;
            }
            let y = (i as f32 - 2.) * 1.517 * END_SCALE;
            add(
                MARBLE,
                [side * 17.9, side * y, 0.],
                if side > 0. { 0. } else { 180. },
                0.,
            );
        }
        for x in [-15., -9., -3., 3., 9., 15.] {
            add(
                WALL,
                [x, side * 12.1, -3.58],
                if side > 0. { 180. } else { 0. },
                0.,
            );
        }
        for y in [-9., -3., 3., 9.] {
            add(WALL, [side * 17.9, y, -3.58], side * 90., 0.);
        }
    }
    // The end window spans all three stories. Sharing the uprights
    // leaves room for finish pieces without taking any vehicle slots.
    for col in -1..=1 {
        add(
            GLASS,
            [
                17.89,
                col as f32 * PANE_WIDTH * GLASS_SCALE,
                height(LEVELS) - 3.75684 * GLASS_SCALE,
            ],
            90.,
            0.,
        );
    }
    for level in 0..LEVELS {
        let z = height(level);
        // Account for the offset pivot. Local Y runs along -X and
        // local Z runs across the room, reversing for the underside.
        for col in -1..=1 {
            let x = col as f32 * STONE_WIDTH + 0.157471 * STONE_SCALE;
            let y = 0.208985 * STONE_SCALE;
            add(STONE, [x, -y, z + 0.015 - STONE_FACE], 90., 90.);
            add(
                STONE,
                [x, y, z + PITCH - 2. * SLAB_HALF - 0.015 + STONE_FACE],
                90.,
                -90.,
            );
        }
        for side in [-1., 1.] {
            add(
                WINDOW,
                [0., side * WINDOW_Y, z + WINDOW_Z],
                if side > 0. { 0. } else { 180. },
                0.,
            );
            for x in [-17.86, 17.86] {
                add(PILLAR, [x, side * 12., z], 0., 0.);
            }
        }
    }
}
fn shell(add: &mut impl FnMut(&str, Point, f32, f32)) {
    for row in 0..6 {
        for col in 0..9 {
            let x = 4.18 * (col as f32 - 4.);
            let y = 4.185 * (row as f32 - 3.);
            add(FLOOR, [x, y + 4.185, -0.001], 0., 90.);
            add(FLOOR, [x, y, 3.60], 0., -90.);
        }
    }
    for side in [-1., 1.] {
        for i in 0..SIDE_PANES {
            let x = (i as f32 + 0.5 - 0.5 * SIDE_PANES as f32) * PANE_WIDTH;
            add(
                GLASS,
                [x, side * WINDOW_Y, 0.],
                if side > 0. { 0. } else { 180. },
                0.,
            );
        }
    }
    for i in 0..4 {
        let y = -9. + 6. * i as f32;
        add(WALL, [-17.89, y, 0.], 90., 0.);
        if i == 0 || i == 3 {
            add(WALL, [17.89, y, 0.], -90., 0.);
        }
    }
    for i in 0..10 {
        add(GLASS, [17.89, (i as f32 - 4.5) * PANE_WIDTH, 0.], 90., 0.);
    }
    for x in [-17.86, 17.86] {
        for y in [-12., 12.] {
            add(PILLAR, [x, y, 0.], 0., 0.);
        }
    }
}

fn details(add: &mut impl FnMut(&str, Point, f32, f32), level: usize, levels: usize, scaled: bool) {
    let z = height(level);
    for [x, y] in BAYS {
        let ceiling = if scaled && levels > 1 {
            PITCH - 2. * SLAB_HALF
        } else {
            3.60
        };
        add(DOWNLIGHT, [x, y, z + ceiling - 0.025], 0., 0.);
        if scaled {
            add(RING, [x, y, z - 0.457], 0., 180.);
        }
    }
    if scaled {
        for x in [-5.5, 5.5] {
            add("prop_am_sofa_modern_01a", [x, -11.53, z], 180., 0.);
            add("prop_am_table_coffee_31a", [x, -10.2, z + 0.001], 180., 0.);
            add("prop_am_chair_modern_23a", [x, 11.51, z + 0.006], 22., 0.);
        }
    }
    for y in [-1.85, 1.85] {
        add("veg_pot_snakeplant_int_02", [-17.41, y, z + 0.0191], 0., 0.);
    }
    for y in [0., -LIFT_SPACING, LIFT_SPACING].into_iter().take(levels) {
        add(LIFT, [-17.73, y, z], 90., 0.);
    }
}
fn lighting(eye: Point, levels: usize, mut emit: impl FnMut(Point, [u64; 3], f32, f32)) {
    // The physical downlights stay with the building. Keep temporary
    // accent lights inside the occupied room. A street camera sees every
    // ceiling hotspot blink together on a missed script frame.
    let Some(level) = floor_at(eye[2]).filter(|&level| level < levels) else {
        return;
    };
    let (s, c) = YAW.to_radians().sin_cos();
    let (x, y) = (eye[0] - CENTER[0], eye[1] - CENTER[1]);
    if (x * c + y * s).abs() > 17.9 || (y * c - x * s).abs() > WINDOW_Y {
        return;
    }
    let z = height(level);
    let accent = [[255, 186, 104], [158, 204, 255], [255, 145, 76]][level];
    for [x, y] in BAYS {
        for dir in [-1., 1.] {
            emit([x + dir * 2., y, z + 2.45], [237, 245, 255], 3.7, 395.);
        }
        let gain = ((12.5 - super::dist(world([x, y, z + 1.]), eye)) / 4.).clamp(0., 1.);
        if gain > 0. {
            const LIGHTS: usize = 16;
            for i in 0..LIGHTS {
                let (s, c) = (std::f32::consts::TAU * i as f32 / LIGHTS as f32).sin_cos();
                emit(
                    [x + 4.48 * c, y + 4.48 * s, z + 0.37],
                    accent,
                    1.86,
                    260. * gain,
                );
            }
        }
    }
    for x in [-5.5, 5.5] {
        emit([x, -11.66, z + 2.72], accent, 3.9, 560.);
    }
    for y in [-LIFT_SPACING, 0., LIFT_SPACING] {
        emit([-16.65, y, z + 2.65], accent, 3.35, 520.);
    }
}

pub(super) fn landing() -> Point {
    world(LANDING)
}

static FLOOR_READY: AtomicBool = AtomicBool::new(false);

fn arrival(level: usize) -> Point {
    world([LANDING[0], 0., LANDING[2] + height(level)])
}

fn lift_at(pos: Point) -> Option<(usize, i8)> {
    let level = floor_at(pos[2])?;
    [0i8, -1, 1]
        .into_iter()
        .find(|&lane| {
            super::dist(
                pos,
                world([
                    LANDING[0],
                    lane as f32 * LIFT_SPACING,
                    LANDING[2] + height(level),
                ]),
            ) < 1.82
        })
        .map(|lane| (level, lane))
}

fn destination(level: usize, lane: i8) -> Option<usize> {
    if lane == 0 {
        return None;
    }
    (0..LEVELS)
        .filter(|&i| i != level)
        .nth(usize::from(lane > 0))
}

/// # Safety
/// On the gallery maker or the door callback. Check only the destination floor.
unsafe fn landing_hit(image: usize, level: usize) -> Option<(Handle, Point)> {
    if image + super::LOS_PROBE == 0 || image + super::SHAPE_RESULT == 0 {
        return None;
    }
    let start = arrival(level);
    let mut end = start;
    end[2] -= 1.40;
    unsafe { building::contact(image, start, end) }
        .filter(|(_, p)| (p[2] - CENTER[2] - height(level)).abs() < 0.09)
}

/// # Safety
/// Called by the existing owned-door path on foot. The middle lift always
/// gives the player a way out even if the rest of the building streams out.
pub(crate) unsafe fn door(image: usize, me: Handle, pos: Point, pressed: bool) -> bool {
    use crate::shopprompt::{Source, offer};
    let inside = lift_at(pos);
    if (inside.is_none() && super::dist(pos, ENTRANCE) > 2.15) || !crate::shopentry::owned(KEY) {
        return false;
    }
    let target = match inside {
        None => Some(0),
        Some((level, lane)) => destination(level, lane),
    };
    let mut ready = target.is_none() || FLOOR_READY.load(Ordering::Acquire);
    if let Some(level) = target
        && ready
        && (pressed || level != 0)
    {
        let expected = EXHIBIT
            .try_lock()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.support[level]));
        if let Some(h) = expected {
            if h == EMPTY {
                return false;
            }
            if pressed
                && !unsafe { landing_hit(image, level) }.is_some_and(|(entity, _)| h == entity)
            {
                ready = false;
                FLOOR_READY.store(false, Ordering::Release);
                tracing::warn!("gallery: landing changed, delaying entry until verified");
            }
        } else {
            ready = false;
        }
    }
    let text = match (inside, target, ready) {
        (_, _, false) => "Preparing The Motor Gallery...".to_string(),
        (None, _, _) => "Hold Y   Enter The Motor Gallery".to_string(),
        (Some((0, _)), None, _) => "Hold Y   Return to street".to_string(),
        (Some((level, _)), None, _) => {
            format!("Hold Y   Return to street   |   Floor {}", level + 1)
        }
        (_, Some(next), _) => format!("Hold Y   Motor Gallery   |   Go to floor {}", next + 1),
    };
    offer(Source::Door, Some((0., text)));
    if pressed && ready {
        let [x, y, z] = target.map_or(ENTRANCE, arrival);
        let heading = if target.is_none() {
            161.0_f32
        } else {
            YAW - 90.
        };
        unsafe { super::put(image, me, [x, y, z - 0.90, heading.to_radians()]) };
        crate::shophud::note_jump();
        match target {
            None => tracing::info!("gallery: elevator to street"),
            Some(i) => tracing::info!("gallery: elevator to showroom floor {}", i + 1),
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leaving_either_site_preserves_the_other_frame_subscription() {
        for (first, second) in [(GALLERY_BIT, MANSION_BIT), (MANSION_BIT, GALLERY_BIT)] {
            let flags = AtomicU8::new(0);
            set_visible(&flags, first, true);
            set_visible(&flags, second, true);
            assert_eq!(flags.load(Ordering::Acquire), first | second);
            set_visible(&flags, first, false);
            assert_eq!(flags.load(Ordering::Acquire), second);
            set_visible(&flags, second, false);
            assert_eq!(flags.load(Ordering::Acquire), 0);
        }
    }

    #[test]
    fn any_script_call_lights_a_house_and_only_a_usual_read_turns_a_table() {
        for usual in [false, true] {
            assert_eq!(drawn(0, usual), [false, false]);
            assert_eq!(drawn(MANSION_BIT, usual), [true, false]);
            assert_eq!(drawn(GALLERY_BIT, usual), [false, usual]);
            assert_eq!(drawn(GALLERY_BIT | MANSION_BIT, usual), [true, usual]);
        }
    }

    #[test]
    fn all_eighteen_pads_are_distinct_and_leave_clear_aisles() {
        for i in 0..CAPACITY {
            let [x, y, z] = bay(i, 0.);
            assert!(x.abs() + 4.6 < 17.7 && y.abs() + 4.6 < 12.3 && y.abs() - 4.6 >= 1.5);
            for j in 0..i {
                let [a, b, c] = bay(j, 0.);
                assert!((z - c).abs() >= PITCH - 0.001 || (x - a).hypot(y - b) > 10.6);
            }
            assert!(z + 0.108 + 2.6 < z + 3.80 - 1.257 * 0.78);
        }
    }
    #[test]
    fn both_lifts_and_the_exit_are_reachable_on_each_floor() {
        assert_eq!(arrival(0), landing());
        for i in 0..LEVELS {
            assert_eq!(lift_at(arrival(i)), Some((i, 0)));
            let mut targets = vec![];
            for lane in [-1i8, 1] {
                let at = world([LANDING[0], lane as f32 * LIFT_SPACING, 1. + height(i)]);
                assert_eq!(lift_at(at), Some((i, lane)));
                let dst = destination(i, lane).unwrap();
                assert_ne!(dst, i);
                targets.push(dst);
            }
            assert_ne!(targets[0], targets[1]);
            assert_eq!(destination(i, 0), None);
        }
        assert_eq!(lift_at(ENTRANCE), None);
    }
    #[test]
    fn stacked_rooms_leave_script_space_for_the_cars_and_guests() {
        for (large, one) in [(true, false), (false, false), (true, true)] {
            let parts = site_parts(large, one);
            let count = |m| parts.iter().filter(|p| p.model == mm3(m)).count();
            let n = stories(large, one);
            assert!(parts.len() + n * COUNT <= 230, "{} props", parts.len());
            assert_eq!(count(TABLE), COUNT * n);
            assert_eq!(count(LIFT), n * n);
            assert_eq!(count(WINDOW), if large && !one { LEVELS * 2 } else { 0 });
            assert_eq!(count(STONE), if large && !one { 6 * LEVELS } else { 0 });
            if large && !one {
                assert_eq!(count(GLASS), END_PANES);
            }
            assert_eq!(count(MARBLE), if large && !one { 6 } else { 0 });
            assert_eq!(
                parts
                    .iter()
                    .filter(|p| p.model == mm3(DECK) && p.tilt == 90.)
                    .count(),
                if large && !one { 10 * (LEVELS + 1) } else { 0 }
            );
            for (i, a) in parts.iter().enumerate() {
                assert!(
                    parts[..i]
                        .iter()
                        .all(|b| b.at != a.at || b.model != a.model)
                );
            }
        }
        assert!(1.5 * STONE_WIDTH >= 17.9 && 2.95019 * STONE_SCALE >= WINDOW_Y * 2.);
        assert!(PANE_WIDTH * GLASS_SCALE * END_PANES as f32 >= 2. * 1.517 * END_SCALE);
        assert!(SLAB_X * 2.5 > 17.9 && SLAB_Y > 12.37);
        assert!(WINDOW_Z + 0.32 * WINDOW_SCALE > PITCH - 2. * SLAB_HALF);
        assert!(WINDOW_Z > -2. * SLAB_HALF);
        assert!(WINDOW_Z + 0.371094 * WINDOW_SCALE < PITCH + 0.3);
    }
    #[test]
    fn registered_shell_has_support_on_every_level() {
        let parts = site_parts(true, true);
        assert_eq!(parts[0].model, mm3(GALLERY.name));
        assert_eq!(parts[0].at, CENTER);
        assert!(shell_contacts(
            |a, b, p| (0..3).all(|i| (a[i] - p[i]) * (b[i] - p[i]) <= 0.)
        ));
        for miss in 0..98 * LEVELS {
            let mut k = 0;
            assert!(!shell_contacts(|_, _, _| {
                k += 1;
                k != miss + 1
            }));
        }
    }
    #[test]
    fn turn_clock_skips_stalls_and_keeps_the_same_phase_through_wrap() {
        let mut clock = TurnClock::default();
        assert_eq!(clock.advance(47_995), 47_995);
        assert_eq!(clock.advance(48_015), 15);
        assert_eq!(clock.advance(50_015), 35);
        assert_eq!(clock.advance(50_015), 35);
        assert_eq!(clock.advance(50_035), 55);
        clock.last = Some(u32::MAX - 9);
        assert_eq!(clock.advance(10), 75);
    }
    #[test]
    fn alternating_short_and_long_frames_keep_the_same_speed() {
        let mut clock = TurnClock::default();
        let mut ms = 0;
        clock.advance(ms);
        for _ in 0..8 {
            ms += 25;
            clock.advance(ms);
        }
        for _ in 0..120 {
            for dt in [10, 40] {
                ms += dt;
                let before = clock.phase();
                assert!((23..=27).contains(&(clock.advance(ms) - before)));
            }
        }
        for _ in 0..8 {
            ms += 25;
            clock.advance(ms);
        }
        assert_eq!(clock.phase(), ms);
    }
    #[test]
    fn one_slow_frame_cannot_double_the_turn_or_lose_time() {
        let mut clock = TurnClock::default();
        clock.advance(0);
        clock.advance(24);
        let mut ms = 24;
        for dt in [72, 24, 24, 24, 24, 24, 24, 24] {
            let before = clock.phase();
            ms += dt;
            assert_eq!(clock.advance(ms) - before, 30);
        }
        assert_eq!(clock.phase(), ms);
    }
    #[test]
    fn street_view_uses_fixed_fixtures_and_only_the_occupied_room_has_accents() {
        for levels in [1, LEVELS] {
            let parts = site_parts(levels == LEVELS, false);
            assert_eq!(
                parts.iter().filter(|p| p.model == mm3(DOWNLIGHT)).count(),
                levels * COUNT
            );
            for eye in [
                ENTRANCE,
                world([0., 13., 1.]),
                world([18., 0., 1.]),
                world([-19., 0., 5.]),
            ] {
                lighting(eye, levels, |_, _, _, _| panic!("temporary exterior light"));
            }
            for level in 0..levels {
                let mut lights = vec![];
                lighting(arrival(level), levels, |p, _, _, _| lights.push(p));
                assert!(!lights.is_empty());
                assert!(
                    lights
                        .iter()
                        .all(|p| (0.0..=2.721).contains(&(p[2] - height(level))))
                );
            }
        }
    }
    #[test]
    fn continuous_rotations_share_the_same_game_clock() {
        assert_eq!(headings(0), headings(48000));
        for i in 0..CAPACITY {
            assert!(
                ((headings(0)[i] - headings(47999)[i]).rem_euclid(360.) - 0.0075).abs() < 0.001
            );
        }
    }
}
