//! Small, temporary guest lists. The concierge owns invitations and sunrise.
//! Only the maker can create a guest, acknowledge an introduction or retire
//! an actor. A save change or an early exit can race a pinned creation task.

use super::{
    DOES_ENTITY_EXIST, GET_ENTITY_COORDS, GET_ENTITY_MODEL, GET_INTERIOR_AT_COORDS,
    GET_INTERIOR_FROM_ENTITY, IS_INTERIOR_READY, IS_MODEL_IN_CDIMAGE, PropState, RESERVE_FOR_GAME,
    Rooms, SET_ENTITY_AS_MISSION_ENTITY, SET_ENTITY_HEADING, building, call, dist, gallery, guards,
    mm3, place, ray, read, script_pool, staff, u64_at, unplace, yacht,
};
use crate::{modsave, shop::joaat, shopconcierge, shopentry, shopisland};
use std::sync::{LazyLock, Mutex};

type Handle = [u64; 2];
type Point = [f32; 3];
type Spot = [f32; 4];
const VILLA: Point = [-7632.7, -5602.2, 3.45];
const EMPTY: Handle = [0; 2];
const LIMIT: usize = 6;
const SETTLE_MS: u64 = 2_500;
const TASK_TIMEOUT_MS: u64 = 30_000;

// Stable faces for Ines, Leon, Vera and Dane, in the same order as the phone.
// All come from the ship, crew, security and shop rosters.
const CONTACTS: [&str; 4] = [
    "s_f_y_aa_dancernine1ninecuban_00",
    "s_m_m_aa_bouncerhigh_00",
    "s_f_y_aa_dancernine1nine_00",
    "cs_delights_bouncer",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Contact(usize),
    Mina,
    Mechanic,
    Bartender,
    Dancer,
    Friend,
}

impl Role {
    fn model(self) -> &'static str {
        match self {
            Self::Contact(i) => CONTACTS[i],
            Self::Mina => "s_f_x_aa_barstaffformal_00",
            Self::Mechanic => "s_m_x_aa_ammunationcity_00",
            Self::Bartender => "cs_hotel_bartender",
            Self::Dancer => "s_m_x_aa_barstaffformal_00",
            Self::Friend => "cmp_hotel_m_00",
        }
    }

    fn idle(self, site: Site) -> &'static str {
        match self {
            Self::Dancer => "stand_dance_hiphop_med",
            Self::Bartender => "stand_clean_glass",
            Self::Friend if site != Site::Gallery => "stand_drink",
            Self::Contact(_) if site == Site::Villa => "stand_cheer_drink",
            Self::Mina | Self::Mechanic => "stand_clipboard_inventory",
            _ => "dps_stand",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Site {
    Home(u32, u32), // property and current live interior
    Gallery,
    Villa,
    Yacht(usize, Handle),
}

impl Site {
    fn key(self) -> u32 {
        match self {
            Self::Home(key, _) => key,
            Self::Gallery => gallery::KEY,
            Self::Villa => shopisland::KEY,
            Self::Yacht(i, _) => yacht::YACHTS[i].key,
        }
    }

    fn roster(self, event: Option<(u32, usize)>) -> Vec<Role> {
        use Role::*;
        let mut list = Vec::with_capacity(LIMIT);
        if let Some((_, i)) = event.filter(|&(key, i)| key == self.key() && i < CONTACTS.len()) {
            list.push(Contact(i));
            match self {
                Self::Gallery => list.push(Friend),
                Self::Villa => list.extend([Bartender, Friend, Dancer]),
                Self::Home(..) => list.extend([Mina, Friend, Dancer]),
                Self::Yacht(..) => list.extend([Friend, Dancer]),
            }
        }
        if self == Self::Gallery {
            list.push(Mechanic);
        }
        if self == Self::Gallery || (matches!(self, Self::Home(..)) && list.is_empty()) {
            list.push(Mina);
        }
        list
    }
}

/// Home parties require an interior managed by the entry system. Each
/// standing position is still tested against the owner's current furniture.
pub(crate) fn available(home: u32) -> bool {
    shopentry::WAYS
        .iter()
        .any(|w| w.key == home && shopentry::is_home(w))
}

unsafe fn coords(image: usize, [a, b]: Handle) -> Point {
    unsafe { unplace(&call(image + GET_ENTITY_COORDS, &[a, b, 1])) }
}

unsafe fn venue(image: usize, me: Handle, pos: Point, event: Option<(u32, usize)>) -> Option<Site> {
    if !modsave::ready() || !pos.iter().all(|v| v.is_finite()) {
        return None;
    }
    if let Some(home) = shopentry::inside_home().filter(|&k| available(k) && shopentry::owned(k)) {
        let room = unsafe { call(image + GET_INTERIOR_FROM_ENTITY, &me)[0] as u32 };
        return (room != 0
            && unsafe { call(image + IS_INTERIOR_READY, &[u64::from(room)])[0] & 255 != 0 })
        .then_some(Site::Home(home, room));
    }
    let landing = gallery::landing();
    if (pos[2] - landing[2]).abs() < 2.2
        && dist(pos, landing) < 41.
        && shopentry::owned(gallery::KEY)
    {
        return Some(Site::Gallery);
    }
    let (key, i) = event?;
    if i >= CONTACTS.len() {
        return None;
    }
    if key == shopisland::KEY {
        return (dist(pos, VILLA) < 60. && shopisland::has(shopisland::MANSION))
            .then_some(Site::Villa);
    }
    let index = yacht::YACHTS.iter().position(|y| y.key == key)?;
    let boat = yacht::party_yacht(key)?;
    unsafe {
        (boat != EMPTY
            && call(image + DOES_ENTITY_EXIST, &boat)[0] & 255 != 0
            && call(image + GET_ENTITY_MODEL, &boat)[0] == mm3(yacht::YACHTS[index].model)
            && dist(pos, coords(image, boat)) < 60.)
            .then_some(Site::Yacht(index, boat))
    }
}

// X right, Y forward. Leave the boarding spot, paid crew and cockpit
// furniture open. Aboard a yacht Z is the actor root above the hull origin.
fn deck(index: usize, role: Role) -> Option<Spot> {
    use Role::*;
    match (index, role) {
        (0, Contact(_)) => Some([1.68, -7.68, 3.12, 76.]),
        (0, Friend) => Some([1.07, 10.56, 2.97, 58.]),
        (0, Dancer) => Some([-1.07, 10.56, 2.97, 302.]),
        (1, Contact(_)) => Some([-1.50, -7.60, 2.42, 274.]),
        (1, Friend) => Some([1.15, 9.54, 2.77, 63.]),
        (1, Dancer) => Some([-1.15, 9.54, 2.77, 297.]),
        _ => None,
    }
}

// Put guests between the turntables. Leave the landing and the center
// aisle unobstructed even when a car is pointed end-on toward a guest.
fn gallery_post(role: Role) -> Option<[f32; 3]> {
    use Role::*;
    match role {
        Mina => Some([-15.5, 2.35, 211.]),
        Mechanic => Some([-5.50, 6.2, 90.]),
        Contact(_) => Some([-5.50, -2.75, 198.]),
        Friend => Some([-5.50, -4.5, 12.]),
        _ => None,
    }
}

fn terrace(role: Role) -> Option<[f32; 3]> {
    use Role::*;
    match role {
        Contact(_) => Some([12.0, -1.35, 308.]),
        // Keep the group on the dry side of the terrace, clear of the spa.
        Bartender => Some([11.50, -3.60, 310.]),
        Friend => Some([13.75, -0.55, 128.]),
        Dancer => Some([14.15, -3.30, 25.]),
        _ => None,
    }
}

fn home_post([x, y, z]: Point, n: usize) -> Spot {
    // Stride five around a twelve-point ring to sample both sides of a
    // narrow room early. Test only one position in a single maker pass.
    let a = ((n * 5 % 12) as f32 * 30. + 15.).to_radians();
    let r = [2.25, 1.60, 3.15][n / 12 % 3];
    [
        x + a.cos() * r,
        y + a.sin() * r,
        z - 0.95,
        (a.to_degrees() + 90.).rem_euclid(360.),
    ]
}

// Try both sides of the living room before the general ring search. The
// west post must still be within greeting distance after the owner takes
// the small step forward from the entry. Do not stand in the pet aisle.
const CONDO_POSTS: [[f32; 2]; 12] = [
    [1363.62, 1384.35],
    [1356.82, 1381.87],
    [1362.87, 1383.20],
    [1363.49, 1383.75],
    [1356.93, 1381.42],
    [1363.60, 1384.04],
    [1356.80, 1382.19],
    [1363.74, 1384.48],
    [1356.88, 1381.67],
    [1362.99, 1383.35],
    [1359.78, 1385.32],
    [1363.65, 1383.62],
];

// The only unobstructed Labrador walk in the furnished condo goes from
// the bedroom door down the tiled entrance aisle and back. Resident checks
// see a resting animal, but cannot predict its next trip. Keep both ends
// and the sweep between them free even while it is waiting to walk.
fn condo_aisle([x, y, ..]: Point) -> bool {
    let (dx, dy) = (1358.26 - 1359.75, 1381.52 - 1382.53);
    let (u, v) = (x - 1359.75, y - 1382.53);
    let t = ((u * dx + v * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    (u - t * dx).hypot(v - t * dy) < 1.30
}

fn home_candidate(home: u32, anchor: Point, n: usize) -> Spot {
    if home == shopentry::VICE_SEVEN_CONDO && n % 3 == 0 {
        let [x, y] = CONDO_POSTS[n / 3 % CONDO_POSTS.len()];
        let (dx, dy) = (x - anchor[0], y - anchor[1]);
        if dx.hypot(dy) <= 4.9 {
            return [x, y, 11.34, dx.atan2(-dy).to_degrees().rem_euclid(360.)];
        }
    }
    home_post(
        anchor,
        if home == shopentry::VICE_SEVEN_CONDO {
            n - n / 3
        } else {
            n
        },
    )
}

unsafe fn candidate(image: usize, site: Site, role: Role, anchor: Point, n: usize) -> Option<Spot> {
    let (origin, angle, [x, y, yaw]) = match site {
        Site::Home(key, _) => return Some(home_candidate(key, anchor, n)),
        Site::Gallery => {
            let [x, y, h] = gallery_post(role)?;
            let [a, b, z] = gallery::landing();
            ([a, b, z - 1.], 11f32, [x + 16.8, y, h])
        }
        Site::Villa => (VILLA, 0., terrace(role)?),
        Site::Yacht(index, boat) => {
            let [x, y, z, h] = deck(index, role)?;
            let hd = f32::from_bits(unsafe { call(image + yacht::GET_HEADING, &boat)[0] as u32 });
            let [a, b, c] = yacht::on_boat(unsafe { coords(image, boat) }, hd, [y, x, z]);
            return Some([a, b, c, (hd.to_degrees() + h).rem_euclid(360.)]);
        }
    };
    let [a, b, c] = yacht::on_boat(origin, angle.to_radians(), [y, x, 0.]);
    Some([a, b, c, (yaw + angle).rem_euclid(360.)])
}

fn overlaps_box(
    at: Point,
    radius: f32,
    origin: Point,
    heading: f32,
    (lo, hi): (Point, Point),
) -> bool {
    if origin[2] + hi[2] <= at[2] + 0.065 || origin[2] + lo[2] >= at[2] + 1.93 {
        return false;
    }
    let (s, c) = heading.to_radians().sin_cos();
    let (dx, dy) = (at[0] - origin[0], at[1] - origin[1]);
    let (x, y) = (c * dx + s * dy, c * dy - s * dx);
    (x - x.clamp(lo[0], hi[0])).hypot(y - y.clamp(lo[1], hi[1])) < radius
}

fn condo_seating(at: Point, radius: f32) -> bool {
    // The First Pointe style can restore original map objects in place of
    // the mod's sofa and armchair. Some seats have no queryable collision.
    [
        ([1361.10, 1385.20, 11.31], [1363.82, 1386.35, 12.38]),
        ([1359.91, 1383.49, 11.31], [1360.95, 1384.53, 12.35]),
    ]
    .into_iter()
    .any(|bounds| overlaps_box(at, radius, [0.; 3], 0., bounds))
}

unsafe fn furnished_floor(
    image: usize,
    rooms: &Rooms,
    home: u32,
    at: Point,
    radius: f32,
    now: u64,
) -> bool {
    if home == shopentry::VICE_SEVEN_CONDO && (condo_seating(at, radius) || condo_aisle(at)) {
        return false;
    }
    for p in &rooms.props {
        if (p.room != rooms.room && p.extra != Some(home)) || super::gone(p, rooms.room, now) {
            continue;
        }
        let near = (at[0] - p.at[0]).hypot(at[1] - p.at[1]);
        if p.state != PropState::Made {
            if matches!(
                p.state,
                PropState::Asked | PropState::Making | PropState::Late
            ) && near < 3. + radius
            {
                return false;
            }
            continue;
        }
        if near > 7. + radius {
            continue;
        }
        unsafe {
            if p.entity == EMPTY || call(image + DOES_ENTITY_EXIST, &p.entity)[0] & 255 == 0 {
                continue;
            }
            let origin = coords(image, p.entity);
            if let Some(bounds) = super::dims(image, p.model) {
                if overlaps_box(at, radius, origin, p.heading, bounds) {
                    return false;
                }
            } else if (at[0] - origin[0]).hypot(at[1] - origin[1]) < radius + 0.4
                && (origin[2] - at[2]).abs() < 1.93
            {
                return false;
            }
        }
    }
    true
}

// Check one location per pass. Reject missing support, a spot in a different
// room, a doorway, or furniture in the actor's footprint, including moved props.
unsafe fn standing(
    image: usize,
    rooms: &Rooms,
    site: Site,
    role: Role,
    anchor: Point,
    at: Spot,
    now: u64,
) -> Option<Spot> {
    let [x, y, z, h] = at;
    let a = [x, y, z + 0.40];
    let b = [x, y, z - 0.40];
    unsafe {
        let floor = match site {
            Site::Home(key, room) => {
                let inside = shopentry::WAYS.iter().find(|w| w.key == key)?.inside();
                if image + super::MODEL_DIMENSIONS == 0
                    || (x - inside[0]).hypot(y - inside[1]) < 1.45
                    || call(image + GET_INTERIOR_AT_COORDS, &place([x, y, z + 0.75]))[0] as u32
                        != room
                    || ray(image, anchor, [x, y, z + 1.0], 1).is_some()
                {
                    return None;
                }
                let hit = ray(image, a, b, 1)?.1;
                if (hit[2] - z).abs() > 0.16 || !staff::guest_clear(key, [x, y, hit[2], h]) {
                    return None;
                }
                // An upward probe starting inside a cushion can miss its
                // top. Require floor-level hits from above across the feet.
                let radius = if role == Role::Dancer { 0.63 } else { 0.43 };
                if !furnished_floor(image, rooms, key, hit, radius, now) {
                    return None;
                }
                for (dx, dy) in [
                    (0., 0.),
                    (radius, 0.),
                    (-radius, 0.),
                    (0., radius),
                    (0., -radius),
                ] {
                    let from = [x + dx, y + dy, hit[2] + 1.93];
                    let to = [x + dx, y + dy, hit[2] - 0.20];
                    let top = super::air::probe_against(image, from, to, EMPTY, 511, 0).ok()??;
                    if (top[2] - hit[2]).abs() > 0.09 {
                        return None;
                    }
                }
                return Some([x, y, hit[2] + 0.025, h]);
            }
            Site::Gallery | Site::Villa => {
                let key = if site == Site::Gallery {
                    gallery::KEY
                } else {
                    shopisland::MANSION
                };
                let (support, hit) = building::contact(image, a, b)?;
                if (hit[2] - z).abs() > 0.095
                    || support == EMPTY
                    || !rooms.props.iter().any(|p| {
                        p.entity == support
                            && p.extra == Some(key)
                            && p.until > now
                            && p.state == PropState::Made
                            && p.furniture.is_none()
                            && !p.preview
                    })
                {
                    return None;
                }
                hit[2]
            }
            // The hull rolls beneath a world-space probe. The surveyed posts
            // use the same hull-local frame as the paid crew.
            Site::Yacht(..) => return Some(at),
        };
        for (dx, dy) in [(0., 0.), (0.38, 0.), (-0.38, 0.), (0., 0.38), (0., -0.38)] {
            super::air::probe(
                image,
                [x + dx, y + dy, floor + 0.13],
                [x + dx, y + dy, floor + 1.93],
                EMPTY,
            )
            .ok()?;
        }
        Some([x, y, floor + 0.025, h])
    }
}

fn enough_room((used, cap): (i32, u32), waiting: usize) -> bool {
    // Leave space for the island's three guards, courier, bag and idle prop.
    used >= 0
        && (cap as usize).saturating_sub(used as usize + RESERVE_FOR_GAME as usize + 6) > waiting
}

fn clear_of([x, y, z, _]: Spot, [a, b, c]: Point) -> bool {
    (z - c).abs() > 2.1 || (x - a).hypot(y - b) >= 1.2
}

struct Guest {
    site: Site,
    role: Role,
    model: u64,
    handle: Handle,
    at: Spot,
    since: u64,
    thread: u32,
    settled_since: Option<u64>,
    accepted_idle: bool,
}

impl Guest {
    fn leaving(&self, site: Option<Site>, reset: bool, roster: &[Role]) -> bool {
        site != Some(self.site)
            || !roster.contains(&self.role)
            || (reset && !matches!(self.role, Role::Mina | Role::Mechanic))
            // A furnished Vice Seven can have only one free standing
            // place. Give the invitee first choice when booking a party,
            // then place Mina again if another safe post is available.
            || (reset
                && self.role == Role::Mina
                && matches!(self.site, Site::Home(shopentry::VICE_SEVEN_CONDO, _))
                && matches!(roster.first(), Some(Role::Contact(_))))
    }

    unsafe fn start(&mut self, image: usize, thread: u32, now: u64) -> bool {
        self.since = now;
        self.thread = thread;
        let [a, b] = self.handle;
        unsafe {
            call(image + SET_ENTITY_AS_MISSION_ENTITY, &[a, b, 1, 1]);
            yacht::secure(image, self.handle);
            if let Site::Yacht(index, boat) = self.site {
                let Some([x, y, z, h]) = deck(index, self.role) else {
                    return false;
                };
                let off = place([x, y, z]);
                let rot = place([0., 0., h]);
                call(
                    image + yacht::ATTACH,
                    &[
                        a, b, boat[0], boat[1], 0, off[0], off[1], rot[0], rot[1], 0, 0, 0, 1, 2,
                    ],
                );
                // A world-space idle leaves the guest behind when the yacht moves.
                return call(image + yacht::IS_ATTACHED, &self.handle)[0] & 255 != 0;
            }
            call(
                image + SET_ENTITY_HEADING,
                &[a, b, u64::from(self.at[3].to_bits())],
            );
            let idle = self.role.idle(self.site);
            self.accepted_idle = idle == "dps_stand";
            self.idle(image, idle);
            true
        }
    }

    unsafe fn idle(&self, image: usize, name: &str) {
        let [a, b] = self.handle;
        unsafe {
            call(
                image + staff::SCENARIO_IN_PLACE,
                &[
                    a,
                    b,
                    u64::from(joaat(name.as_bytes())),
                    0,
                    1,
                    0,
                    u64::from((-1f32).to_bits()),
                    0,
                ],
            );
        }
    }

    fn settled(&mut self, now: u64, valid: bool) -> bool {
        if valid {
            self.settled_since.get_or_insert(now);
        } else {
            self.settled_since = None;
        }
        valid || now.saturating_sub(self.since) < SETTLE_MS
    }

    fn introduction(&self, now: u64, player: Point, guest: Point) -> Option<(u32, usize)> {
        let Role::Contact(i) = self.role else {
            return None;
        };
        (now.saturating_sub(self.settled_since?) >= SETTLE_MS && dist(player, guest) <= 5.)
            .then_some((self.site.key(), i))
    }

    unsafe fn maintain(&mut self, image: usize, now: u64, point: Point) -> bool {
        let [a, b] = self.handle;
        unsafe {
            if !point.iter().all(|v| v.is_finite())
                || call(image + super::GET_ENTITY_HEALTH, &self.handle)[0] as i32 <= 0
            {
                return false;
            }
            if matches!(self.site, Site::Yacht(..)) {
                let attached = call(image + yacht::IS_ATTACHED, &self.handle)[0] & 255 != 0;
                return attached && self.settled(now, true);
            }
            let age = now.saturating_sub(self.since);
            let [x, y, z] = point;
            let in_room = !matches!(self.site, Site::Home(_, room)
                if call(image + GET_INTERIOR_FROM_ENTITY, &self.handle)[0] as u32 != room);
            let height = if matches!(self.site, Site::Home(..)) {
                0.65..=1.20
            } else {
                0.4..=1.55
            };
            let valid = in_room
                && (self.at[0] - x).hypot(self.at[1] - y) <= 1.5
                && height.contains(&(z - self.at[2]));
            if !self.settled(now, valid) {
                return false;
            }
            if !self.accepted_idle && age >= 4000 {
                if call(image + staff::USING_SCENARIO, &[a, b, 0])[0] & 255 != 0 {
                    self.accepted_idle = true;
                } else if age >= 8000 {
                    self.idle(image, "dps_stand");
                    self.accepted_idle = true;
                }
            }
            true
        }
    }

    // The caller checks both handle cells, model and player status first.
    unsafe fn remove(&mut self, image: usize) {
        let [a, b] = self.handle;
        unsafe {
            call(image + SET_ENTITY_AS_MISSION_ENTITY, &[a, b, 1, 1]);
            call(
                image + yacht::DELETE_PED,
                &[self.handle.as_mut_ptr() as u64],
            );
        }
    }
}

struct Request {
    guest: Guest,
    task: usize,
    holder: [u64; 4],
    cancelled: bool,
}

// A pinned task can be temporarily unreadable. Timeout also covers that
// case. Only completed tasks have a result that can be read as an actor.
fn completion(bytes: Option<&[u8]>, age: u64) -> Option<(Handle, u8)> {
    let status = bytes.and_then(|b| b.get(0x12)).copied().unwrap_or(0);
    if let Some(b) = bytes
        && matches!(status, 5..=7)
    {
        return Some(([u64_at(b, 0x28), u64_at(b, 0x30)], status));
    }
    (age >= TASK_TIMEOUT_MS).then_some((EMPTY, status))
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Owner {
    generation: u64,
    thread: u32,
    native: usize,
}

impl Owner {
    fn loaded(self) -> bool {
        modsave::ready() && self.generation == modsave::generation()
    }
}

#[derive(Default)]
struct Visit {
    owner: Owner,
    event_id: u64,
    site: Option<Site>,
    guests: Vec<Guest>,
    pending: Option<Request>,
    anchor: Point,
    step: usize,
    next: u64,
    ask_after: u64,
}

static VISIT: LazyLock<Mutex<Visit>> = LazyLock::new(Mutex::default);

pub(super) fn is_ours(e: Handle) -> bool {
    e != EMPTY
        && staff::protected_by(&VISIT, |s| {
            s.owner.loaded() && s.guests.iter().any(|g| g.handle == e)
        })
}

// Staff may be holding their own registry. Defer the position on
// contention and test only saved coordinates, never live handles here.
pub(super) fn home_reserved(home: u32, overlaps: impl Fn(Spot) -> bool) -> bool {
    staff::protected_by(&VISIT, |s| {
        s.owner.loaded() && s.home_reserved(home, overlaps)
    })
}

/// The yacht prompt also serves home staff. Never wait for another registry
/// while the yacht world lock is held.
pub(super) unsafe fn bar_distance(image: usize, pos: Point, range: f32) -> Option<f32> {
    let (owner, handle, model) = {
        let s = VISIT.try_lock().ok()?;
        let g = s
            .guests
            .iter()
            .find(|g| g.role == Role::Bartender && g.site == Site::Villa)?;
        (s.owner, g.handle, g.model)
    };
    unsafe {
        if !owner.loaded()
            || call(image + super::THREAD_ID, &[])[0] as u32 != owner.thread
            || !staff::our_ped(image, handle, model)
        {
            return None;
        }
        let d = dist(pos, coords(image, handle));
        (d < range).then_some(d)
    }
}

impl Visit {
    fn begin(
        &mut self,
        owner: Owner,
        event_id: u64,
        site: Option<Site>,
        pos: Point,
        now: u64,
    ) -> bool {
        if owner != self.owner {
            // A new program can reuse the old handle cells and task addresses.
            // Never follow or release references into the retired program.
            *self = Self {
                owner,
                next: self.next,
                ..Self::default()
            };
        }
        let reset = site != self.site || event_id != self.event_id;
        if reset {
            self.step = 0;
            self.anchor = pos;
            self.site = site;
            self.event_id = event_id;
            self.ask_after = now;
        }
        reset
    }

    fn home_reserved(&self, home: u32, overlaps: impl Fn(Spot) -> bool) -> bool {
        self.guests
            .iter()
            .chain(self.pending.iter().map(|r| &r.guest))
            .any(|g| matches!(g.site, Site::Home(key, _) if key == home) && overlaps(g.at))
    }

    unsafe fn request(
        &mut self,
        image: usize,
        rooms: &Rooms,
        now: u64,
        pos: Point,
        site: Site,
        roster: &[Role],
    ) -> Option<Request> {
        let maker = rooms.maker?;
        if self.guests.len() >= LIMIT
            || self.guests.len() >= roster.len()
            || now < self.ask_after
            || self.pending.is_some()
        {
            return None;
        }
        let waiting = rooms
            .props
            .iter()
            .filter(|p| p.state == PropState::Asked && p.until > now)
            .count();
        if !enough_room(script_pool(image)?, waiting) {
            return None;
        }
        if [
            guards::IS_PLAYER,
            guards::IS_MODEL_A_PED,
            IS_MODEL_IN_CDIMAGE,
            super::GET_ENTITY_HEALTH,
            yacht::DELETE_PED,
            super::LOS_PROBE,
            super::SHAPE_RESULT,
        ]
        .into_iter()
        .any(|addr| image + addr == 0)
        {
            return None;
        }

        // Home posts are interchangeable. Give the featured guest and Mina
        // first choice of scarce space. Rotate around blocked fixed posts.
        let step = self.step;
        self.step = self.step.wrapping_add(1);
        let first = if matches!(site, Site::Home(..)) {
            0
        } else {
            step % roster.len()
        };
        let role = roster
            .iter()
            .cycle()
            .skip(first)
            .take(roster.len())
            .copied()
            .find(|&role| !self.guests.iter().any(|g| g.role == role))?;
        if matches!(site, Site::Home(..)) && step % 36 == 0 {
            self.anchor = pos;
        }
        unsafe {
            let at = candidate(image, site, role, self.anchor, step)?;
            if !at.iter().all(|n| n.is_finite())
                || !clear_of(at, pos)
                || self
                    .guests
                    .iter()
                    .any(|g| !clear_of(at, coords(image, g.handle)))
            {
                return None;
            }
            let at = standing(image, rooms, site, role, self.anchor, at, now)?;
            let model = mm3(role.model());
            if call(image + IS_MODEL_IN_CDIMAGE, &[model])[0] & 255 == 0
                || call(image + guards::IS_MODEL_A_PED, &[model])[0] & 255 == 0
            {
                return None;
            }
            self.ask_after = now + 1000;
            let (task, holder) = staff::ask(image, maker, model, at)?;
            let guest = Guest {
                site,
                role,
                model,
                handle: EMPTY,
                at,
                since: now,
                thread: maker.thread,
                settled_since: None,
                accepted_idle: false,
            };
            Some(Request {
                guest,
                task,
                holder,
                cancelled: false,
            })
        }
    }

    unsafe fn poll(
        &mut self,
        image: usize,
        me: Handle,
        thread: u32,
        now: u64,
        pos: Point,
        roster: &[Role],
        reset: bool,
    ) {
        let Some(mut req) = self.pending.take() else {
            return;
        };
        let g = &mut req.guest;
        if !self.owner.loaded() || self.owner.thread != thread || g.thread != thread {
            return;
        }
        req.cancelled |= g.leaving(self.site, reset, roster);
        let bytes = read(req.task, 0x40);
        let Some((ped, status)) = completion(bytes.as_deref(), now.saturating_sub(g.since)) else {
            self.pending = Some(req);
            return;
        };
        unsafe {
            // staff::ask checked the unpin address. The slot has been taken
            // on the creating maker, so each completion is unpinned once.
            let unpin: extern "win64" fn(*mut u64) = std::mem::transmute(image + super::TASK_UNPIN);
            unpin(req.holder.as_mut_ptr());
            if ped[0] == 0 || ped == me || !staff::our_ped(image, ped, g.model) {
                self.ask_after = now + 4000;
                tracing::warn!(
                    "social guest {:?} failed at {:08x} status {status}",
                    g.role,
                    g.site.key()
                );
                return;
            }
            g.handle = ped;
            if req.cancelled || !clear_of(g.at, pos) || !g.start(image, thread, now) {
                g.remove(image);
                return;
            }
            let name = if let Role::Contact(i) = g.role {
                shopconcierge::guest_name(i)
            } else {
                g.role.model()
            };
            tracing::info!(
                "social guest {:?} {name} at {:08x} {:?}",
                g.role,
                g.site.key(),
                coords(image, ped)
            );
            self.guests.push(req.guest);
        }
    }
}

/// # Safety
/// Run after yacht, staff and gallery on the room maker's script thread.
pub(super) unsafe fn tick(image: usize, me: Handle, rooms: &mut Rooms, now: u64, pos: Point) {
    let Some(maker) = rooms.maker else {
        return;
    };
    let owner = Owner {
        generation: modsave::generation(),
        thread: maker.thread,
        native: maker.native,
    };
    if !owner.loaded() {
        return;
    }
    {
        let mut s = VISIT.lock().unwrap_or_else(|e| e.into_inner());
        if now < s.next && owner == s.owner {
            return;
        }
        s.next = now + 200;
    }
    // Never take the yacht or concierge registry while owning the visitor list.
    let event_id = shopconcierge::event_id();
    let event = unsafe { shopconcierge::event(image) };
    let site = unsafe { venue(image, me, pos, event) };
    let roster = site.map(|v| v.roster(event)).unwrap_or_default();
    if !owner.loaded()
        || shopconcierge::event_id() != event_id
        || unsafe { call(image + super::THREAD_ID, &[])[0] as u32 } != maker.thread
    {
        return;
    }
    let mut s = VISIT.lock().unwrap_or_else(|e| e.into_inner());
    let reset = s.begin(owner, event_id, site, pos, now);
    let mut introduction = None;
    unsafe {
        s.guests.retain_mut(|g| {
            if g.thread != maker.thread
                || g.handle == me
                || !staff::our_ped(image, g.handle, g.model)
            {
                return false;
            }
            let point = coords(image, g.handle);
            if g.leaving(site, reset, &roster) || !g.maintain(image, now, point) {
                g.remove(image);
                return false;
            }
            if let Some(met) = g.introduction(now, pos, point) {
                introduction = Some(met);
            }
            true
        });
        s.poll(image, me, maker.thread, now, pos, &roster, reset);
        if let Some(site) = site
            && s.pending.is_none()
        {
            s.pending = s.request(image, rooms, now, pos, site, &roster);
        }
    }
    drop(s);
    if let Some((key, i)) = introduction
        && owner.loaded()
    {
        shopconcierge::met(key, i, event_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Role::*;

    fn contact() -> Guest {
        Guest {
            site: Site::Gallery,
            role: Contact(0),
            model: 100,
            handle: [3, 4],
            at: [0.; 4],
            since: 1_000,
            thread: 7,
            settled_since: None,
            accepted_idle: false,
        }
    }

    #[test]
    fn stale_actor_and_task_references_are_forgotten_together() {
        let original = Owner {
            generation: 1,
            thread: 7,
            native: 5,
        };
        for replacement in [
            Owner {
                generation: 2,
                ..original
            },
            Owner {
                thread: 9,
                ..original
            },
            Owner {
                native: 6,
                ..original
            },
        ] {
            let mut s = Visit {
                owner: original,
                site: Some(Site::Gallery),
                guests: vec![contact()],
                pending: Some(Request {
                    guest: contact(),
                    task: 1,
                    holder: [1; 4],
                    cancelled: false,
                }),
                ..Visit::default()
            };
            assert!(s.begin(replacement, 0, Some(Site::Gallery), [0.; 3], 42));
            assert!(s.guests.is_empty() && s.pending.is_none());
        }
    }

    #[test]
    fn rebooking_the_same_guest_replaces_only_the_invited_party() {
        let mut s = Visit::default();
        let owner = Owner::default();
        let site = Some(Site::Gallery);
        let roster = Site::Gallery.roster(Some((gallery::KEY, 0)));
        s.begin(owner, 1, site, [0.; 3], 1000);
        assert!(!s.begin(owner, 1, site, [0.; 3], 2000));
        let refresh = s.begin(owner, 2, site, [0.; 3], 3000);
        assert!(contact().leaving(site, refresh, &roster));
        let mechanic = Guest {
            role: Mechanic,
            ..contact()
        };
        assert!(!mechanic.leaving(site, refresh, &roster));
        assert_eq!(s.event_id, 2);
    }

    #[test]
    fn unfinished_or_unreadable_tasks_time_out_without_a_spurious_handle() {
        let mut bytes = [0u8; 64];
        bytes[0x28] = 4;
        bytes[0x30] = 5;
        for b in [None, Some(bytes.as_slice())] {
            assert!(completion(b, TASK_TIMEOUT_MS - 1).is_none());
            assert_eq!(completion(b, TASK_TIMEOUT_MS), Some((EMPTY, 0)));
        }
        bytes[0x12] = 5;
        assert_eq!(completion(Some(&bytes), 1), Some(([4, 5], 5)));
    }

    #[test]
    fn a_stationary_visitor_must_settle_continuously_before_an_introduction() {
        let mut g = contact();
        let player = [0.; 3];
        let guest = [3., 4., 0.];
        assert!(g.settled(1_100, true));
        assert!(g.settled(1_300, false));
        assert!(g.settled(2_000, true));
        assert!(g.introduction(4_499, player, guest).is_none());
        assert_eq!(
            g.introduction(4_500, player, guest),
            Some((gallery::KEY, 0))
        );
        assert!(g.introduction(4_500, player, [3., 4.1, 0.]).is_none());
        assert!(!g.settled(4_800, false));
        assert!(g.introduction(4_800, player, guest).is_none());
    }

    #[test]
    fn guest_positions_are_reserved_from_request_until_removal_in_this_home_only() {
        let home = shopentry::VICE_SEVEN_CONDO;
        let at = [1., 2., 3., 0.];
        let mut visit = Visit::default();
        let occupied = |s: &Visit| s.home_reserved(home, |spot| spot == at);
        assert!(!occupied(&visit));
        visit.pending = Some(Request {
            guest: Guest {
                site: Site::Home(home, 1),
                role: Mina,
                model: 1,
                handle: EMPTY,
                at,
                since: 0,
                thread: 0,
                settled_since: None,
                accepted_idle: false,
            },
            task: 1,
            holder: [0; 4],
            cancelled: false,
        });
        assert!(occupied(&visit));
        assert!(!visit.home_reserved(shopentry::BELVILLE, |_| true));
        let mut guest = visit.pending.take().unwrap().guest;
        guest.handle = [1, 2];
        visit.guests.push(guest);
        assert!(occupied(&visit));
        assert!(!visit.home_reserved(home, |spot| spot[0] > 2.));
        visit.guests.clear();
        assert!(!occupied(&visit));
    }

    #[test]
    fn borrowed_garages_and_businesses_never_host_house_parties() {
        assert!(available(0x01c6_75fb));
        assert!(available(shopentry::BELVILLE));
        assert!(!available(shopentry::DIABLO_GARAGE));
        assert!(!available(shopentry::PEGASSI_GARAGE));
        assert!(!available(gallery::KEY));
        let cabaret = shopentry::WAYS
            .iter()
            .find(|w| w.name == "Delights Cabaret")
            .unwrap();
        assert!(!available(cabaret.key));
    }

    #[test]
    fn event_is_local_and_sunrise_keeps_the_regular_staff() {
        let home = Site::Home(0x01c6_75fb, 1);
        for site in [
            home,
            Site::Gallery,
            Site::Villa,
            Site::Yacht(0, [1, 2]),
            Site::Yacht(1, [2, 3]),
        ] {
            let regular = site.roster(None);
            assert_eq!(regular, site.roster(Some((0, 0))));
            assert_eq!(regular, site.roster(Some((site.key(), CONTACTS.len()))));
            for i in 0..CONTACTS.len() {
                let list = site.roster(Some((site.key(), i)));
                assert_eq!(list.first(), Some(&Contact(i)));
                assert!(list.len() <= LIMIT);
                assert!(regular.iter().all(|r| list.contains(r)));
                for (j, r) in list.iter().enumerate() {
                    assert!(!list[..j].iter().any(|p| p.model() == r.model()));
                }
            }
        }
        assert_eq!(Site::Gallery.roster(None), vec![Mechanic, Mina]);
        assert_eq!(home.roster(None), vec![Mina]);
        assert!(Site::Villa.roster(None).is_empty());
        assert!(Site::Yacht(1, [2, 3]).roster(None).is_empty());
    }

    #[test]
    fn fixed_posts_stay_off_turntables_and_out_of_vault_aisle() {
        for r in Site::Gallery.roster(Some((gallery::KEY, 2))) {
            let [x, y, _] = gallery_post(r).unwrap();
            assert!(x.abs() < 17. && y.abs() < 10. && y.abs() >= 2.);
            for a in [-11., 0., 11.] {
                for b in [-6.2, 6.2] {
                    assert!((x - a).hypot(y - b) > 5.0);
                }
            }
        }
        for r in Site::Villa.roster(Some((shopisland::KEY, 1))) {
            let [x, y, _] = terrace(r).unwrap();
            assert!((10.5..15.).contains(&x) && (-7.0..0.).contains(&y));
        }
    }

    #[test]
    fn both_yachts_use_separate_posts_clear_of_boarding_and_paid_crew() {
        for (i, yacht) in yacht::YACHTS.iter().enumerate() {
            let occupied = if i == 0 {
                [
                    [0., 11.6, 2.97],
                    [0., -7.5, 3.12],
                    [-1.75, -7.8, 3.12],
                    [0.6, -6.4, 3.2],
                ]
            } else {
                [
                    [0., 10.25, 2.77],
                    [1.25, -7.4, 2.42],
                    [0., -11.75, 1.52],
                    [-0.5, -6.4, 2.5],
                ]
            };
            let mut seen = occupied.to_vec();
            for r in Site::Yacht(i, [1, 2]).roster(Some((yacht.key, 0))) {
                let at = deck(i, r).unwrap();
                assert!(seen.iter().all(|&p| clear_of(at, p)));
                seen.push([at[0], at[1], at[2]]);
            }
        }
    }

    #[test]
    fn vice_seven_seating_rejects_both_observed_bad_positions() {
        // Frame 5354, from the same run as these recorded actor origins.
        assert!(condo_seating([1361.8815, 1385.3622, 11.34], 0.63));
        assert!(condo_seating([1360.1677, 1384.3202, 11.34], 0.43));
        let key = shopentry::VICE_SEVEN_CONDO;
        let entry = [1361.30, 1382.95, 12.30];
        let list = Site::Home(key, 1).roster(Some((key, 0)));
        assert_eq!(&list[..2], &[Contact(0), Mina]);
        let mut places = Vec::new();
        for i in 0..CONDO_POSTS.len() {
            let at = home_candidate(key, entry, 3 * i);
            let [x, y, z, _] = at;
            assert!(!condo_seating([x, y, z], 0.43));
            assert!((x - entry[0]).hypot(y - entry[1]) >= 1.45);
            if places.iter().all(|&p| clear_of(at, p)) {
                places.push([x, y, z]);
            }
        }
        assert!(places.len() >= 3);
    }

    #[test]
    fn condo_posts_bypass_the_dog_walk_and_reach_the_settled_owner() {
        // Run 075721 put Mina across the Labrador's previously clear walk.
        for p in [
            [1357.95, 1381.92, 11.34],
            [1358.26, 1381.52, 11.34],
            [1358.43, 1381.65, 11.34],
            [1359.75, 1382.53, 11.34],
        ] {
            assert!(condo_aisle(p));
        }
        let home = shopentry::VICE_SEVEN_CONDO;
        let owner = [1361.30, 1383.19, 12.37];
        for (i, [x, y]) in CONDO_POSTS.into_iter().enumerate() {
            let at = home_candidate(home, owner, i * 3);
            assert_eq!([at[0], at[1]], [x, y]);
            assert!(!condo_aisle([x, y, at[2]]));
            assert!(clear_of(at, owner));
        }
    }

    #[test]
    fn booking_the_last_condo_spot_gives_the_contact_priority_over_mina() {
        let home = shopentry::VICE_SEVEN_CONDO;
        let site = Site::Home(home, 0x9ea01);
        let mina = Guest {
            role: Mina,
            site,
            ..contact()
        };
        let party = site.roster(Some((home, 0)));
        assert!(mina.leaving(Some(site), true, &party));
        assert!(!mina.leaving(Some(site), false, &party));
        assert!(!mina.leaving(Some(site), true, &site.roster(None)));
        let site = Site::Gallery;
        let host = Guest { site, ..mina };
        assert!(!host.leaving(Some(site), true, &site.roster(Some((gallery::KEY, 0)))));
    }

    #[test]
    fn nearby_props_respect_rotation_seat_depth_and_overhead_clearance() {
        let sofa = ([-1.276, -0.833, 0.], [1.264, 0.174, 0.997]);
        assert!(overlaps_box([1.5, 0., 0.], 0.43, [0.; 3], 0., sofa));
        assert!(!overlaps_box([1.5, 0., 0.], 0.43, [0.; 3], 90., sofa));
        assert!(overlaps_box([0., -1.1, 0.], 0.43, [0.; 3], 0., sofa));
        let rug = ([-1., -1., 0.], [1., 1., 0.025]);
        assert!(!overlaps_box([0.; 3], 0.43, [0.; 3], 90., rug));
        assert!(!overlaps_box([0.; 3], 0.43, [0., 0., 2.], 30., sofa));
    }

    #[test]
    fn indoor_guests_face_the_host_at_distinct_distances() {
        for n in 0..36 {
            let [x, y, _, h] = home_post([0., 0., 1.], n);
            let (sin, cos) = h.to_radians().sin_cos();
            assert!((x.hypot(y) - (x * sin - y * cos)).abs() < 0.001);
            assert!(x.hypot(y) >= 1.59);
        }
    }

    #[test]
    fn rooms_and_deliveries_take_priority_over_guests() {
        let capacity = RESERVE_FOR_GAME as u32 + 100;
        assert!(!enough_room((-1, capacity), 0));
        assert!(!enough_room((94, capacity), 0));
        assert!(!enough_room((91, capacity), 3));
        assert!(enough_room((91, capacity), 2));
    }
}
