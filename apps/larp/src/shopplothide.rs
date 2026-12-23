//! Hides the plants a house stands on and brings them back when it goes. The
//! same calls as shopislandclear.rs, each ended with the exact centre, radius
//! and model it was begun with.
use super::super::{CREATE_MODEL_HIDE, REMOVE_MODEL_HIDE, call, place};
use super::{Area, Plant, Point, Stance};
use std::sync::Mutex;

/// Around the foot of one tree.
const FOOT: f32 = 1.5;
/// Calls in one pass, half as many as the clearing of Panda Key makes.
const BATCH: usize = 4;

/// Plants of one model around a place.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in super::super) struct Hide {
    model: u64,
    at: Point,
    radius: f32,
}

impl Hide {
    #[cfg(test)]
    pub fn covers(&self, model: u64, at: Point) -> bool {
        self.model == model && (0..3).map(|i| (self.at[i] - at[i]).powi(2)).sum::<f32>() < self.radius.powi(2)
    }
}

/// What to hide for a house which takes up `stone`: every plant of `models` on
/// it, also those the survey could not see, and each tree of the stance that
/// only reaches over it. Two circles leave more green beside a long house than
/// one.
pub(super) fn clearing(models: &[u64], stone: Area, s: &Stance) -> Vec<Hide> {
    let Area(a, b) = stone;
    let size = [b[0] - a[0], b[1] - a[1]];
    let long = usize::from(size[1] > size[0]);
    let radius = (size[long] * 0.25).hypot(size[1 - long] * 0.5) + 0.5;
    let circles = [-0.25f32, 0.25].map(|part| {
        let mut p = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        p[long] += size[long] * part;
        s.world(p)
    });
    let mut out: Vec<_> =
        models.iter().flat_map(|&model| circles.map(|at| Hide { model, at, radius })).collect();
    let far = |p: &&Plant| circles.iter().all(|&c| super::flat([p.at[0], p.at[1]], [c[0], c[1]]) > radius - FOOT);
    out.extend(s.hide.iter().filter(far).map(|p| Hide { model: p.model, at: p.at, radius: FOOT }));
    out
}

struct Hides {
    wanted: Vec<Hide>,
    applied: Vec<Hide>,
}

static HIDES: Mutex<Hides> = Mutex::new(Hides { wanted: Vec::new(), applied: Vec::new() });

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Hide(Hide),
    Show(Hide),
}

impl Hides {
    /// Those no longer wanted come back first.
    fn step(&mut self) -> Option<Step> {
        if let Some(i) = self.applied.iter().position(|p| !self.wanted.contains(p)) {
            return Some(Step::Show(self.applied.remove(i)));
        }
        let next = *self.wanted.iter().find(|p| !self.applied.contains(p))?;
        self.applied.push(next);
        Some(Step::Hide(next))
    }
}

/// The plants to keep hidden from now on. None of them after an empty list.
pub(in super::super) fn want(plants: &[Hide]) {
    let mut h = HIDES.lock().unwrap_or_else(|e| e.into_inner());
    if h.wanted != plants {
        h.wanted = plants.to_vec();
    }
}

/// Once a pass of the maker thread.
///
/// # Safety
/// As `call`, on the maker thread.
pub(in super::super) unsafe fn tick(image: usize) {
    let mut h = HIDES.lock().unwrap_or_else(|e| e.into_inner());
    if h.wanted == h.applied || image + CREATE_MODEL_HIDE == 0 || image + REMOVE_MODEL_HIDE == 0 {
        return;
    }
    for _ in 0..BATCH {
        let Some(step) = h.step() else { return };
        let (Step::Hide(p) | Step::Show(p)) = step;
        let [a, b] = place(p.at);
        let r = u64::from(p.radius.to_bits());
        // SAFETY: by contract, with plants of the surveyed ground.
        unsafe {
            match step {
                Step::Hide(_) => call(image + CREATE_MODEL_HIDE, &[a, b, r, p.model, 1, 0]),
                Step::Show(_) => call(image + REMOVE_MODEL_HIDE, &[a, b, r, p.model, 0]),
            };
        }
        if h.applied.len() == h.wanted.len() {
            tracing::info!("plots: {} plant hides stand", h.applied.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plant(n: u64) -> Hide {
        Hide { model: n, at: [n as f32, 0., 0.], radius: FOOT }
    }

    fn settle(h: &mut Hides, wanted: &[u64]) -> Vec<Step> {
        h.wanted = wanted.iter().map(|&n| plant(n)).collect();
        std::iter::from_fn(|| h.step()).collect()
    }

    #[test]
    fn every_plant_that_was_hidden_comes_back() {
        let mut h = Hides { wanted: Vec::new(), applied: Vec::new() };
        let (hide, show) = (|n| Step::Hide(plant(n)), |n| Step::Show(plant(n)));
        assert_eq!(settle(&mut h, &[1, 2]), [hide(1), hide(2)]);
        assert_eq!(settle(&mut h, &[1, 2]), []);
        // Another house on the same plot.
        assert_eq!(settle(&mut h, &[2, 3]), [show(1), hide(3)]);
        assert_eq!(settle(&mut h, &[]), [show(2), show(3)]);
        assert_eq!(settle(&mut h, &[]), []);
        // Sent away before it was finished.
        h.wanted = vec![plant(1), plant(2)];
        assert_eq!(h.step(), Some(hide(1)));
        assert_eq!(settle(&mut h, &[]), [show(1)]);
    }
}
