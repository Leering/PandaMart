//! The box by which the title decides whether a piece is in view.
//!
//! Each object has a box of its own for that. One job of the title writes it,
//! once after the object was made and then only when it is asked to, and
//! SET_OBJECT_SCALE does not ask. If the job was faster than the scale, the box
//! stays at the size of the model for good, and the piece goes missing as soon
//! as that small box is out of view. HomeScout 20261223-015718-426 has a house
//! where this hit every pane and the garage doors, and one where it hit none.
//!
//! The job has a flag for an object whose box is that of its model times its
//! scale. The repair sets the flag and asks for a new box. Without the flag the
//! job takes the box of the collision, which may be a good deal smaller than what
//! is drawn, so every other box is repaired, whatever its size is.
//!
//! Before it looks at the flag, the job asks whether the object is broken, bent
//! or has joints, and then takes the box of its pieces (0x37ec120). That box is
//! right as it is. So a piece is judged once, when it is new, and is let alone
//! afterwards.
use crate::modaddr::internal;
use super::{Addr, Prop, entity_handle, f32_at, read, set_object_scale, switch, u32_at, u64_at};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};

type Handle = [u64; 2];
type Point = [f32; 3];

/// The box of an object from its number, 0 if it has none.
const BOX_OF: Addr = internal::BOX_OF;
/// Asks for a new box, by the number of the object. It goes into a queue which
/// any thread may write to.
const BOX_ASK: Addr = internal::BOX_ASK;

/// Where the title keeps what is read here: in the object, in what it knows of
/// the model, and beside the box.
const KIND: usize = 0x20;
const NUMBER: usize = 0x9c;
const LEAVING: usize = 0xb0;
const MODEL_BOX: usize = 0x30;
const OWNER: usize = 8;
const FLAGS: usize = 0x10;
const ASKED: usize = 0x14;
const BOX: usize = 0x20;
/// The flag for a box of the model times the scale.
const SCALED: u32 = 1;

/// Time between two looks while something is open, and afterwards, in ms. The
/// job runs in the frame after it was asked.
const OPEN: u64 = 250;
const AGAIN: u64 = 1000;
/// How long a box which was asked for may take.
const PATIENCE: u64 = 3000;
/// The job may have looked at the flag just before it was set.
const TRIES: u8 = 3;
/// How far a side of a box may be off, in parts of its longest side. The title
/// works out the plain product, so this is for rounding only. Two pieces of one
/// house are planned at 1.0095, and that has to be told from 1.
const NEAR: f32 = 0.002;
/// In a test the scale comes this long after the last piece was made.
const LATE: u64 = 3000;
/// Lines about single pieces.
const LINES: u8 = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    Repair,
    /// Only counts.
    Look,
    /// Sets the scale when the job is long over, so that every box is wrong
    /// for certain, and repairs them.
    Late,
}

/// `LARP_HOUSE_BOXES=look` or `late`, in a test only.
fn way() -> Way {
    if switch("LARP_TEST_DND").as_deref() != Some("1") {
        return Way::Repair;
    }
    match switch("LARP_HOUSE_BOXES").as_deref() {
        Some("look") => Way::Look,
        Some("late") => Way::Late,
        _ => Way::Repair,
    }
}

/// Whether the pieces of a house get their scale from `Boxes::hold`.
pub(super) fn late() -> bool {
    way() == Way::Late
}

/// The box of a model and that of an object of it, in the axes of the object.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Pair {
    model: [Point; 2],
    seen: [Point; 2],
}

fn sides([lo, hi]: [Point; 2]) -> Point {
    [0, 1, 2].map(|i| hi[i] - lo[i])
}

/// Why the box of a piece is not known yet, and what is there if the title was
/// asked for another one.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Open {
    why: &'static str,
    now: Option<Pair>,
}

impl From<&'static str> for Open {
    fn from(why: &'static str) -> Self {
        Self { why, now: None }
    }
}

/// Whether the box of an object is that of its model times its scale. None if one
/// of the two is no box, because it has not been made yet.
fn fits(pair: Pair, scale: f32) -> Option<bool> {
    let longest = |b| sides(b).into_iter().fold(0., f32::max);
    let there = |b| sides(b).iter().all(|s| s.is_finite() && *s >= 0.) && longest(b) > 0.;
    if !there(pair.model) || !there(pair.seen) {
        return None;
    }
    let wanted = pair.model.map(|p| p.map(|v| v * scale));
    let near = NEAR * longest(wanted);
    let mut all = pair.seen.iter().flatten().zip(wanted.iter().flatten());
    Some(all.all(|(a, b)| (a - b).abs() <= near))
}

#[derive(Default)]
struct Seen {
    /// The first look, or the last repair.
    since: u64,
    /// Whether the box was right at the first look that found one, and at the
    /// last one. None as long as there is no box.
    before: Option<bool>,
    now: Option<bool>,
    tries: u8,
    /// The piece has been judged, and is only watched from here on.
    judged: bool,
    /// Another box at the last look, and a line about it.
    other: bool,
    changed: bool,
}

#[derive(Default)]
pub(super) struct Boxes {
    seen: HashMap<Handle, Seen>,
    last: u64,
    /// None until the first pass has looked for the functions of the title.
    found: Option<bool>,
    /// When the last piece was made, in a test with a late scale.
    complete: Option<u64>,
    scaled: bool,
    told: bool,
    lines: u8,
}

impl Boxes {
    fn ready(&mut self, image: usize) -> bool {
        *self.found.get_or_insert_with(|| {
            let found = image + BOX_OF != 0 && image + BOX_ASK != 0;
            if !found {
                tracing::warn!(
                    "house boxes: the title's functions were not found, no box is checked or repaired"
                );
            }
            found
        })
    }

    /// Whether the house still waits for its scale. Only in a test with a late
    /// scale, which it gives to all pieces at once.
    ///
    /// # Safety
    /// On a live script thread, with pieces which were made and still stand.
    pub unsafe fn hold(&mut self, image: usize, pieces: &[&Prop], coming: bool, now: u64) -> bool {
        if !late() || self.scaled {
            return false;
        }
        if coming || pieces.is_empty() {
            self.complete = None;
            return true;
        }
        if now < *self.complete.get_or_insert(now) + LATE {
            return true;
        }
        self.scaled = true;
        for p in pieces {
            // SAFETY: By contract.
            unsafe { set_object_scale(image, p.entity, p.scale) };
        }
        tracing::info!(
            "house boxes: test, scale of {} pieces set {LATE} ms after the last one was made",
            pieces.len()
        );
        true
    }

    /// Looks at the boxes of all scaled pieces of a house whose size is right,
    /// and repairs those which are not the box of the model times the scale. `at`
    /// has the address of an object and of what the title knows of its model.
    ///
    /// # Safety
    /// On a live script thread, with pieces which were made and still stand.
    pub unsafe fn check(
        &mut self,
        image: usize,
        pieces: &[&Prop],
        at: impl Fn(&Prop) -> Option<(usize, u64)>,
        now: u64,
    ) {
        let pause = if self.told { AGAIN } else { OPEN };
        if now < self.last + pause || pieces.is_empty() || !self.ready(image) {
            return;
        }
        self.last = now;
        let look = |p: &Prop| {
            // SAFETY: By contract.
            unsafe { find(image, p, at(p).ok_or("no object")?) }?.pair
        };
        let mark = |p: &Prop| {
            // SAFETY: By contract. Everything is looked up again, right before
            // the flag is set.
            if let Some(f) = at(p).and_then(|place| unsafe { find(image, p, place) }.ok()) {
                unsafe { f.repair(image) };
            }
        };
        self.pass(pieces, way(), look, mark, now);
    }

    /// `look` says why for a piece whose size or box is still open.
    fn pass(
        &mut self,
        pieces: &[&Prop],
        way: Way,
        look: impl Fn(&Prop) -> Result<Pair, Open>,
        mark: impl Fn(&Prop),
        now: u64,
    ) {
        let there: HashSet<_> = pieces.iter().map(|p| p.entity).collect();
        self.seen.retain(|e, _| there.contains(e));
        let mut open = false;
        let mut empty = Vec::new();
        for p in pieces {
            let found = look(p);
            let pair = found.ok();
            let mut right = pair.and_then(|b| fits(b, p.scale));
            let seen = self.seen.entry(p.entity).or_insert(Seen {
                since: now,
                ..Seen::default()
            });
            // The title may ask again and again for the box of a piece which moves
            // by itself. Then the one of its last frame counts if it is right.
            if let Err(Open { now: Some(b), .. }) = found
                && now >= seen.since + PATIENCE
                && fits(b, p.scale) == Some(true)
            {
                right = Some(true);
            }
            // From here on another box is the title's own doing: the piece is
            // broken or bent, and the mod cannot know which. The title may be
            // writing the box right now, so one look is not enough.
            if seen.judged {
                let other = right == Some(false);
                let tell = other && seen.other && seen.now == Some(true) && !seen.changed;
                seen.other = other;
                if tell {
                    seen.changed = true;
                    self.line(p, "changed since", pair);
                }
                continue;
            }
            // Nothing to judge yet, and nothing that a repair could go by. It is
            // looked at again, after the count too.
            let Some(right) = right else {
                open |= now < seen.since + PATIENCE;
                let (why, b) = match found {
                    Ok(b) => ("no size", Some(b)),
                    Err(o) => (o.why, o.now),
                };
                empty.push((p, format!("is not known, {why}"), b));
                continue;
            };
            seen.before.get_or_insert(right);
            if right || way == Way::Look || seen.tries == TRIES {
                (seen.now, seen.judged) = (Some(right), true);
                if !right && way != Way::Look {
                    self.line(p, "cannot be repaired", pair);
                }
                continue;
            }
            mark(p);
            seen.tries += 1;
            // Not known until the job has written a new box.
            (seen.since, seen.now) = (now, None);
            open = true;
        }
        if open || self.told {
            return;
        }
        self.told = true;
        let [all, before, after, unknown] = self.count();
        let way = match way {
            Way::Repair => "repair on",
            Way::Look => "repair off",
            Way::Late => "scale set late, repair on",
        };
        tracing::info!(
            "house boxes: {all} looked at, {before} with a wrong box before, {after} after, {unknown} not known ({way})"
        );
        for (p, why, pair) in empty {
            self.line(p, &why, pair);
        }
    }

    fn line(&mut self, p: &Prop, what: &str, pair: Option<Pair>) {
        if self.lines == LINES {
            return;
        }
        self.lines += 1;
        // A player's log has the count alone.
        if switch("LARP_TEST_DND").as_deref() != Some("1") {
            return;
        }
        let size = pair.map_or("none".into(), |b| {
            let [seen, model] = [b.seen, b.model].map(sides);
            format!("{seen:.3?}, its model {model:.3?}")
        });
        tracing::info!(
            "house boxes: piece {:#x} at {:.2?} {what}, box {size}, scale {}",
            p.model,
            p.at,
            p.scale
        );
    }

    /// How many there are, how many had a wrong box before and how many have one
    /// now, and how many have none that is known.
    fn count(&self) -> [usize; 4] {
        let all = || self.seen.values();
        [
            all().count(),
            all().filter(|s| s.before == Some(false)).count(),
            all().filter(|s| s.now == Some(false)).count(),
            all().filter(|s| s.now.is_none()).count(),
        ]
    }
}

/// The box of a piece, as it was at the time of the look.
struct Found {
    at: usize,
    number: u32,
    pair: Result<Pair, Open>,
}

/// What is not as it should be if there is none.
///
/// # Safety
/// On a live script thread, after `Boxes::ready`.
unsafe fn find(image: usize, p: &Prop, (at, kind): (usize, u64)) -> Result<Found, &'static str> {
    let object = read(at, LEAVING + 1).ok_or("not readable")?;
    // Type 4 is an object. The title marks one which is about to go.
    if object[0x30] != 4 || u64_at(&object, KIND) != kind || object[LEAVING] & 1 != 0 {
        return Err("another object");
    }
    // SAFETY: An object of the title's pool, as `sizes` found it.
    if unsafe { entity_handle(image, at) } != p.entity {
        return Err("another handle");
    }
    let number = u32_at(&object, NUMBER);
    // SAFETY: The title's own function. It only looks into its tables.
    let of: extern "win64" fn(u32) -> usize = unsafe { std::mem::transmute(image + BOX_OF) };
    let own = of(number);
    let own_box = read(own, BOX + 0x20).ok_or("no box of its own")?;
    // The four lowest bits hold something else.
    if own % 16 != 0 || u64_at(&own_box, OWNER) & !15 != at as u64 {
        return Err("the box of another object");
    }
    let points =
        |b: &[u8], from: usize| [from, from + 0x10].map(|c| [0, 4, 8].map(|i| f32_at(b, c + i)));
    let model = read(kind as usize + MODEL_BOX, 0x20).ok_or("no model")?;
    let pair = Pair {
        model: points(&model, 0),
        seen: points(&own_box, BOX),
    };
    let pair = match own_box[ASKED] {
        0 => Ok(pair),
        _ => Err(Open {
            why: "the title was asked for another one",
            now: Some(pair),
        }),
    };
    Ok(Found {
        at: own,
        number,
        pair,
    })
}

impl Found {
    /// # Safety
    /// In the same step as `find`, which has checked the owner of the box.
    unsafe fn repair(&self, image: usize) {
        // SAFETY: An aligned field of four bytes in the title's own pool, which
        // is never given back. The title writes another bit of it, so this one
        // is set without touching the rest.
        let flags = unsafe { AtomicU32::from_ptr((self.at + FLAGS) as *mut u32) };
        flags.fetch_or(SCALED, Ordering::AcqRel);
        // SAFETY: The title's own function, on the number of a live object.
        let ask: extern "win64" fn(u32) = unsafe { std::mem::transmute(image + BOX_ASK) };
        ask(self.number);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const MODEL: [Point; 2] = [[-0.02, 0., 0.], [0.02, 1.4, 2.8]];

    fn times(k: f32) -> [Point; 2] {
        MODEL.map(|p| p.map(|v| v * k))
    }

    fn piece(n: u64) -> Prop {
        let mut p = Prop::new(7, [1., 2., 3.], 10., true, None, u64::MAX, 0);
        (p.scale, p.entity) = (2.1, [n, n]);
        p
    }

    fn pair(seen: [Point; 2]) -> Option<Pair> {
        Some(Pair { model: MODEL, seen })
    }

    #[test]
    fn a_box_is_right_only_if_it_is_the_model_times_the_scale() {
        // The scales nearest to 1 in the houses, and some others.
        for scale in [0.2, 0.83, 0.93, 1.0095, 1.05, 1.19, 2.1, 6.75] {
            let fits = |k: f32| fits(pair(times(k)).unwrap(), scale);
            assert_eq!(fits(scale), Some(true));
            assert_eq!(fits(1.), Some(false), "{scale}");
            // A collision which is a little or much smaller than the model.
            for less in [0.96, 0.7, 0.1] {
                assert_eq!(fits(less), Some(false));
                assert_eq!(fits(scale * less), Some(false));
            }
        }
        // Every one of the six sides counts.
        for side in 0..6 {
            let mut seen = times(2.1);
            seen[side / 3][side % 3] += 0.02;
            assert_eq!(fits(pair(seen).unwrap(), 2.1), Some(false));
        }
    }

    /// Passes over `count` pieces of scale 2.1, one each second. `look` gets the
    /// number of the pass, of the piece and of its repairs so far. Returns the
    /// repairs too.
    fn run(
        boxes: &mut Boxes,
        count: u64,
        passes: std::ops::Range<u64>,
        way: Way,
        look: impl Fn(u64, usize, u8) -> Option<Pair>,
    ) -> Vec<u8> {
        run_open(boxes, count, passes, way, |n, i, tries| {
            look(n, i, tries).ok_or(Open::from("nothing"))
        })
    }

    /// The same, where `look` says why there is no box.
    fn run_open(
        boxes: &mut Boxes,
        count: u64,
        passes: std::ops::Range<u64>,
        way: Way,
        look: impl Fn(u64, usize, u8) -> Result<Pair, Open>,
    ) -> Vec<u8> {
        let all: Vec<_> = (1..=count).map(piece).collect();
        let pieces: Vec<_> = all.iter().collect();
        let marks = RefCell::new(vec![0; count as usize]);
        let i = |p: &Prop| p.entity[0] as usize - 1;
        for n in passes {
            let look = |p: &Prop| look(n, i(p), marks.borrow()[i(p)]);
            let mark = |p: &Prop| marks.borrow_mut()[i(p)] += 1;
            boxes.pass(&pieces, way, look, mark, n * AGAIN);
        }
        marks.into_inner()
    }

    #[test]
    fn every_wrong_box_is_repaired_whatever_its_size() {
        let start = [times(2.1), times(1.), times(0.6), times(1.7)];
        for (way, deaf, after, marks) in [
            (Way::Repair, 0, 0, [0, 1, 1, 1]),
            // The job can miss the flag once or twice.
            (Way::Late, 2, 0, [0, 3, 3, 3]),
            (Way::Repair, 9, 3, [0, TRIES, TRIES, TRIES]),
            (Way::Look, 0, 3, [0; 4]),
        ] {
            let mut boxes = Boxes::default();
            let look = |_, i: usize, tries| pair(if tries > deaf { times(2.1) } else { start[i] });
            assert_eq!(run(&mut boxes, 4, 1..10, way, look), marks);
            assert!(boxes.told);
            assert_eq!(boxes.count(), [4, 3, after, 0]);
        }
    }

    /// The box of a broken piece follows what is left of it. That is no fault, and
    /// a repair every second would be one.
    #[test]
    fn a_piece_which_breaks_later_is_let_alone() {
        // One that was right at once, and one that was repaired.
        let look = |n: u64, i: usize, tries: u8| match n {
            0..10 if i == 1 && tries == 0 => pair(times(1.)),
            0..10 => pair(times(2.1)),
            // The pieces lie apart, each time in another way.
            _ => pair(times(2.5 + n as f32 / 10.)),
        };
        let mut boxes = Boxes::default();
        assert_eq!(run(&mut boxes, 2, 1..10, Way::Repair, look), [0, 1]);
        let told = boxes.count();
        assert_eq!((told, boxes.lines), ([2, 1, 0, 0], 0));
        assert_eq!(run(&mut boxes, 2, 10..200, Way::Repair, look), [0, 0]);
        // One line for each, and nothing else changes.
        assert_eq!((boxes.count(), boxes.lines), (told, 2));
    }

    /// The title takes the box of its joints for a piece that bends or has a leaf
    /// that turns, whatever the flag says.
    #[test]
    fn a_piece_with_a_box_of_its_own_is_named_and_not_tried_for_ever() {
        let look = |n: u64, _: usize, _: u8| pair(times(1.9 + (n % 3) as f32 / 100.));
        let mut boxes = Boxes::default();
        assert_eq!(run(&mut boxes, 1, 1..200, Way::Repair, look), [TRIES]);
        // It is counted as wrong, since nobody knows whether it is all in there.
        assert_eq!((boxes.count(), boxes.lines), ([1, 1, 1, 0], 1));
        // A box that moves for one look only, while the title writes it.
        let look = |n: u64, _: usize, _: u8| pair(times(if n % 2 == 0 { 2.1 } else { 2.2 }));
        let mut boxes = Boxes::default();
        assert_eq!(run(&mut boxes, 1, 2..200, Way::Repair, look), [0]);
        assert_eq!((boxes.count(), boxes.lines), ([1, 0, 0, 0], 0));
    }

    /// The screen of a cinema had no known box after 3 s, and the log did not say
    /// why (HomeScout 20261223-094531-375). This is one way to get there.
    #[test]
    fn a_box_which_the_title_always_writes_is_judged_by_its_last_one() {
        for (k, count) in [(2.1, [1, 0, 0, 0]), (1., [1, 0, 0, 1])] {
            let asked = Open {
                why: "asked",
                now: pair(times(k)),
            };
            let mut boxes = Boxes::default();
            let look = |_, _, _| Err(asked);
            let before = PATIENCE / AGAIN;
            assert_eq!(run_open(&mut boxes, 1, 1..before, Way::Repair, look), [0]);
            assert!(!boxes.told);
            assert_eq!(run_open(&mut boxes, 1, before..60, Way::Repair, look), [0]);
            assert!(boxes.told);
            assert_eq!(boxes.count(), count);
        }
    }

    #[test]
    fn a_piece_without_a_box_is_looked_at_again_and_not_repaired() {
        let none = [[f32::MAX; 3], [f32::MIN; 3]];
        for (model, seen) in [
            // The model is not there yet.
            ([[0.; 3]; 2], times(1.)),
            (none, times(1.)),
            // The object has no box yet.
            (MODEL, [[0.; 3]; 2]),
            (MODEL, none),
            (MODEL, times(f32::NAN)),
        ] {
            assert_eq!(fits(Pair { model, seen }, 2.1), None);
            let empty = Some(Pair { model, seen });
            let mut boxes = Boxes::default();
            assert_eq!(run(&mut boxes, 1, 1..4, Way::Repair, |_, _, _| empty), [0]);
            assert!(!boxes.told);
            assert_eq!(run(&mut boxes, 1, 4..60, Way::Repair, |_, _, _| empty), [0]);
            assert!(boxes.told);
            // It is named.
            assert_eq!((boxes.count(), boxes.lines), ([1, 0, 0, 1], 1));
            // It comes after a minute, and too small.
            let late = |_, _, tries| pair(times(if tries == 0 { 1. } else { 2.1 }));
            assert_eq!(run(&mut boxes, 1, 60..70, Way::Repair, late), [1]);
            assert_eq!(boxes.count(), [1, 1, 0, 0]);
        }
        // One whose job never runs.
        let mut boxes = Boxes::default();
        assert_eq!(run(&mut boxes, 1, 1..9, Way::Late, |_, _, _| None), [0]);
        assert_eq!((boxes.told, boxes.lines), (true, 1));
        assert_eq!(boxes.count(), [1, 0, 0, 1]);
    }

    #[test]
    fn players_always_have_the_repair() {
        assert_eq!(way(), Way::Repair);
        assert!(!late());
    }
}
