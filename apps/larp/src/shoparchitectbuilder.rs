//! Resolves the house of a drawing beside the game's thread. The desk asks
//! every tick for the drawing it needs and goes on with the old model until
//! the answer is there. A large house takes many seconds, so the work on one
//! which nobody asks for any more stops as soon as another one is wanted.
use super::super::house;
use super::super::mansionplan::edit::Layout;
use super::super::mansiontrial::{Shown, failed, shown_at, unless};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Instant;

type Drawing = Vec<Layout>;
/// A drawing for the plot of the owned house, if there is one.
type Job = (Drawing, Option<&'static str>);
/// No house if the work was stopped.
type Answer = Option<(Shown, u32)>;

/// Undo, redo and a change of floor come back to these.
const KEPT: usize = 6;
/// Whoever needs a drawing asks every tick. The desk can need two at a time,
/// the drawing and what the player is moving. After so many questions about
/// others alone nobody needs it any more.
const FORGOTTEN: usize = 20;

#[derive(Default)]
pub(super) struct Builder {
    thread: Option<(mpsc::Sender<Job>, mpsc::Receiver<Answer>)>,
    /// The answers are for this plot.
    home: Option<&'static str>,
    /// What the thread works on.
    now: Option<Job>,
    /// How often others were asked for since somebody asked for that one.
    others: usize,
    /// The latest other drawing.
    next: Option<Drawing>,
    stop: Arc<AtomicBool>,
    kept: Vec<(Drawing, Arc<Shown>)>,
    /// How often the thread was asked.
    #[cfg(test)]
    pub jobs: usize,
}

fn work(jobs: &mpsc::Receiver<Job>, out: &mpsc::Sender<Answer>, stop: &Arc<AtomicBool>) {
    while let Ok(job) = jobs.recv() {
        let start = Instant::now();
        // A fault in the builder must not leave the desk waiting for ever.
        let house = std::panic::catch_unwind(|| unless(stop, || shown_at(&job.0, job.1)));
        let house = house.unwrap_or_else(|_| Some(failed(&job.0)));
        let ms = start.elapsed().as_millis() as u32;
        if out.send(house.map(|h| (h, ms))).is_err() {
            return;
        }
    }
}

impl Builder {
    /// The house of this drawing, or None while it is being resolved.
    pub fn get(&mut self, drawing: &[Layout]) -> Option<Arc<Shown>> {
        self.on(house::plot_id(), drawing)
    }

    fn on(&mut self, home: Option<&'static str>, drawing: &[Layout]) -> Option<Arc<Shown>> {
        if self.home != home {
            // The house was bought or sold.
            self.home = home;
            self.kept.clear();
            self.next = None;
        }
        while let Some(answer) = self.thread.as_ref().and_then(|t| t.1.try_recv().ok()) {
            self.keep(answer);
        }
        if let Some(i) = self.kept.iter().position(|(d, _)| d == drawing) {
            let found = self.kept.remove(i);
            let house = found.1.clone();
            self.kept.push(found);
            return Some(house);
        }
        let own = |job: &Job| job.0 == drawing && job.1 == home;
        if self.now.as_ref().is_some_and(own) {
            self.others = 0;
            return None;
        }
        if self.next.as_deref() != Some(drawing) {
            self.next = Some(drawing.to_vec());
        }
        if self.now.is_none() {
            self.start();
        } else {
            self.others += 1;
            if self.others > FORGOTTEN {
                self.stop.store(true, Ordering::Relaxed);
            }
        }
        None
    }

    fn keep(&mut self, answer: Answer) {
        let job = self.now.take();
        if let (Some((drawing, home)), Some((house, ms))) = (job, answer)
            && home == self.home
        {
            tracing::info!(
                "architect: house of {} floors resolved in {ms} ms, {} objects, {} missing{}",
                drawing.len(),
                house.objects,
                house.missing.len(),
                house
                    .refused
                    .as_ref()
                    .map_or(String::new(), |r| format!(", refused: {}", r.why))
            );
            if self.next.as_ref() == Some(&drawing) {
                self.next = None;
            }
            if self.kept.len() == KEPT {
                self.kept.remove(0);
            }
            self.kept.push((drawing, Arc::new(house)));
        }
        self.start();
    }

    /// Has the next drawing resolved, if there is one.
    fn start(&mut self) {
        let Some(drawing) = self.next.take() else {
            return;
        };
        if self.thread.is_none() {
            let (jobs, work_on) = mpsc::channel();
            let (out, answers) = mpsc::channel();
            let stop = self.stop.clone();
            let spawned = std::thread::Builder::new()
                .name("architect desk".into())
                .spawn(move || work(&work_on, &out, &stop));
            if let Err(e) = spawned {
                tracing::warn!("architect: no thread for the model: {e}");
                return;
            }
            self.thread = Some((jobs, answers));
        }
        // Nothing else is in work, so this stops no other house.
        self.stop.store(false, Ordering::Relaxed);
        let job = (drawing, self.home);
        let sent = self
            .thread
            .as_ref()
            .is_some_and(|t| t.0.send(job.clone()).is_ok());
        if sent {
            #[cfg(test)]
            {
                self.jobs += 1;
            }
            (self.now, self.others) = (Some(job), 0);
        } else {
            // The thread is gone. Start another one at the next tick.
            self.thread = None;
        }
    }

    /// Wait for the answer, for a test without ticks.
    #[cfg(test)]
    pub fn wait(&mut self, drawing: &[Layout]) -> Arc<Shown> {
        loop {
            if let Some(house) = self.get(drawing) {
                return house;
            }
            let answer = self.thread.as_ref().unwrap().1.recv().unwrap();
            self.keep(answer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::mansiontrial::shown;
    use super::super::desk::Draft;
    use super::*;

    #[test]
    fn a_drawing_is_resolved_once_and_the_latest_one_wins() {
        let mut b = Builder::default();
        let sizes = |w: u8| vec![Layout::blank(w, 12, Draft::default().current.garage)];
        assert!(b.get(&sizes(14)).is_none());
        for w in [16, 18, 20] {
            assert!(b.get(&sizes(w)).is_none());
            assert_eq!(b.next, Some(sizes(w)));
        }
        let last = b.wait(&sizes(20));
        assert!(last.refused.is_none());
        assert!(Arc::ptr_eq(&b.get(&sizes(20)).unwrap(), &last));
        assert!(b.now.is_none() && b.next.is_none());
        assert_eq!(*last, shown(&sizes(20)));
        for w in 0..KEPT as u8 {
            b.wait(&sizes(22 + w));
        }
        assert_eq!(b.kept.len(), KEPT);
        assert!(b.get(&sizes(20)).is_none());
        // A drawing which is asked for again is resolved again.
        assert_eq!(*b.wait(&sizes(20)), *last);
        // So is every one after a purchase.
        assert!(b.on(None, &sizes(20)).is_some());
        assert!(b.on(Some("westkey"), &sizes(20)).is_none());
        let answer = b.thread.as_ref().unwrap().1.recv().unwrap();
        b.keep(answer);
        let there = b.on(Some("westkey"), &sizes(20)).unwrap();
        assert_eq!(*there, shown_at(&sizes(20), Some("westkey")));
        assert_ne!(*there, *last);
    }

    /// Work stops only for a drawing which nobody has asked for lately, and
    /// never for one of two which the desk needs at the same time.
    #[test]
    fn a_forgotten_drawing_makes_way_and_a_needed_one_does_not() {
        let mut b = Builder::default();
        let floor = Layout::blank(24, 28, Draft::default().current.garage);
        let up = |n: usize| -> Vec<_> {
            let floor = |level| Layout {
                upstairs: level > 0,
                ..floor.clone()
            };
            (0..n).map(floor).collect()
        };
        let (large, small) = (up(5), up(2));
        assert!(b.get(&large).is_none());
        for _ in 0..FORGOTTEN * 3 {
            let _ = (b.get(&small), b.get(&large));
            assert!(!b.stop.load(Ordering::Relaxed));
        }
        let own = b.wait(&large);
        assert_eq!(*own, shown(&large));
        assert_eq!(*b.wait(&small), shown(&small));

        let other = up(4);
        assert!(b.get(&other).is_none());
        let jobs = b.jobs;
        for _ in 0..FORGOTTEN {
            assert!(b.get(&up(3)).is_none());
            assert!(!b.stop.load(Ordering::Relaxed));
        }
        assert!(b.get(&up(3)).is_none());
        assert!(b.stop.load(Ordering::Relaxed));
        assert_eq!(*b.wait(&up(3)), shown(&up(3)));
        assert_eq!(b.jobs, jobs + 1);
        assert!(b.kept.iter().all(|(d, _)| *d != other));
        assert_eq!(*b.wait(&other), shown(&other));
    }
}
