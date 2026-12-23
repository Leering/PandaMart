//! A house whose floors are models, its tries at each point where the title can
//! refuse one, and its way back to single parts after the last.
use super::super::mansiontrial::{generated, models::Fail};
use super::super::onemodel::mesh::Storey;
use super::super::Extra;
use super::*;
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Fault {
    /// The materials never load.
    Materials,
    /// The files of the second floor cannot be written.
    Write,
    /// The title has too few free places for both files.
    Room,
    /// The title says no to a file.
    Load,
    /// It never says yes.
    Silent,
    /// The file for a crash cannot be written before the objects are made.
    Guard,
    /// The object of a floor does not come.
    Stand,
    /// It comes, and nothing of it stops anything.
    Carry,
    /// The game crashed twice, and the player has not asked for a house yet.
    Crashed,
    /// No fault. From the third model on it takes the title 40 passes.
    Slow,
}

/// Its models have the keys 1, 2, 3 and so on. Every house has two floors, so
/// those of a second floor are even.
#[derive(Default)]
pub(super) struct Fake {
    fault: Option<Fault>,
    /// After so many tries that failed there is no fault any more.
    heals: Option<u32>,
    failed: Mutex<u32>,
    /// Models whose object did not do what it should.
    spoiled: Mutex<Vec<u64>>,
    written: Mutex<Vec<usize>>,
    /// The corners of these floors.
    corners: Mutex<Vec<usize>>,
    asked: Mutex<u32>,
    /// What takes `SLOW` passes, which are counted here.
    slow: Option<Fault>,
    passes: Mutex<u32>,
    /// A save loads, and the title has none of the materials.
    loads: Mutex<bool>,
    /// What it heard once a pass, without what it had heard before.
    heard: Mutex<Vec<(Option<bool>, bool)>>,
}

const SLOW: u32 = 20;

impl Fake {
    /// Whether this is what takes long, and is not over yet.
    fn slow(&self, what: Fault) -> bool {
        self.slow == Some(what) && *self.passes.lock().unwrap() < SLOW
    }

    /// Whether this goes wrong now.
    fn has(&self, what: Fault) -> bool {
        self.fault == Some(what) && self.heals.is_none_or(|n| *self.failed.lock().unwrap() < n)
    }

    fn no<T>(&self, why: &str) -> Result<T, Fail> {
        *self.failed.lock().unwrap() += 1;
        Err(why.into())
    }
}

impl Title for Fake {
    fn ready(&self) -> Result<bool, Fail> {
        Ok(!self.has(Fault::Materials) && !self.slow(Fault::Materials) && !*self.loads.lock().unwrap())
    }

    fn write(&self, floor: &Storey) -> Result<u64, Fail> {
        assert!(!floor.meshes.is_empty() && !floor.obstacles.is_empty());
        if self.has(Fault::Crashed) {
            return Err(Fail::Crashed);
        }
        let mut all = self.written.lock().unwrap();
        if floor.floor == 1 && self.has(Fault::Write) {
            return self.no("the disk is full");
        }
        all.push(floor.floor);
        let corners = floor.meshes.iter().map(|m| m.1.vertices.len()).sum();
        self.corners.lock().unwrap().push(corners);
        Ok(all.len() as u64)
    }

    fn room(&self, models: &[u64]) -> Result<(), Fail> {
        assert_eq!(models.len(), 2);
        // A place never comes free again.
        if self.fault == Some(Fault::Room) { Err(Fail::Always("too few free places".into())) } else { Ok(()) }
    }

    fn known(&self, model: u64) -> Result<bool, Fail> {
        assert_ne!(self.fault, Some(Fault::Room), "nobody asks a title without room");
        if self.slow(Fault::Load) {
            return Ok(false);
        }
        match self.fault {
            _ if model % 2 == 0 && self.has(Fault::Load) => self.no("the store is full"),
            _ if model % 2 == 0 && self.has(Fault::Silent) => Ok(false),
            Some(Fault::Slow) if model == 3 => {
                let mut asked = self.asked.lock().unwrap();
                *asked += 1;
                Ok(*asked > 40)
            }
            _ => Ok(true),
        }
    }

    fn dare(&self) {
        if self.fault == Some(Fault::Crashed) {
            *self.failed.lock().unwrap() += 1;
        }
    }

    fn spoiled(&self, model: u64) {
        // Both floors of a house can be the reason.
        if model % 2 == 0 {
            *self.failed.lock().unwrap() += 1;
        }
        self.spoiled.lock().unwrap().push(model);
    }

    fn pass(&self, floors: Option<bool>, loaded: bool, _: u64) -> Result<(), Fail> {
        if floors.is_some() && self.has(Fault::Guard) {
            return self.no("the disk is full");
        }
        let mut heard = self.heard.lock().unwrap();
        if heard.last() != Some(&(floors, loaded)) {
            heard.push((floors, loaded));
        }
        Ok(())
    }
}

/// The builder of the mod on a plot, in a title where everything else works.
struct Site {
    own: Own,
    title: Arc<Fake>,
    now: u64,
    /// What the player reads in the phone.
    told: Vec<String>,
    /// The save in play. None while one loads.
    save: Option<u64>,
    /// How long no pass comes, once half of the slow ones are over.
    rest: u64,
    /// How often a house was planned, asked for, and taken away.
    done: [u32; 3],
    /// Where the rays look for a floor.
    looked: Vec<Point>,
    /// The object of the second floor is gone.
    lost: bool,
}

impl Site {
    fn new(fault: Option<Fault>) -> (Self, Arc<Fake>) {
        let title = Arc::new(Fake { fault, ..Fake::default() });
        (Self::with(title.clone()), title)
    }

    fn with(title: Arc<Fake>) -> Self {
        let own = Own { title: Some(Some(title.clone())), ..Own::default() };
        Self { own, title, now: 1_000, told: Vec::new(), save: Some(1), rest: 0, done: [0; 3], looked: Vec::new(), lost: false }
    }

    /// The objects which stand by now.
    fn props(&self) -> Vec<Prop> {
        let second = |p: &Extra| p.model < MODELS && p.model % 2 == 0;
        let gone = |p: &Extra| second(p) && (self.lost || self.title.has(Fault::Stand) || self.title.slow(Fault::Stand));
        self.own.trial.standing(self.now, gone)
    }

    /// Whether the house that is there or on its way has models.
    fn models(&self) -> bool {
        self.own.tries.over.is_none()
    }

    fn floors(&self) -> usize {
        self.props().iter().filter(|p| p.model < MODELS).count()
    }

    /// One pass of the maker: a ray meets the floor it goes through.
    fn pass(&mut self) {
        let props = self.props();
        let looked = std::cell::RefCell::new(&mut self.looked);
        let strike = |[from, to]: [Point; 2]| {
            let middle: Point = std::array::from_fn(|i| (from[i] + to[i]) * 0.5);
            looked.borrow_mut().push(middle);
            // The middle of a storey lies up to 3 m over its floor.
            let own = props.iter().filter(|p| p.model < MODELS && p.at[2] < middle[2] + 3.).last()?;
            let falls = self.title.has(Fault::Carry) || self.title.slow(Fault::Carry);
            (!falls).then_some((own.entity, middle))
        };
        self.own.trial.look_at_floors(&props, self.now, strike);
        self.own.trial.inspect_whole(&props, self.now);
        self.now += 100;
        // The slow passes begin with the first one which waits for them.
        let begun = match self.title.slow {
            None => false,
            Some(Fault::Materials) => true,
            Some(Fault::Load) => matches!(&self.own.job, Some(Job { step: Step::Load(..), .. })),
            Some(_) => self.done[1] > 0,
        };
        if begun {
            let mut passes = self.title.passes.lock().unwrap();
            *passes += 1;
            if *passes == SLOW / 2 {
                self.now += self.rest;
            }
        }
    }
}

impl World for Site {
    type Slip = ();

    fn begin(&mut self, asked: bool) {
        self.own.begin(asked);
    }

    fn plan(&mut self, what: &What, tight: bool) -> Option<Result<Arc<Design>, String>> {
        let new = self.own.job.is_none();
        let answer = self.own.plan(what, tight, || Some(EMPTY_STREET));
        self.done[0] += u32::from(new && (answer.is_some() || self.own.job.is_some()));
        answer
    }

    fn raise(&mut self, design: &Arc<Design>, preview: bool) -> Raise {
        self.done[1] += 1;
        assert!(self.own.ready.as_ref().is_some_and(|r| Arc::ptr_eq(&r.0, design)));
        self.own.raise(design, Some(EMPTY_STREET), !preview, self.now)
    }

    fn work(&mut self) -> Work {
        self.own.work(&self.props(), self.now)
    }

    fn remove(&mut self) {
        self.done[2] += 1;
        self.own.trial.leave();
    }

    fn blocked(&mut self, _: &Design) -> bool {
        false
    }

    fn cash(&mut self) -> i64 {
        0
    }

    fn slip(&mut self, _: &str, _: u32) -> Option<()> {
        None
    }

    fn charge(&mut self, (): ()) -> Result<u64, String> {
        unreachable!("nothing is bought here")
    }

    fn refund(&mut self, _: u32) -> Result<u64, String> {
        unreachable!("nothing is bought here")
    }

    fn moved(&mut self, _: u64) -> Option<(i64, String)> {
        None
    }

    fn part(&mut self, _: u64) -> i64 {
        0
    }

    fn due(&mut self, _: Option<Due>) {}

    fn owed(&mut self) -> Option<Due> {
        None
    }

    fn news(&mut self) -> Option<String> {
        None
    }

    fn record(&mut self, _: &Arc<Design>, _: Option<&Arc<Deed>>) -> bool {
        false
    }

    fn arrive(&mut self, _: &Design) {}

    fn tell(&mut self, text: String) {
        self.told.push(text);
    }
}

/// The models of the title are hashes, far over this.
const MODELS: u64 = 100;

/// Drawings of two floors with a garage, for the first plot.
fn drawings() -> (&'static Plot, impl Iterator<Item = Arc<Lines>>) {
    let plot = &PLOTS[0];
    let two = |l: &(u64, Vec<super::super::mansionplan::edit::Layout>)| {
        let fine = l.1.len() == 2 && !l.1[0].plan().unwrap().garage.bays.is_empty();
        fine && ready(plot, &l.1, None, EMPTY_STREET, false).is_ok()
    };
    let lines = |l: (u64, Vec<_>)| Arc::new(architect::lines_of(&l.1));
    (plot, generated().into_iter().filter(two).map(lines))
}

fn drawing() -> (&'static Plot, Arc<Lines>) {
    let (plot, mut all) = drawings();
    (plot, all.next().unwrap())
}

/// The player asks for a preview, and so much time goes by. They read nothing
/// but how far it is.
fn preview(site: &mut Site, plot: &'static Plot, lines: &Arc<Lines>, seconds: u64) {
    visit(site, plot, lines, None, 100, seconds, |_| {});
    assert!(site.told.is_empty(), "{:?}", site.told);
}

/// They stand beside the plot for so many seconds and hold the button once.
/// With a deed the house is theirs. `each` sees every pass.
fn visit(
    site: &mut Site,
    plot: &'static Plot,
    lines: &Arc<Lines>,
    deed: Option<&Arc<Deed>>,
    press: u64,
    seconds: u64,
    mut each: impl FnMut(&mut Site),
) {
    let start = site.now;
    while site.now < start + seconds * 1_000 {
        // Beside the house and near it, or 30 m before the door of an owned one.
        let [x, y, z] = plot.middle();
        let at = deed.map_or([x + 40., y, z], |d| {
            let way = [0, 1].map(|i| d.arrive[i] - d.door[i]);
            let far = 30. / way[0].hypot(way[1]);
            [d.door[0] + way[0] * far, d.door[1] + way[1] * far, d.door[2]]
        });
        let seen = Seen {
            now: site.now,
            save: site.save,
            at,
            on_foot: true,
            mission: false,
            scene: false,
            wanted: false,
            villa: false,
            drawing: Some(lines.clone()),
            deed: deed.cloned(),
            unread: false,
            plot: Some((plot.id, plot.middle())),
            pressed: site.now == start + press,
            phone: false,
        };
        site.own.prepare(true, site.save.is_some(), site.now);
        let mut home = std::mem::take(&mut site.own.home);
        home.step(&seen, site);
        site.own.home = home;
        site.own.watch(site.save.is_some(), &site.props(), site.now);
        // The plan has a thread of its own, and no time goes by here for it.
        while matches!(&site.own.job, Some(Job { step: Step::Plan(t), .. }) if !t.is_finished()) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        site.pass();
        each(site);
    }
}

/// Three tries with models, and only then the single parts.
#[test]
fn a_floor_which_the_title_always_refuses_brings_back_the_single_parts() {
    let (plot, lines) = drawing();
    // Without a title every house is of single parts.
    let (mut site, _) = Site::new(None);
    site.own.title = Some(None);
    preview(&mut site, plot, &lines, 5);
    let places = |site: &Site| site.props().iter().map(|p| (p.model, p.at, p.heading)).collect::<Vec<_>>();
    let single = places(&site);
    assert_eq!(site.done, [1, 1, 0]);
    site.own.trial.leave();
    // In this order: planned, asked for, taken away. The seconds are three times
    // the longest wait of each point, the 20 s of both pauses, and a few more.
    // The third wait for the materials is part of the second pause.
    let cases = [
        (Fault::Materials, 0, [1, 1, 0], 40),
        (Fault::Write, 3, [4, 1, 0], 25),
        (Fault::Room, 1, [2, 1, 0], 5),
        (Fault::Load, 3, [4, 1, 0], 25),
        (Fault::Silent, 3, [4, 1, 0], 160),
        (Fault::Guard, 3, [4, 4, 0], 25),
        (Fault::Stand, 3, [4, 4, 3], 50),
        (Fault::Carry, 3, [4, 4, 3], 35),
    ];
    for (fault, houses, done, seconds) in cases {
        let (mut site, title) = Site::new(Some(fault));
        preview(&mut site, plot, &lines, seconds);
        let props = site.props();
        println!("{fault:?}: {} objects, wrote {:?}", props.len(), title.written.lock().unwrap());
        assert_eq!(site.done, done, "{fault:?}");
        assert_eq!(title.written.lock().unwrap().iter().filter(|f| **f == 0).count(), houses, "{fault:?}");
        assert!(props.iter().all(|p| p.model >= MODELS), "{fault:?}: a model is left");
        assert!(places(&site) == single && single.len() <= 240, "{fault:?}: {} and {}", props.len(), single.len());
        let spoiled = title.spoiled.lock().unwrap().clone();
        match fault {
            Fault::Stand => assert_eq!(spoiled, [2, 4, 6]),
            Fault::Carry => assert_eq!(spoiled, [1, 2, 3, 4, 5, 6]),
            // The files themselves hear of the others.
            _ => assert!(spoiled.is_empty(), "{fault:?}"),
        }
        site.own.trial.leave();
    }
}

/// Whatever goes wrong once or twice, the house stands of models then.
#[test]
fn a_fault_that_goes_away_costs_a_few_seconds() {
    let (plot, lines) = drawing();
    let (design, _) = planned(&What::Preview(plot.id, lines.clone()), EMPTY_STREET, &Of::Parts).unwrap();
    let faults = [Fault::Write, Fault::Load, Fault::Guard, Fault::Stand, Fault::Carry];
    for (fault, heals) in faults.iter().flat_map(|f| [(*f, 1), (*f, 2)]) {
        for deed in [None, Some(&design.deed)] {
            let title = Arc::new(Fake { fault: Some(fault), heals: Some(heals), ..Fake::default() });
            let mut site = Site::with(title.clone());
            let start = site.now;
            let mut last = 0;
            visit(&mut site, plot, &lines, deed, 100, 60, |site| {
                if site.floors() < 2 || !site.own.home.stands() {
                    last = site.now;
                }
            });
            let what = format!("{fault:?} {heals} times, owned: {}", deed.is_some());
            assert_eq!((site.floors(), site.models(), site.own.tries.failed), (2, true, heals as usize), "{what}");
            // 5 s after the first try and 15 s after the second, and up to 8 s
            // for each of them.
            let took = (last - start) / 1_000;
            println!("{what}: {took} s");
            let pauses = if heals == 1 { 5 } else { 20 };
            assert!((pauses..=pauses + 8 * u64::from(heals) + 3).contains(&took), "{what}: {took} s");
            assert!(site.told.is_empty(), "{what}: {:?}", site.told);
            site.own.trial.leave();
        }
    }
}

/// The title can lose an object at any time. The builder asks for it again, and
/// the house waits for that as long as for the first one.
#[test]
fn a_floor_that_is_lost_later_comes_back_or_costs_a_try() {
    let (plot, lines) = drawing();
    let (design, _) = planned(&What::Preview(plot.id, lines.clone()), EMPTY_STREET, &Of::Parts).unwrap();
    for (gone, tries) in [(5_000, 0), (9_000, 1)] {
        let (mut site, title) = Site::new(None);
        let stay = |site: &mut Site, seconds, lost: std::ops::Range<u64>| {
            let start = site.now;
            visit(site, plot, &lines, Some(&design.deed), 1_000_000, seconds, |site| {
                // Only the first model of this floor.
                site.lost = lost.contains(&(site.now - start)) && site.title.spoiled.lock().unwrap().is_empty();
            });
        };
        stay(&mut site, 60, 0..0);
        assert!(site.own.home.stands() && site.floors() == 2);
        let rays = site.looked.len();
        stay(&mut site, 20, 1_000..1_000 + gone);
        assert!(site.own.home.stands() && site.models());
        assert_eq!((site.done, site.own.tries.failed), ([1 + tries as u32, 1 + tries as u32, tries as u32], tries));
        assert_eq!(*title.spoiled.lock().unwrap(), [2][..tries]);
        // A new object has to carry like the first.
        assert!(site.looked.len() > rays);
        let heard = title.heard.lock().unwrap().clone();
        let floors: Vec<_> = heard.iter().map(|h| h.0).collect();
        let once = [None, Some(false), Some(true), Some(false)];
        assert_eq!(floors[..4], once, "{floors:?}");
        assert_eq!(floors.last(), Some(&Some(true)), "{floors:?}");
        assert!(site.told.is_empty(), "{:?}", site.told);
        site.own.trial.leave();
    }
}

/// Nothing is built by itself then, not even of single parts. A hold of the
/// button counts for every house of the session.
#[test]
fn after_two_crashes_the_button_builds_the_house() {
    let (plot, lines) = drawing();
    let (design, _) = planned(&What::Preview(plot.id, lines.clone()), EMPTY_STREET, &Of::Parts).unwrap();
    let crashed = || Fake { fault: Some(Fault::Crashed), heals: Some(1), ..Fake::default() };
    let mut site = Site::with(Arc::new(crashed()));
    let start = site.now;
    visit(&mut site, plot, &lines, Some(&design.deed), 40_000, 60, |site| {
        if site.now <= start + 40_000 {
            assert!(site.done[1] == 0 && site.own.home.idle() || site.now < start + 5_000);
        }
    });
    assert_eq!(site.told, [state::CLOSED, "Building your home."]);
    assert_eq!((site.done, site.floors(), site.own.tries.failed), ([2, 1, 0], 2, 0));
    site.save = Some(2);
    visit(&mut site, plot, &lines, Some(&design.deed), 1_000_000, 10, |_| {});
    assert!(site.own.home.stands() && site.floors() == 2);
    site.own.trial.leave();
    // A preview is there because the player asked for it.
    let mut site = Site::with(Arc::new(crashed()));
    preview(&mut site, plot, &lines, 10);
    assert_eq!((site.done, site.floors()), ([1, 1, 0], 2));
    site.own.trial.leave();
}

/// The title may refuse the floors for what is built in.
#[test]
fn the_third_try_leaves_the_built_ins_out() {
    let (plot, lines) = drawing();
    for fault in [Fault::Load, Fault::Stand, Fault::Carry] {
        let title = Arc::new(Fake { fault: Some(fault), heals: Some(2), ..Fake::default() });
        let mut site = Site::with(title.clone());
        preview(&mut site, plot, &lines, 50);
        assert_eq!((site.floors(), site.models(), site.own.tries.failed), (2, true, 2), "{fault:?}");
        let corners = title.corners.lock().unwrap().clone();
        let [a, b, c, d, e, f] = corners[..] else { panic!("{fault:?}: {corners:?}") };
        assert_eq!([a, b], [c, d], "{fault:?}");
        assert!(e < a && f < b, "{fault:?}: {corners:?}");
        site.own.trial.leave();
    }
}

/// The player leaves and comes back, which another save is as well.
#[test]
fn every_visit_begins_with_new_tries() {
    let (plot, lines) = drawing();
    let (design, _) = planned(&What::Preview(plot.id, lines.clone()), EMPTY_STREET, &Of::Parts).unwrap();
    let title = Arc::new(Fake { fault: Some(Fault::Load), heals: Some(3), ..Fake::default() });
    let mut site = Site::with(title);
    let stay = |site: &mut Site, seconds| visit(site, plot, &lines, Some(&design.deed), 1_000_000, seconds, |_| {});
    stay(&mut site, 30);
    // It stands, of single parts, for as long as the player is here.
    assert!(site.own.home.stands() && !site.models() && site.floors() == 0);
    site.save = Some(2);
    stay(&mut site, 5);
    assert!(site.own.home.stands() && site.models() && site.floors() == 2);
    assert!(site.told.is_empty(), "{:?}", site.told);
    site.own.trial.leave();
}

/// The longest waits are 10 s for the materials, 45 s for a file, 8 s for the
/// objects and 3 s for the rays. Here each takes 2 s of passes, and in the
/// middle of them no pass comes for longer than that.
#[test]
fn a_break_in_the_middle_of_a_wait_is_no_fault_of_the_models() {
    let (plot, lines) = drawing();
    for (slow, rest) in [(Fault::Materials, 30), (Fault::Load, 60), (Fault::Stand, 30), (Fault::Carry, 30)] {
        let title = Arc::new(Fake { slow: Some(slow), ..Fake::default() });
        let mut site = Site::with(title.clone());
        site.rest = rest * 1_000;
        preview(&mut site, plot, &lines, rest + 20);
        assert!(*title.passes.lock().unwrap() >= SLOW, "{slow:?}: the break never came");
        assert_eq!((site.done, site.floors(), site.own.tries.failed), ([1, 1, 0], 2, 0), "{slow:?}");
        site.own.trial.leave();
    }
}

/// The title has no materials while it loads a save. That takes longer than
/// anybody waits for them.
#[test]
fn a_load_does_not_count_as_waiting_for_the_materials() {
    let (plot, lines) = drawing();
    let (design, _) = planned(&What::Preview(plot.id, lines.clone()), EMPTY_STREET, &Of::Parts).unwrap();
    let (mut site, title) = Site::new(None);
    let end = site.now + 60_000;
    // The button is never held. The load begins after 20 s and takes 25 s.
    visit(&mut site, plot, &lines, Some(&design.deed), 1_000_000, 60, |site| {
        let loads = (end - 40_000..end - 15_000).contains(&site.now);
        site.save = if loads { None } else { Some(1 + u64::from(site.now >= end - 15_000)) };
        *title.loads.lock().unwrap() = loads;
    });
    assert_eq!((site.done, site.floors(), site.own.tries.failed), ([2, 2, 1], 2, 0));
    site.own.trial.leave();
}

/// What the file for a crash goes by: whether all floors stand, and whether a
/// save is in play.
#[test]
fn the_guard_hears_of_the_floors_and_of_a_load() {
    let (plot, lines) = drawing();
    let title = Arc::new(Fake { slow: Some(Fault::Stand), ..Fake::default() });
    let mut site = Site::with(title.clone());
    preview(&mut site, plot, &lines, 20);
    let heard = |title: &Fake| std::mem::take(&mut *title.heard.lock().unwrap());
    // From before the objects are made until all of them stand, and on.
    assert_eq!(heard(&title), [(None, true), (Some(false), true), (Some(true), true)]);
    assert!(site.own.trial.floors_stand(&site.props(), site.now) == Some(true));
    // Another save. The house goes with the old one and nobody asks for it.
    site.save = None;
    preview(&mut site, plot, &lines, 5);
    site.save = Some(2);
    site.own.watch(true, &site.props(), site.now);
    assert_eq!(heard(&title), [(None, false), (None, true)]);
    // A house of single parts has no floors to speak of.
    let (mut site, title) = Site::new(Some(Fault::Load));
    preview(&mut site, plot, &lines, 25);
    assert!(!site.models() && !site.props().is_empty());
    assert_eq!(heard(&title), [(None, true)]);
    site.own.trial.leave();
}

#[test]
fn floors_which_stand_and_carry_take_the_place_of_the_shell() {
    let (plot, lines) = drawing();
    let (mut site, title) = Site::new(None);
    preview(&mut site, plot, &lines, 60);
    let props = site.props();
    let floors: Vec<_> = props.iter().take_while(|p| p.model < MODELS).collect();
    println!("{} objects with {} floors, {:?}", props.len(), floors.len(), title.written.lock().unwrap());
    assert_eq!((site.done, floors.len()), ([1, 1, 0], 2));
    assert!(site.models() && props[2..].iter().all(|p| p.model >= MODELS));
    assert!(props.len() < 120, "{}", props.len());
    // The rays go down onto both floors, 0 and 4 m over the door, in the house.
    let what = What::Preview(plot.id, lines);
    let (design, _) = planned(&what, EMPTY_STREET, &Of::Parts).unwrap();
    let door = design.deed.door[2];
    let onto = [0., 4.].map(|high| site.looked.iter().filter(|p| (p[2] - door - high).abs() < 0.05).count());
    println!("{onto:?} rays of {}", site.looked.len());
    assert!(onto[0] > 0 && onto[1] > 0 && onto[0] + onto[1] == site.looked.len());
    assert!(site.looked.iter().all(|&p| design.holds(p, 0.)));
    site.own.trial.leave();
}

#[test]
fn an_owned_house_stands_until_the_title_has_the_models_of_the_new_one() {
    let (plot, mut all) = drawings();
    let (old, new) = (all.next().unwrap(), all.next().unwrap());
    let (design, _) = planned(&What::Preview(plot.id, old), EMPTY_STREET, &Of::Parts).unwrap();
    let (mut site, _) = Site::new(Some(Fault::Slow));
    let places = |site: &Site| site.props().iter().map(|p| (p.model, p.at)).collect::<Vec<_>>();
    // It stands as soon as the player comes near. The button is held at 10 s.
    let (mut before, mut waited, mut others) = (Vec::new(), 0, Vec::new());
    visit(&mut site, plot, &new, Some(&design.deed), 10_000, 30, |site| {
        let now = places(site);
        if site.now <= 11_000 {
            before = now;
        } else if now == before {
            waited += 1;
        } else if others.last() != Some(&now) {
            others.push(now);
        }
    });
    let floors = |all: &[(u64, Point)]| all.iter().filter(|p| p.0 < MODELS).map(|p| p.0).collect::<Vec<_>>();
    println!("{waited} passes, {} objects, then {:?}", before.len(), others.iter().map(Vec::len).collect::<Vec<_>>());
    assert_eq!(floors(&before), [1, 2]);
    // 4 s, a tenth of a second each, then the new one alone.
    assert!((40..45).contains(&waited), "{waited}");
    assert_eq!(floors(others.last().unwrap()), [3, 4]);
    assert!(others.iter().all(|o| o.is_empty() || floors(o) == [3, 4]));
    assert_eq!((site.done, site.own.tries.failed), ([2, 2, 1], 0));
    site.own.trial.leave();
}
