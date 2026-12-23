//! The size at which the game draws the pieces of the desk model and of a
//! house.
//!
//! SET_OBJECT_SCALE keeps the scale, less 1, in two cells of the object's
//! matrix. Physics writes the whole matrix of an object which it moves, with 0
//! in both cells, and the piece is life-size again. The native then does
//! nothing for the scale it was asked for last. In HomeScout
//! 20261222-042338-120 this hit 3 of 1,792 pieces of the model. Two of them
//! had been pushed aside below the floor, where new pieces wait at full size.
use crate::modaddr::vise;
use super::piecebox::Boxes;
use super::{
    Addr, ENTITY_HANDLE, FREEZE_ENTITY_POSITION, OBJECT_POOL, Prop, PropState,
    SET_ENTITY_COORDS_NO_OFFSET, SET_ENTITY_HEADING, SET_ENTITY_ROTATION, call, dims, dist,
    entity_place, f32_at, live, place, pool_from, read, read_u64, set_object_scale, u64_at,
};
use std::collections::{HashMap, HashSet};

type Handle = [u64; 2];
type Point = [f32; 3];

/// Sets every light which belongs to an object, (entity, float).
const LIGHTS: Addr = vise::GRAPHICS::_SET_LIGHTS_INTENSITY_FOR_ENTITY;

/// Physics may still be busy with a piece when it is placed. A size counts
/// once it has lasted this long, in ms.
const SETTLED: u64 = 100;
/// Time between two looks, first while a size is open and then for good.
const OPEN: u64 = 50;
const AGAIN: u64 = 750;
/// How often a piece gets its place and scale once more. One which has kept
/// its size for `CALM` ms has all of them again.
const TRIES: u8 = 3;
const CALM: u64 = 10_000;
/// Looks through the game's objects for a piece which is not among them.
const LOOKS: u8 = 20;
/// How near the player may be to a solid piece which is placed again, in
/// metres. Between two passes a runner gets 0.6 m on.
const CLEAR: f32 = 1.;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Verdict {
    Right,
    /// Not long enough yet.
    Open,
    /// Place it once more.
    Wrong,
    /// Wrong, but the player is on it.
    Waits,
    Hopeless,
}

struct Seen {
    /// Address of the object, and of what the game knows of its model.
    at: usize,
    kind: u64,
    /// Found or placed the last time.
    since: u64,
    tries: u8,
    last: Verdict,
}

impl Seen {
    /// `free` tells whether the piece may be moved now.
    fn judge(&mut self, wanted: f32, drawn: f32, free: impl FnOnce() -> bool, now: u64) -> Verdict {
        let fits = (drawn - wanted).abs() < 0.02 * wanted;
        self.last = if fits && now >= self.since + SETTLED {
            if now >= self.since + CALM {
                self.tries = 0;
            }
            Verdict::Right
        } else if fits {
            Verdict::Open
        } else if self.last == Verdict::Hopeless {
            Verdict::Hopeless
        } else if !free() {
            Verdict::Waits
        } else if self.tries < TRIES {
            self.tries += 1;
            self.since = now;
            Verdict::Wrong
        } else {
            Verdict::Hopeless
        };
        self.last
    }
}

/// Scale at which an object is drawn along the ground and upwards, from the
/// first 0x70 bytes of it.
fn drawn(object: &[u8]) -> [f32; 2] {
    [0x5c, 0x6c].map(|at| 1. + f32_at(object, at))
}

/// The one which is farther from the scale the piece should have.
fn worst(drawn: [f32; 2], wanted: f32) -> f32 {
    let [a, b] = drawn;
    if (a - wanted).abs().total_cmp(&(b - wanted).abs()).is_gt() {
        a
    } else {
        b
    }
}

/// Whether an object is a piece of a model, which nobody can use. Anything
/// else in the two cells leaves it an ordinary object.
pub(super) fn miniature(object: &[u8]) -> bool {
    drawn(object).iter().all(|&k| k > 0. && k < 0.5)
}

/// The scale a piece was asked for.
fn wanted(p: &Prop) -> f32 {
    if p.office { p.office_scale } else { p.scale }
}

/// Whose pieces are meant.
type Ours = fn(&Prop) -> bool;

/// What the model on the desk and a house do not have in common.
pub(super) struct Rules<'a> {
    /// The start of every line in the log.
    pub name: &'static str,
    pub ours: Ours,
    /// All pieces are within `reach` of `near`.
    pub near: Point,
    pub reach: f32,
    /// Intensity for the lights of the pieces.
    pub glow: Option<f32>,
    /// A solid piece stays as it is while the player is on it.
    pub player: Option<Point>,
    /// Whether a piece which stays wrong goes. Any other one stays.
    pub goes: &'a dyn Fn(&Prop) -> bool,
}

#[derive(Default)]
pub(super) struct Sizes {
    seen: HashMap<Handle, Seen>,
    last: u64,
    looks: u8,
    /// The objects of this game cannot be read.
    blind: bool,
    /// Pieces which were placed again, and those of them which had to go.
    again: HashSet<Handle>,
    gone: HashSet<Handle>,
    told: bool,
    boxes: Boxes,
}

/// The intensity of the lights which belong to a piece. They may come up later
/// than the piece, so it takes more than one call.
///
/// # Safety
/// On a live script thread, with a piece which was made and still stands.
pub(super) unsafe fn set_glow(image: usize, p: &Prop, glow: f32) {
    let [a, b] = p.entity;
    if image + LIGHTS != 0 {
        // SAFETY: By contract.
        unsafe { call(image + LIGHTS, &[a, b, u64::from(glow.to_bits())]) };
    }
}

/// Pieces of one owner which are at another size than their model.
fn scaled(props: &[Prop], ours: Ours, now: u64) -> impl Iterator<Item = (usize, &Prop)> {
    let there = move |p: &Prop| ours(p) && p.until > now && p.state == PropState::Made;
    props
        .iter()
        .enumerate()
        .filter(move |(_, p)| there(p) && wanted(p) != 1.)
}

impl Sizes {
    fn all(&self, props: &[Prop], ours: Ours, now: u64, is: impl Fn(Verdict) -> bool) -> bool {
        let known = |p: &Prop| self.seen.get(&p.entity).is_some_and(|s| is(s.last));
        scaled(props, ours, now).all(|(_, p)| known(p))
    }

    /// Whether nothing more will be done about the size of any piece.
    pub fn sound(&self, props: &[Prop], ours: Ours, now: u64) -> bool {
        let done = |v| matches!(v, Verdict::Right | Verdict::Hopeless);
        self.blind || self.all(props, ours, now, done)
    }

    /// Once, as soon as every piece was made and is sound: how many were
    /// checked, how many of them placed again, and how many stayed wrong.
    pub fn tally(&mut self, props: &[Prop], ours: Ours, now: u64) -> Option<[usize; 3]> {
        let open = |p: &Prop| {
            let coming = matches!(
                p.state,
                PropState::Asked | PropState::Making | PropState::Late
            );
            ours(p) && p.until > now && coming
        };
        if self.told || self.blind || props.iter().any(open) || !self.sound(props, ours, now) {
            return None;
        }
        let there: HashSet<_> = scaled(props, ours, now).map(|(_, p)| p.entity).collect();
        let checked = there.union(&self.gone).count();
        let hopeless = |e: &&Handle| {
            self.seen
                .get(*e)
                .is_some_and(|s| s.last == Verdict::Hopeless)
        };
        let wrong = there
            .iter()
            .filter(hopeless)
            .chain(&self.gone)
            .collect::<HashSet<_>>()
            .len();
        self.told = checked > 0;
        self.told.then_some([checked, self.again.len(), wrong])
    }

    /// Looks at the size of every piece and repairs what it can. Returns the
    /// places in `props` of the pieces which have to go.
    ///
    /// # Safety
    /// On a live script thread.
    pub unsafe fn check(
        &mut self,
        image: usize,
        props: &[Prop],
        rules: &Rules,
        now: u64,
    ) -> Vec<usize> {
        let coming = |p: &Prop| {
            let new = matches!(p.state, PropState::Asked | PropState::Making);
            (rules.ours)(p) && p.until > now && new
        };
        let quiet = |v| !matches!(v, Verdict::Open | Verdict::Wrong);
        let pause = if self.all(props, rules.ours, now, quiet) {
            AGAIN
        } else {
            OPEN
        };
        if self.blind || now < self.last + pause || props.iter().any(coming) {
            return Vec::new();
        }
        self.last = now;
        let pieces: Vec<_> = scaled(props, rules.ours, now).collect();
        let entities: HashSet<_> = pieces.iter().map(|(_, p)| p.entity).collect();
        self.seen.retain(|e, _| entities.contains(e));
        if entities.iter().any(|e| !self.seen.contains_key(e)) {
            let models = pieces.iter().map(|(_, p)| p.model).collect();
            // SAFETY: By contract.
            for (entity, at, kind) in unsafe { objects(image, rules, &models) } {
                if !entities.contains(&entity) || self.seen.contains_key(&entity) {
                    continue;
                }
                let seen = Seen {
                    at,
                    kind,
                    since: now,
                    tries: 0,
                    last: Verdict::Open,
                };
                self.seen.insert(entity, seen);
            }
            let lost = entities.len() - self.seen.len();
            self.looks = if lost > 0 { self.looks + 1 } else { 0 };
            if self.looks == LOOKS {
                self.give_up(rules, lost);
                return Vec::new();
            }
        }
        let mut hopeless = Vec::new();
        for &(i, p) in &pieces {
            let Some(seen) = self.seen.get_mut(&p.entity) else {
                continue;
            };
            let Some(object) = read(seen.at, 0x90).filter(|b| u64_at(b, 0x20) == seen.kind) else {
                self.seen.remove(&p.entity);
                continue;
            };
            if let Some(glow) = rules.glow {
                // SAFETY: By contract, on an object of ours.
                unsafe { set_glow(image, p, glow) };
            }
            let (name, want) = (rules.name, wanted(p));
            let size = worst(drawn(&object), want);
            let before = seen.last;
            // SAFETY: By contract.
            let free = || {
                rules
                    .player
                    .is_none_or(|at| unsafe { off(image, at, p, &object, size) })
            };
            let verdict = seen.judge(want, size, free, now);
            let (model, [x, y, z]) = (p.model, p.at);
            match verdict {
                Verdict::Right | Verdict::Open => {}
                Verdict::Wrong => {
                    tracing::info!(
                        "{name}: piece {model:#x} drawn at {size:.3} instead of {want:.3}, placed once more ({x:.2} {y:.2} {z:.2})"
                    );
                    self.again.insert(p.entity);
                    // SAFETY: The piece was made and still has its object.
                    unsafe { place_again(image, p) };
                }
                _ if verdict == before => {}
                Verdict::Waits => {
                    tracing::info!(
                        "{name}: piece {model:#x} drawn at {size:.3} instead of {want:.3}, waits until the player is off it ({x:.2} {y:.2} {z:.2})"
                    );
                }
                Verdict::Hopeless => hopeless.push((i, size)),
            }
        }
        // Physics never took more than two pieces of a model. With most of
        // them wrong the cells mean something else in this game.
        if hopeless.len() > 8 && hopeless.len() * 2 > pieces.len() {
            self.give_up(rules, hopeless.len());
            return Vec::new();
        }
        let mut gone = Vec::new();
        for (i, size) in hopeless {
            let (p, goes) = (&props[i], (rules.goes)(&props[i]));
            let end = if goes { "removed" } else { "left there" };
            let (model, want, [x, y, z]) = (p.model, wanted(p), p.at);
            tracing::warn!(
                "{}: piece {model:#x} stays at {size:.3} instead of {want:.3}, {end} ({x:.2} {y:.2} {z:.2})",
                rules.name
            );
            if goes {
                self.gone.insert(p.entity);
                gone.push(i);
            }
        }
        gone
    }

    /// The box of every scaled piece, by which the title decides whether to draw
    /// it. Returns whether a test still holds the scales back, and then no size
    /// may be checked yet.
    ///
    /// # Safety
    /// On a live script thread.
    pub unsafe fn boxes(&mut self, image: usize, props: &[Prop], ours: Ours, now: u64) -> bool {
        let coming = props.iter().any(|p| {
            ours(p) && p.until > now && matches!(p.state, PropState::Asked | PropState::Making)
        });
        let pieces: Vec<_> = scaled(props, ours, now).map(|(_, p)| p).collect();
        // SAFETY: By contract. A piece which was made stands until it is asked
        // to go, and then it is not `Made` any more.
        unsafe {
            if self.boxes.hold(image, &pieces, coming, now) {
                return true;
            }
            if !coming {
                let seen = &self.seen;
                let at = |p: &Prop| {
                    let s = seen.get(&p.entity)?;
                    (s.last == Verdict::Right).then_some((s.at, s.kind))
                };
                self.boxes.check(image, &pieces, at, now);
            }
        }
        false
    }

    fn give_up(&mut self, rules: &Rules, pieces: usize) {
        self.blind = true;
        tracing::warn!(
            "{}: the size of {pieces} pieces cannot be read, none is checked",
            rules.name
        );
    }
}

/// Objects with one of these models around the middle, each with its address
/// and that of what the game knows of its model.
///
/// # Safety
/// On a live script thread.
unsafe fn objects(image: usize, rules: &Rules, models: &HashSet<u64>) -> Vec<(Handle, usize, u64)> {
    let pool = read_u64(image + OBJECT_POOL).and_then(|o| pool_from(OBJECT_POOL.key(), o as usize));
    let Some(pool) = pool.filter(|_| image + ENTITY_HANDLE != 0) else {
        return Vec::new();
    };
    // SAFETY: The title's own function. It writes 16 bytes.
    let handle: extern "win64" fn(usize, *mut u64, i32) =
        unsafe { std::mem::transmute(image + ENTITY_HANDLE) };
    let mut out = Vec::new();
    for i in live(&pool) {
        let at = pool.storage + i * pool.stride;
        let Some(b) = read(at, 0x90) else { continue };
        // Type 4 is an object.
        if b[0x30] != 4 || dist(entity_place(&b), rules.near) > rules.reach {
            continue;
        }
        let kind = u64_at(&b, 0x20);
        if !read_u64(kind as usize + 0x60).is_some_and(|m| models.contains(&m)) {
            continue;
        }
        let mut h = [0; 2];
        handle(at, h.as_mut_ptr(), 2);
        out.push((h, at, kind));
    }
    out
}

/// Objects with one of these models, each with its model and where it stands.
///
/// # Safety
/// On a live script thread.
pub(super) unsafe fn standing(
    image: usize,
    near: Point,
    reach: f32,
    models: &HashSet<u64>,
) -> Vec<(Handle, u64, Point)> {
    let rules = Rules {
        name: "",
        ours: |_| false,
        near,
        reach,
        glow: None,
        player: None,
        goes: &|_| false,
    };
    // SAFETY: By contract.
    let all = unsafe { objects(image, &rules, models) }.into_iter();
    all.filter_map(|(handle, at, kind)| {
        let place = entity_place(&read(at, 0x90)?);
        Some((handle, read_u64(kind as usize + 0x60)?, place))
    })
    .collect()
}

/// # Safety
/// A made piece whose object still exists, on a live script thread.
unsafe fn place_again(image: usize, p: &Prop) {
    let [a, b] = p.entity;
    let q = place(p.at);
    let r = place([p.tilt, p.pitch, p.heading].map(f32::to_radians));
    let want = wanted(p);
    unsafe {
        call(
            image + SET_ENTITY_COORDS_NO_OFFSET,
            &[a, b, q[0], q[1], 0, 0, 0, 0],
        );
        call(
            image + SET_ENTITY_HEADING,
            &[a, b, u64::from(p.heading.to_bits())],
        );
        call(image + SET_ENTITY_ROTATION, &[a, b, r[0], r[1], 2, 1]);
        // The native ignores the scale it was asked for last.
        for scale in [want * 0.5, want] {
            set_object_scale(image, p.entity, scale);
        }
        call(image + FREEZE_ENTITY_POSITION, &[a, b, 1]);
    }
}

/// Where a box stands, with its own X, Y and Z in the world.
pub(super) struct Pose {
    at: Point,
    axes: [Point; 3],
}

impl Pose {
    /// Degrees about X, Y and then Z, as the game turns a piece.
    pub fn planned(p: &Prop) -> Self {
        let [(sx, cx), (sy, cy), (sz, cz)] =
            [p.tilt, p.pitch, p.heading].map(|v| v.to_radians().sin_cos());
        let axes = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(|[x, y, z]: Point| {
            let (y, z) = (cx * y - sx * z, sx * y + cx * z);
            let (x, z) = (cy * x + sy * z, cy * z - sy * x);
            [cz * x - sz * y, sz * x + cz * y, z]
        });
        Self { at: p.at, axes }
    }

    /// As the game has the object now.
    fn of(object: &[u8]) -> Self {
        let axes = [0x40, 0x50, 0x60].map(|r| [0, 4, 8].map(|i| f32_at(object, r + i)));
        Self {
            at: entity_place(object),
            axes,
        }
    }

    /// Whether the player, 1 m over the soles, touches a box or stands on it.
    pub fn touches(&self, player: Point, [low, high]: [Point; 2], scale: f32) -> bool {
        [-1., 0., 0.9].iter().any(|up| {
            let d = [
                player[0] - self.at[0],
                player[1] - self.at[1],
                player[2] + up - self.at[2],
            ];
            let out = |i: usize| {
                let v: f32 = (0..3).map(|j| d[j] * self.axes[i][j]).sum();
                (low[i] * scale - v)
                    .max(v - high[i] * scale)
                    .max(0.)
                    .powi(2)
            };
            // Whatever is not a number may be under the player.
            !((0..3).map(out).sum::<f32>() >= CLEAR * CLEAR)
        })
    }
}

/// Whether a piece can be moved without taking the ground from under the
/// player, or putting a wall or floor into them. That goes for the place where
/// it stands now, drawn at `size`, and for its own.
///
/// # Safety
/// On a live script thread.
unsafe fn off(image: usize, player: Point, p: &Prop, object: &[u8], size: f32) -> bool {
    if !p.collision {
        return true;
    }
    // SAFETY: By contract.
    let Some((low, high)) = (unsafe { dims(image, p.model) }) else {
        // No model of a house is larger than this.
        return dist(player, p.at) > 40.;
    };
    !Pose::planned(p).touches(player, [low, high], wanted(p))
        && !Pose::of(object).touches(player, [low, high], size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen() -> Seen {
        Seen {
            at: 1,
            kind: 2,
            since: 1000,
            tries: 0,
            last: Verdict::Open,
        }
    }

    fn piece(scale: f32) -> Prop {
        let mut p = Prop::new(7, [1., 2., 3.], 10., true, None, u64::MAX, 0);
        (p.office, p.office_scale, p.tilt) = (true, scale, 90.);
        (p.state, p.entity) = (PropState::Made, [5, 6]);
        p
    }

    fn office(p: &Prop) -> bool {
        p.office
    }

    fn object(cells: [f32; 2]) -> [u8; 0x90] {
        let mut b = [0; 0x90];
        for (at, k) in [0x5c, 0x6c].into_iter().zip(cells) {
            b[at..at + 4].copy_from_slice(&k.to_le_bytes());
        }
        b
    }

    #[test]
    fn an_object_keeps_its_scale_less_one_in_its_matrix() {
        assert_eq!(drawn(&object([0.; 2])), [1.; 2]);
        for scale in [0.042_f32, 9.8] {
            let whole = drawn(&object([scale - 1.; 2]));
            assert!((worst(whole, scale) - scale).abs() < 1e-5);
            // Half of the matrix is as wrong as all of it.
            for half in [[scale - 1., 0.], [0., scale - 1.]] {
                assert_eq!(worst(drawn(&object(half)), scale), 1.);
            }
            assert!(worst(drawn(&object([scale - 1., f32::NAN])), scale).is_nan());
        }
    }

    #[test]
    fn only_a_piece_of_the_model_is_a_miniature() {
        assert!(miniature(&object([0.042 - 1.; 2])));
        // A real one, one made a little smaller, and cells with something else.
        for other in [
            [0.; 2],
            [-0.2; 2],
            [0.042 - 1., 0.],
            [-1.; 2],
            [-7.; 2],
            [f32::NAN; 2],
        ] {
            assert!(!miniature(&object(other)), "{other:?}");
        }
    }

    #[test]
    fn a_size_counts_only_once_physics_is_done_with_the_piece() {
        let mut s = seen();
        assert_eq!(s.judge(0.042, 0.042, || true, 1050), Verdict::Open);
        assert_eq!(s.judge(0.042, 0.042, || true, 1100), Verdict::Right);
        // It is looked at for as long as it stands there.
        assert_eq!(s.judge(0.042, 1., || true, 9000), Verdict::Wrong);
        assert_eq!(s.judge(0.042, 0.042, || true, 9050), Verdict::Open);
        assert_eq!(s.judge(0.042, 0.042, || true, 9100), Verdict::Right);
    }

    #[test]
    fn a_piece_which_stays_life_size_is_hopeless_after_three_tries() {
        let mut s = seen();
        for n in 1..=3 {
            assert_eq!(s.judge(0.042, 1., || true, 1000 + n * 50), Verdict::Wrong);
        }
        assert_eq!(s.judge(0.042, 1., || true, 1200), Verdict::Hopeless);
        assert_eq!(s.judge(0.042, f32::NAN, || true, 1250), Verdict::Hopeless);
    }

    #[test]
    fn a_house_which_stands_for_hours_has_every_try_again() {
        let mut s = seen();
        for hour in 1..9 {
            let now = hour * 3_600_000;
            for n in 0..3 {
                assert_eq!(s.judge(9.8, 1., || true, now + n * 50), Verdict::Wrong);
            }
            assert_eq!(s.judge(9.8, 9.8, || true, now + 200), Verdict::Right);
            assert_eq!(s.judge(9.8, 9.8, || true, now + 11_000), Verdict::Right);
        }
    }

    #[test]
    fn a_piece_under_the_player_waits_and_loses_no_try() {
        let mut s = seen();
        for now in 1100..1200 {
            assert_eq!(s.judge(9.8, 1., || false, now), Verdict::Waits);
        }
        assert_eq!((s.tries, s.since), (0, 1000));
        assert_eq!(s.judge(9.8, 1., || true, 1200), Verdict::Wrong);
        // Nor does it go from under them after the last try.
        s.tries = TRIES;
        assert_eq!(s.judge(9.8, 1., || false, 1250), Verdict::Waits);
        assert_eq!(s.judge(9.8, 1., || true, 1300), Verdict::Hopeless);
    }

    #[test]
    fn the_model_is_sound_once_the_size_of_every_piece_is_known() {
        let mut sizes = Sizes::default();
        // The table and the pins are life-size and have no scale to lose.
        let mut props = vec![piece(1.)];
        assert!(sizes.sound(&props, office, 10));
        props.push(piece(0.042));
        assert!(!sizes.sound(&props, office, 10));
        sizes.seen.insert([5, 6], seen());
        assert!(!sizes.sound(&props, office, 10));
        let done = [
            (Verdict::Waits, false),
            (Verdict::Hopeless, true),
            (Verdict::Right, true),
        ];
        for (last, sound) in done {
            sizes.seen.get_mut(&[5, 6]).unwrap().last = last;
            assert_eq!(sizes.sound(&props, office, 10), sound);
        }
    }

    #[test]
    fn a_house_is_counted_once_and_only_when_it_is_finished() {
        let mut sizes = Sizes::default();
        let numbered = |n| {
            let mut p = piece(9.8);
            p.entity = [n, n];
            p
        };
        let mut props: Vec<_> = (1..=5).map(numbered).collect();
        for n in 1..=5 {
            let last = if n < 4 {
                Verdict::Right
            } else {
                Verdict::Hopeless
            };
            sizes.seen.insert([n, n], Seen { last, ..seen() });
        }
        // The fourth one was left there. The fifth had to go.
        sizes.gone.insert([5, 5]);
        sizes.again.extend([[2, 2], [4, 4], [5, 5]]);
        for state in [PropState::Asked, PropState::Making, PropState::Late] {
            props[0].state = state;
            assert_eq!(sizes.tally(&props, office, 10), None);
        }
        props[0].state = PropState::Made;
        sizes.seen.get_mut(&[1, 1]).unwrap().last = Verdict::Waits;
        assert_eq!(sizes.tally(&props, office, 10), None);
        sizes.seen.get_mut(&[1, 1]).unwrap().last = Verdict::Right;
        assert_eq!(sizes.tally(&props, office, 10), Some([5, 3, 2]));
        assert_eq!(sizes.tally(&props, office, 10), None);
        // The count is the same after the removed piece has left.
        sizes.told = false;
        props.pop();
        sizes.seen.remove(&[5, 5]);
        assert_eq!(sizes.tally(&props, office, 10), Some([5, 3, 2]));
        // A game whose objects cannot be read never gets a clean count.
        (sizes.told, sizes.blind) = (false, true);
        assert_eq!(sizes.tally(&props, office, 10), None);
        assert_eq!(Sizes::default().tally(&[], office, 10), None);
    }

    #[test]
    fn the_player_is_on_a_floor_as_far_as_it_reaches() {
        // A stone leaf of 1.2 x 3 m, laid flat and 9.8 times its size.
        let mut p = piece(9.8);
        (p.at, p.heading, p.tilt, p.pitch) = ([100., 200., 10.], 37., 0., -90.);
        let leaf = [[0., 0., 0.], [0.0156, 1.1855, 2.9497]];
        let pose = Pose::planned(&p);
        // Its face looks up.
        assert!((pose.axes[0][2] - 1.).abs() < 1e-6);
        let on = |along: f32, across: f32, up: f32| -> Point {
            let [_, y, z] = pose.axes;
            let v = |i: usize| p.at[i] + z[i] * along + y[i] * across;
            [v(0), v(1), v(2) + up]
        };
        let touches = |at| pose.touches(at, leaf, 9.8);
        for (along, across) in [(0.1, 0.1), (28.8, 11.5), (14., 6.)] {
            // On it, sunk into it, and with the head below it.
            for up in [1.15, 0.4, -0.5] {
                assert!(touches(on(along, across, up)), "{along} {across} {up}");
            }
            // One storey above and below it.
            assert!(!touches(on(along, across, 5.)) && !touches(on(along, across, -3.)));
        }
        assert!(!touches(on(30.1, 6., 1.)) && !touches(on(14., -1.2, 1.)));
        // What is left of it at life size.
        assert!(!pose.touches(on(14., 6., 1.), leaf, 1.));
        assert!(pose.touches(on(2., 1., 1.), leaf, 1.));
        // An object whose place is no number may be anywhere.
        let broken = Pose {
            at: [f32::NAN; 3],
            ..pose
        };
        assert!(broken.touches([0.; 3], leaf, 1.));
    }
}
