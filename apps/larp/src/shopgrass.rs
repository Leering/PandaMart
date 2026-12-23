//! Keeps the grass of a meadow out of a house that stands on it.
//!
//! The ground cover is generated and has no objects, so shopislandclear.rs
//! cannot hide it. The game keeps a table of vegetation modifiers for it, which
//! its own explosions, vehicles and scripts use (read in build 1794606036):
//! - ADD_VEG_MODIFIER_SPHERE (place 2, radius, type, flags, owner entity 2)
//!   0x3c05190 -> 0x3c37af0 -> 0x1b8fde0. Returns a handle, or -1 if the table
//!   is full. Without an owner nothing else removes the entry.
//! - REMOVE_VEG_MODIFIER_SPHERE (pointer to the handle, 0) 0x3c11690 ->
//!   0x12fff20. Writes -1 to the handle.
//!
//! The game never clears the table on a load: its set-up at 0x577de60 runs once
//! and only the end of the program frees it (0x25c47b0). A handle therefore
//! stays ours after a load and has to be removed, or the meadow stays bare.
use super::mansionplan::{Entrance, Plan, Rect};
use super::{call, place, switch};
use crate::modaddr::{Addr, internal, vise};
use std::sync::{Mutex, OnceLock};

const ADD_VEG_MODIFIER_SPHERE: Addr = vise::GRAPHICS::ADD_VEG_MODIFIER_SPHERE;
const REMOVE_VEG_MODIFIER_SPHERE: Addr = vise::GRAPHICS::REMOVE_VEG_MODIFIER_SPHERE;
/// Entries in use and room for all of them, two u16.
const VEG_MODIFIERS: Addr = internal::VEG_MODIFIERS;

/// Type bit 1 leaves plants out altogether. It is the only type whose change
/// the game answers by looking at the plants with collision again (0xf70c40).
const CULL: u32 = 1;
/// All plants but trees (64) and rocks (128), which keep their collision and
/// must not turn invisible. 0xf70c40 shows 4 and 32 to be plants with
/// collision, as the bushes and saplings of RDR2 are. The other values are from
/// RDR2 too: litter 1, grass 2, weeds 8, flowers 16, long grass 256.
const PLANTS: u32 = !(64 | 128);

/// The survey allows a floor 0.2 m over the highest ground under it, and one
/// further up than this is out of reach of the tallest grass.
const LIFT: f32 = 0.2;
const DEEP: f32 = 3.;
/// How far the meadow may be bare beside the marble.
const BESIDE: f32 = 2.2;
/// The spheres reach this far over each other. At 5 km from the middle of the
/// map a place is only known to half a millimetre.
const OVER: f32 = 0.02;
/// The widest marble around the walls that shopmansionenvelope.rs lays, on the
/// left and right and before the front and the garden: around the house, and
/// around the garage and the path to it. The entrance steps stand before that,
/// 0.3 m for each of up to twelve.
const TERRACE: [f32; 2] = [0.95, 2.95];
const YARD: [f32; 2] = [1.05, 1.25];
const STEPS: [f32; 2] = [2.6, 3.6];

/// Asked for in one pass, as many as the clearing of Panda Key.
const BATCH: usize = 8;
/// After a full table.
const RETRY: u64 = 30_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Sphere {
    at: [f32; 3],
    radius: f32,
}

#[cfg(test)]
impl Sphere {
    pub fn covers(&self, p: [f32; 3]) -> bool {
        super::dist(self.at, p) <= self.radius
    }
}

/// Whether grass can reach a floor `drop` above the lowest ground.
pub(super) fn reaches(drop: f32) -> bool {
    drop < DEEP
}

/// As few spheres of one size as cover `r`, by their middle and their radius
/// at the floor. `rise` is how far the ground goes up and down around them.
fn cover(r: Rect, rise: f32) -> (Vec<[f32; 2]>, f32) {
    let size = [r.max[0] - r.min[0], r.max[1] - r.min[1]];
    let of = |n: [usize; 2]| {
        let half = [0, 1].map(|i| size[i] / n[i] as f32 * 0.5);
        (half, half[0].hypot(half[1]).hypot(rise) + OVER)
    };
    let mut best = [1, 1];
    // Sixteen a side are 100 m and more.
    let all = (1..=16).flat_map(|x| (1..=16).map(move |y| [x, y]));
    let fits = |n: &[usize; 2]| {
        let (half, radius) = of(*n);
        radius - half[0].min(half[1]) <= BESIDE
    };
    if let Some(n) = all.filter(fits).min_by_key(|n| n[0] * n[1]) {
        best = n;
    }
    let (half, radius) = of(best);
    let middle = |i: usize, k: usize| r.min[i] + half[i] * (2 * k + 1) as f32;
    let at = (0..best[0]).flat_map(|x| (0..best[1]).map(move |y| (x, y)));
    (at.map(|(x, y)| [middle(0, x), middle(1, y)]).collect(), radius)
}

/// The marble of the street floor on the ground: the house with its terrace,
/// the garage, the path to it and the entrance steps.
fn marble(p: &Plan) -> Vec<Rect> {
    let grown = |r: Rect, by: [f32; 2]| {
        Rect::between([r.min[0] - by[0], r.min[1] - by[1]], [r.max[0] + by[0], r.max[1] + by[1]])
    };
    let house = grown(p.house, TERRACE);
    let mut out = vec![house];
    if !p.garage.bays.is_empty() {
        out.push(grown(p.garage.floor, YARD));
        out.extend(p.garage.path.map(|r| grown(r, YARD)));
    }
    for d in &p.doors {
        if let Entrance::Front(_) = d.entrance {
            let x = d.span.center()[0];
            let half = STEPS[0] * 0.5;
            out.push(Rect::between([x - half, house.min[1] - STEPS[1]], [x + half, house.min[1]]));
        }
    }
    out
}

/// What keeps the grass out of the house `p` and off its `drive`. `drop` is
/// the height of the floor over the lowest ground, `on_ground` puts a point of the drawing,
/// counted from the floor, into the world.
pub(super) fn under(
    p: &Plan,
    drop: f32,
    drive: Option<Rect>,
    on_ground: impl Fn([f32; 3]) -> [f32; 3],
) -> Vec<Sphere> {
    if !reaches(drop) {
        return Vec::new();
    }
    let rise = ((drop - LIFT) * 0.5).max(0.3);
    let z = -LIFT - rise;
    let mut out = Vec::new();
    for r in marble(p).into_iter().chain(drive) {
        let (at, radius) = cover(r, rise);
        out.extend(at.into_iter().map(|[x, y]| Sphere { at: on_ground([x, y, z]), radius }));
    }
    out
}

/// What the game answers.
trait Table {
    /// Entries in use and room for all of them.
    fn room(&self) -> Option<[u16; 2]>;
    fn add(&mut self, s: &Sphere) -> i32;
    /// Leaves -1 once the entry is gone.
    fn remove(&mut self, handle: &mut i32);
}

struct Grass {
    wanted: Vec<Sphere>,
    held: Vec<(Sphere, i32)>,
    /// Not before this time, after the table was full.
    wait: u64,
    added: u32,
    removed: u32,
    refused: u32,
}

static GRASS: Mutex<Grass> = Mutex::new(Grass::NEW);

impl Grass {
    const NEW: Self = Self { wanted: Vec::new(), held: Vec::new(), wait: 0, added: 0, removed: 0, refused: 0 };

    fn settled(&self) -> bool {
        self.held.len() == self.wanted.len() && self.held.iter().all(|h| self.wanted.contains(&h.0))
    }

    /// Some of what is left to do. Entries nobody wants go first.
    fn pass(&mut self, now: u64, t: &mut impl Table) {
        if self.settled() {
            return;
        }
        for _ in 0..BATCH {
            if let Some(i) = self.held.iter().position(|h| !self.wanted.contains(&h.0)) {
                t.remove(&mut self.held[i].1);
                if self.held[i].1 != -1 {
                    // The call did not go through. The handle stays ours.
                    return;
                }
                self.held.remove(i);
                self.removed += 1;
            } else if let Some(s) = self.wanted.iter().find(|s| !self.held.iter().any(|h| h.0 == **s)).copied() {
                if now < self.wait {
                    return;
                }
                // A quarter of the table stays free for the game.
                let room = t.room();
                let free = room.is_some_and(|[used, all]| used < all - all / 4);
                let handle = if free { t.add(&s) } else { -1 };
                if handle < 1 {
                    self.refused += 1;
                    self.wait = now + RETRY;
                    self.report("no room, trying again in 30 s", room);
                    return;
                }
                self.held.push((s, handle));
                self.added += 1;
            }
            if self.settled() {
                self.wait = 0;
                self.report("done", t.room());
                return;
            }
        }
    }

    fn report(&self, what: &str, room: Option<[u16; 2]>) {
        let [used, all] = room.unwrap_or_default();
        tracing::info!(
            "house grass: {what}, {} spheres stand of {}, added {} removed {} refused {}, table {used} of {all}",
            self.held.len(),
            self.wanted.len(),
            self.added,
            self.removed,
            self.refused
        );
    }
}

/// Keeps the grass out of these spheres from now on, and out of no others.
pub(super) fn want(spheres: Vec<Sphere>) {
    let mut g = GRASS.lock().unwrap_or_else(|e| e.into_inner());
    if g.wanted != spheres {
        g.wanted = spheres;
        g.wait = 0;
    }
}

/// LARP_MANSION_GRASS for a test: `off`, or another `<type>,<flags>`.
fn choice(text: Option<&str>) -> Option<[u32; 2]> {
    let number = |t: &str| {
        let t = t.trim();
        t.strip_prefix("0x").map_or_else(|| t.parse().ok(), |h| u32::from_str_radix(h, 16).ok())
    };
    let Some(text) = text else { return Some([CULL, PLANTS]) };
    if text == "off" {
        return None;
    }
    let asked = text.split_once(',').and_then(|(a, b)| Some([number(a)?, number(b)?]));
    // Leave out, flatten, and flatten on a raised ground.
    if let Some([kind @ 1..=7, flags]) = asked {
        return Some([kind, flags]);
    }
    tracing::warn!("house grass: LARP_MANSION_GRASS={text} not understood");
    Some([CULL, PLANTS])
}

struct Game {
    image: usize,
    kind: u32,
    flags: u32,
}

impl Table for Game {
    fn room(&self) -> Option<[u16; 2]> {
        let at = self.image + VEG_MODIFIERS;
        // SAFETY: two aligned u16 of the image's data, resolved for this build.
        (at != 0).then(|| unsafe { (at as *const [u16; 2]).read_volatile() })
    }

    fn add(&mut self, s: &Sphere) -> i32 {
        let [a, b] = place(s.at);
        let r = u64::from(s.radius.to_bits());
        // SAFETY: as `tick`, which has looked at the address.
        unsafe { call(self.image + ADD_VEG_MODIFIER_SPHERE, &[a, b, r, self.kind.into(), self.flags.into(), 0, 0])[0] as i32 }
    }

    fn remove(&mut self, handle: &mut i32) {
        let to = std::ptr::from_mut(handle) as u64;
        // SAFETY: as `tick`. The game reads and writes four bytes there.
        unsafe { call(self.image + REMOVE_VEG_MODIFIER_SPHERE, &[to, 0]) };
    }
}

/// Once a pass of the maker thread, beside the other calls that change the
/// world.
///
/// # Safety
/// As `call`, on the maker thread.
pub(super) unsafe fn tick(image: usize, now: u64) {
    static CHOICE: OnceLock<Option<[u32; 2]>> = OnceLock::new();
    let mut g = GRASS.lock().unwrap_or_else(|e| e.into_inner());
    if g.settled() {
        return;
    }
    let Some([kind, flags]) = *CHOICE.get_or_init(|| choice(switch("LARP_MANSION_GRASS").as_deref())) else {
        return;
    };
    if image + ADD_VEG_MODIFIER_SPHERE == 0 || image + REMOVE_VEG_MODIFIER_SPHERE == 0 {
        return;
    }
    g.pass(now, &mut Game { image, kind, flags });
}

#[cfg(test)]
#[path = "shopgrass_tests.rs"]
mod tests;
