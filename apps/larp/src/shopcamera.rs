//! Whether the mod's camera is the one the title draws.
//!
//! RENDER_SCRIPT_CAMS is one switch for all scripts. A script of the title that
//! ends a scene of its own turns the mod's camera off too, and the mod hears
//! nothing of it. In the test run 20261222-225029-969 ten pictures came from the
//! player's camera while the log named the mod's.

use crate::modaddr::vise;
use super::{Addr, RENDER_SCRIPT_CAMS, Rooms, SET_CAM_ACTIVE, call, cam_point, dist, switch, unplace};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// IS_CAM_RENDERING (cam) -> bool.
const IS_CAM_RENDERING: Addr = vise::CAMERA::IS_CAM_RENDERING;
/// IS_GAMEPLAY_CAM_RENDERING () -> bool.
const IS_GAMEPLAY_CAM_RENDERING: Addr = vise::CAMERA::IS_GAMEPLAY_CAM_RENDERING;
/// GET_FINAL_RENDERED_CAM_COORD () -> place: where the last frame was drawn from.
const DRAWN_FROM: Addr = vise::CAMERA::GET_FINAL_RENDERED_CAM_COORD;
/// _IS_CUTSCENE_PLAYING () -> bool.
const CUTSCENE: Addr = vise::ANIMSCENE::_IS_CUTSCENE_PLAYING;

/// The camera of the last frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    Ours,
    /// The one behind the player.
    Player,
    /// One of a scene of the title.
    Scene,
}

/// None if the title cannot be asked.
///
/// # Safety
/// As `call`.
unsafe fn shown(image: usize, cam: i32) -> Option<Shown> {
    if image + IS_CAM_RENDERING == 0 || image + IS_GAMEPLAY_CAM_RENDERING == 0 {
        return None;
    }
    // SAFETY: by contract. Both only read.
    let yes = |f: Addr, args: &[u64]| unsafe { call(image + f, args) }[0] & 0xff != 0;
    Some(if cam != 0 && yes(IS_CAM_RENDERING, &[cam as u32 as u64]) {
        Shown::Ours
    } else if yes(IS_GAMEPLAY_CAM_RENDERING, &[]) {
        Shown::Player
    } else {
        Shown::Scene
    })
}

/// # Safety
/// As `call`.
unsafe fn cutscene(image: usize) -> bool {
    // SAFETY: by contract. It only reads.
    image + CUTSCENE != 0 && unsafe { call(image + CUTSCENE, &[]) }[0] & 0xff != 0
}

/// Whether the switch is off and no scene of the title needs it so.
fn lost(shown: Option<Shown>, cutscene: bool) -> bool {
    shown == Some(Shown::Player) && !cutscene
}

/// # Safety
/// As `call`, on the maker thread.
unsafe fn on(image: usize, cam: i32) {
    // SAFETY: by contract.
    unsafe {
        call(image + SET_CAM_ACTIVE, &[cam as u32 as u64, 1]);
        call(image + RENDER_SCRIPT_CAMS, &[1, 0, 0, 1, 0, 0]);
    }
}

/// Turns the switch on again for the next view, if the title turned it off after
/// the last one.
///
/// # Safety
/// As `call`, on the maker thread.
pub(super) unsafe fn back(image: usize, s: &Rooms) {
    // SAFETY: by contract.
    unsafe {
        if s.cam_on && s.cam != 0 && lost(shown(image, s.cam), cutscene(image)) {
            on(image, s.cam);
            tracing::info!("camera: lost since the last view, switched on again");
        }
    }
}

/// Turns the switch off. While the title shows a scene of its own this would end
/// the scene too, so `keep` does it afterwards.
///
/// # Safety
/// As `call`, on the maker thread.
pub(super) unsafe fn off(image: usize, s: &mut Rooms) {
    // SAFETY: by contract.
    unsafe {
        s.keeper.off = shown(image, s.cam) == Some(Shown::Scene);
        if !s.keeper.off {
            call(image + RENDER_SCRIPT_CAMS, &[0, 0, 0, 1, 0, 0]);
        }
    }
}

/// The script that made the mod's camera has ended, as it does in a load of a save. The
/// title drops a script's cameras with it, so the number is forgotten and the next
/// view makes a new camera. Nothing is destroyed or turned off: what is drawn now
/// belongs to the title. In step g of the guard, run 20261223-064209-262, the old
/// number was used again, and the picture came from a camera of the title at the
/// place where the player had come into the loaded save.
pub(super) fn gone(cam: &mut i32, on: &mut bool, keeper: &mut Keeper) {
    if *cam != 0 {
        tracing::info!("camera: script camera {cam} is gone with its script");
    }
    (*cam, *on, *keeper) = (0, false, Keeper::default());
}

/// Brings the mod's camera back when a scene of the title is over.
#[derive(Default)]
pub(super) struct Keeper {
    /// The switch is still to be turned off.
    off: bool,
    /// Since when the player's camera has been drawn instead of the mod's.
    free: Option<u64>,
    /// When the mod's camera last came back, and how long to wait after that.
    back: u64,
    wait: u64,
    /// Whether the title showed an objective while the mod's camera was drawn.
    objective: bool,
}

#[derive(Debug, PartialEq)]
enum Turn {
    Leave,
    On,
    Off,
}

impl Keeper {
    /// The player's camera must be drawn for so many milliseconds before a scene
    /// counts as over.
    const FREE: u64 = 500;
    /// The first and the longest wait if the title takes the camera again and again.
    const WAITS: [u64; 2] = [1000, 8000];
    /// So long after it came back, the next loss counts as a first one.
    const KEPT: u64 = 5000;

    /// The camera is wanted now, so it must not be turned off later.
    pub(super) fn wanted(&mut self) {
        self.off = false;
    }

    fn turn(&mut self, now: u64, shown: Shown, wanted: bool, cutscene: bool, objective: bool) -> Turn {
        if self.off {
            if shown == Shown::Scene {
                return Turn::Leave;
            }
            self.off = false;
            return Turn::Off;
        }
        if !wanted || shown == Shown::Ours {
            self.free = None;
            self.objective = objective;
            if now >= self.back + Self::KEPT {
                self.wait = 0;
            }
            return Turn::Leave;
        }
        // An objective that was not there before belongs to a mission that has begun.
        if !lost(Some(shown), cutscene) || objective && !self.objective {
            self.free = None;
            return Turn::Leave;
        }
        let since = *self.free.get_or_insert(now);
        if now < since + Self::FREE || now < self.back + self.wait {
            return Turn::Leave;
        }
        self.free = None;
        self.back = now;
        self.wait = (self.wait * 2).clamp(Self::WAITS[0], Self::WAITS[1]);
        Turn::On
    }
}

/// Once per pass of the maker thread.
///
/// # Safety
/// As `call`, on the maker thread.
pub(super) unsafe fn keep(image: usize, s: &mut Rooms, now: u64) {
    let wanted = s.cam_on && s.cam != 0;
    if !wanted && !s.keeper.off {
        s.keeper.free = None;
        return;
    }
    // SAFETY: by contract, throughout.
    unsafe {
        let Some(shown) = shown(image, s.cam) else { return };
        let objective = crate::shophud::title_objective_shows(image);
        match s.keeper.turn(now, shown, wanted, cutscene(image), objective) {
            Turn::Leave => {}
            Turn::On => {
                on(image, s.cam);
                tracing::info!("camera: back after the title took it");
            }
            Turn::Off => {
                call(image + RENDER_SCRIPT_CAMS, &[0, 0, 0, 1, 0, 0]);
                tracing::info!("camera: off after a scene of the title");
            }
        }
    }
}

/// A view of a test, from the moment it is set to the next one. The run script
/// asks for the pictures, at times the mod does not know. So the place is compared
/// in every pass of the maker thread.
pub(super) struct Look {
    step: String,
    from: [f32; 3],
    aim: [f32; 3],
    lens: f32,
    /// When it was set, or set again.
    set: u64,
    /// When it was last drawn from its place.
    good: u64,
    /// The last wrong place, and whether that is still so.
    away: Option<[f32; 3]>,
    lost: bool,
    /// Whether the log says that it is drawn.
    said: bool,
    /// Whether it was set again. That is done once.
    again: bool,
    failed: bool,
    /// Pictures written in this time are taken again.
    doubt: Option<[u64; 2]>,
    /// Pictures asked for again, when, and whether they were written since.
    asked: Vec<(String, u64, bool)>,
}

#[derive(Debug, PartialEq)]
enum Act {
    Again,
    True,
    Picture(String),
    Failed,
}

impl Look {
    /// The most a camera may stand beside its place, in metres.
    const NEAR: f32 = 0.1;
    /// A new view has so many milliseconds to be drawn.
    const SHOWS: u64 = 250;
    /// From the request of a picture to its file it takes 110 to 130 ms.
    const SAVED: u64 = 300;

    pub(super) fn new(step: &str, [from, aim]: [[f32; 3]; 2], lens: f32, now: u64) -> Self {
        Self {
            step: step.to_owned(),
            from,
            aim,
            lens,
            set: now,
            good: now,
            away: None,
            lost: false,
            said: false,
            again: false,
            failed: false,
            doubt: None,
            asked: Vec::new(),
        }
    }

    /// `at` is where the last frame was drawn from. `saved` names the pictures
    /// written since a time.
    fn pass(&mut self, now: u64, at: [f32; 3], saved: &dyn Fn(u64) -> Vec<String>) -> Vec<Act> {
        if self.failed {
            return Vec::new();
        }
        if dist(at, self.from) > Self::NEAR {
            self.away = Some(at);
            // Also a picture taken before the view first shows is a wrong one.
            self.lost = true;
            if (!self.said || self.again) && now < self.set + Self::SHOWS {
                return Vec::new();
            }
            if self.again {
                self.failed = true;
                return vec![Act::Failed];
            }
            self.again = true;
            self.set = now;
            return vec![Act::Again];
        }
        let mut acts = Vec::new();
        if std::mem::take(&mut self.lost) {
            self.doubt = Some([self.good, now + Self::SAVED]);
        }
        self.good = now;
        if !std::mem::replace(&mut self.said, true) {
            acts.push(Act::True);
        }
        for (name, t, done) in &mut self.asked {
            *done = *done || saved(*t).contains(name);
        }
        if let Some([since, until]) = self.doubt {
            for name in saved(since) {
                if !self.asked.iter().any(|a| a.0 == name) {
                    self.asked.push((name.clone(), now, false));
                    acts.push(Act::Picture(name));
                }
            }
            if now >= until {
                self.doubt = None;
            }
        }
        acts
    }

    /// Whether the next view comes too early to be sure of this one.
    fn ends_badly(&self) -> bool {
        let unsure = !self.said || self.lost || self.doubt.is_some() || self.asked.iter().any(|a| !a.2);
        !self.failed && unsure
    }

    fn failure(&self, at: [f32; 3]) -> String {
        format!("stretch: {}: {}", self.step, failure(self.from, self.away.unwrap_or(at)))
    }
}

/// The run scripts search the log for this.
pub(super) fn failure(wanted: [f32; 3], from: [f32; 3]) -> String {
    format!("camera FAILED, wanted {wanted:.2?}, drawn from {from:.2?}")
}

/// Where the last frame was drawn from, if that is not `wanted`.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn beside(image: usize, wanted: [f32; 3]) -> Option<[f32; 3]> {
    // SAFETY: by contract.
    Some(unsafe { drawn_from(image) }).filter(|&from| dist(from, wanted) > Look::NEAR)
}

/// # Safety
/// As `call`.
unsafe fn drawn_from(image: usize) -> [f32; 3] {
    if image + DRAWN_FROM == 0 {
        return [0.; 3];
    }
    // SAFETY: by contract. It only reads.
    unplace(&unsafe { call(image + DRAWN_FROM, &[]) })
}

/// The pictures with a name of their own that were written since `t`.
fn saved(folder: &Path, now: u64, t: u64) -> Vec<String> {
    let since = SystemTime::now() - Duration::from_millis(now.saturating_sub(t));
    let Ok(files) = std::fs::read_dir(folder) else { return Vec::new() };
    files
        .flatten()
        .filter(|f| f.metadata().and_then(|m| m.modified()).is_ok_and(|m| m >= since))
        .filter_map(|f| f.file_name().to_str()?.strip_suffix(".png").map(str::to_owned))
        .filter(|n| !n.starts_with("frame-"))
        .collect()
}

/// A view of a test is set.
///
/// # Safety
/// As `call`, on the maker thread.
pub(super) unsafe fn view(image: usize, s: &mut Rooms, step: &str, eye: [f32; 3], aim: [f32; 3], lens: f32, now: u64) -> Option<Look> {
    let look = Look::new(step, [eye, aim], lens, now);
    // SAFETY: by contract, throughout.
    unsafe {
        back(image, s);
        if cam_point(image, s, eye, aim, lens) {
            return Some(look);
        }
        tracing::warn!("{}", look.failure(drawn_from(image)));
    }
    None
}

/// Once per pass of the maker thread while a view of a test is set.
///
/// # Safety
/// As `call`, on the maker thread.
pub(super) unsafe fn watch(image: usize, s: &mut Rooms, look: &mut Look, now: u64) {
    let folder = switch("LARP_CAPTURE").map(PathBuf::from);
    let files = |t| folder.as_deref().map_or_else(Vec::new, |f| saved(f, now, t));
    // SAFETY: by contract, throughout.
    unsafe {
        let at = drawn_from(image);
        for act in look.pass(now, at, &files) {
            match act {
                Act::Again => {
                    tracing::warn!("stretch: {}: camera lost, drawn from {at:.2?}, set again", look.step);
                    cam_point(image, s, look.from, look.aim, look.lens);
                    back(image, s);
                }
                Act::True => tracing::info!("stretch: {}: camera true", look.step),
                Act::Picture(name) => {
                    let Some(dir) = &folder else { continue };
                    let part = dir.join("now.tmp");
                    let asked = std::fs::write(&part, &name).and_then(|()| std::fs::rename(&part, dir.join("now")));
                    tracing::info!("stretch: {}: picture {name} asked for again: {}", look.step, asked.is_ok());
                }
                Act::Failed => tracing::warn!("{}", look.failure(at)),
            }
        }
    }
}

/// The view ends, because the next one is set or none.
///
/// # Safety
/// As `call`.
pub(super) unsafe fn ends(image: usize, look: Option<Look>) {
    if let Some(look) = look.filter(Look::ends_badly) {
        // SAFETY: by contract.
        tracing::warn!("{}", look.failure(unsafe { drawn_from(image) }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: [f32; 3] = [-4499.4, -2967.96, 3.43];
    const PLAYER: [f32; 3] = [-4491.2, -2975.1, 2.1];

    fn look() -> Look {
        Look::new("view:-4499.40,-2967.96,3.43:-4494.40,-2959.30,3.43", [HERE, [-4494.4, -2959.3, 3.43]], 46., 1000)
    }

    fn none(_: u64) -> Vec<String> {
        Vec::new()
    }

    #[test]
    fn a_view_that_stays_is_named_once_and_its_picture_kept() {
        let mut l = look();
        // The first pass can still see the last view.
        assert_eq!(l.pass(1000, PLAYER, &none), []);
        assert_eq!(l.pass(1100, HERE, &none), [Act::True]);
        for now in (1200..3000).step_by(100) {
            // The picture was written at 2300.
            let picture = |t| if (t..=now).contains(&2300) { vec!["plan01".to_owned()] } else { Vec::new() };
            assert_eq!(l.pass(now, HERE, &picture), [], "{now}");
        }
        assert!(!l.ends_badly());
    }

    #[test]
    fn a_camera_lost_between_two_views_is_switched_on_again() {
        assert!(lost(Some(Shown::Player), false));
        assert!(!lost(Some(Shown::Ours), false));
        assert!(!lost(Some(Shown::Scene), false));
        assert!(!lost(Some(Shown::Player), true));
        assert!(!lost(None, false));
        // It was not enough: the view is set once more and named only then.
        let mut l = look();
        assert_eq!(l.pass(1100, PLAYER, &none), []);
        assert_eq!(l.pass(1200, PLAYER, &none), []);
        assert_eq!(l.pass(1300, PLAYER, &none), [Act::Again]);
        assert_eq!(l.pass(1400, HERE, &none), [Act::True]);
        for now in (1500..2000).step_by(100) {
            assert_eq!(l.pass(now, HERE, &none), [], "{now}");
        }
        assert!(!l.ends_badly());
    }

    #[test]
    fn a_camera_lost_between_view_and_picture_takes_the_picture_again() {
        let mut l = look();
        assert_eq!(l.pass(1100, HERE, &none), [Act::True]);
        assert_eq!(l.pass(2000, HERE, &none), []);
        assert_eq!(l.pass(2100, PLAYER, &none), [Act::Again]);
        // The picture was written at 2150 from the player's camera.
        let wrong = |t| if t <= 2150 { vec!["plan09".to_owned()] } else { Vec::new() };
        assert_eq!(l.pass(2200, HERE, &wrong), [Act::Picture("plan09".to_owned())]);
        assert!(l.ends_badly());
        assert_eq!(l.pass(2300, HERE, &wrong), []);
        // The new one was written at 2330.
        let right = |t| if t <= 2330 { vec!["plan09".to_owned()] } else { Vec::new() };
        for now in (2400..3000).step_by(100) {
            assert_eq!(l.pass(now, HERE, &right), [], "{now}");
        }
        assert!(!l.ends_badly());
    }

    #[test]
    fn a_camera_lost_twice_fails_once() {
        let mut l = look();
        assert_eq!(l.pass(1100, HERE, &none), [Act::True]);
        assert_eq!(l.pass(1200, PLAYER, &none), [Act::Again]);
        assert_eq!(l.pass(1300, HERE, &none), []);
        assert_eq!(l.pass(1500, PLAYER, &none), [Act::Failed]);
        assert_eq!(l.pass(1600, HERE, &none), []);
        assert!(!l.ends_badly());
        assert_eq!(
            l.failure(HERE),
            "stretch: view:-4499.40,-2967.96,3.43:-4494.40,-2959.30,3.43: camera FAILED, \
             wanted [-4499.40, -2967.96, 3.43], drawn from [-4491.20, -2975.10, 2.10]"
        );
    }

    #[test]
    fn a_view_never_drawn_fails_without_its_name() {
        let mut l = look();
        let acts: Vec<Act> = (1100..3000).step_by(100).flat_map(|now| l.pass(now, PLAYER, &none)).collect();
        assert_eq!(acts, [Act::Again, Act::Failed]);
        // The next view follows before the first pass.
        assert!(look().ends_badly());
    }

    #[test]
    fn a_tenth_of_a_metre_is_near_enough() {
        let mut l = look();
        assert_eq!(l.pass(1100, [HERE[0], HERE[1], HERE[2] + 0.12], &none), []);
        assert_eq!(l.pass(1200, [HERE[0], HERE[1], HERE[2] + 0.08], &none), [Act::True]);
    }

    #[test]
    fn the_table_gets_its_camera_back_after_a_scene() {
        let mut k = Keeper::default();
        assert_eq!(k.turn(10_000, Shown::Ours, true, false, false), Turn::Leave);
        for now in (10_100..13_000).step_by(100) {
            assert_eq!(k.turn(now, Shown::Scene, true, false, false), Turn::Leave, "{now}");
        }
        // One pass between two shots of the scene.
        assert_eq!(k.turn(13_000, Shown::Player, true, false, false), Turn::Leave);
        assert_eq!(k.turn(13_100, Shown::Scene, true, false, false), Turn::Leave);
        for now in (13_200..13_700).step_by(100) {
            assert_eq!(k.turn(now, Shown::Player, true, false, false), Turn::Leave, "{now}");
        }
        assert_eq!(k.turn(13_700, Shown::Player, true, false, false), Turn::On);
        assert_eq!(k.turn(13_800, Shown::Ours, true, false, false), Turn::Leave);
    }

    #[test]
    fn a_cutscene_and_a_new_mission_keep_the_camera() {
        let mut k = Keeper::default();
        k.turn(10_000, Shown::Ours, true, false, false);
        for now in (10_100..20_000).step_by(100) {
            assert_eq!(k.turn(now, Shown::Player, true, true, false), Turn::Leave, "{now}");
        }
        for now in (20_000..40_000).step_by(100) {
            assert_eq!(k.turn(now, Shown::Player, true, false, true), Turn::Leave, "{now}");
        }
        // The objective is gone.
        let first = (40_000..50_000).step_by(100).find(|&now| k.turn(now, Shown::Player, true, false, false) == Turn::On);
        assert_eq!(first, Some(40_500));
        // One from before the table was opened changes nothing.
        let mut k = Keeper::default();
        k.turn(10_000, Shown::Ours, true, false, true);
        let first = (10_100..20_000).step_by(100).find(|&now| k.turn(now, Shown::Player, true, false, true) == Turn::On);
        assert_eq!(first, Some(10_600));
    }

    #[test]
    fn a_title_that_insists_is_left_alone_for_longer_and_longer() {
        let mut k = Keeper::default();
        k.turn(10_000, Shown::Ours, true, false, false);
        // It takes the camera in the very next pass each time.
        let on: Vec<u64> = (10_100..40_000).step_by(100).filter(|&now| k.turn(now, Shown::Player, true, false, false) == Turn::On).collect();
        assert_eq!(on, [10_600, 11_600, 13_600, 17_600, 25_600, 33_600]);
        // After five seconds in the picture the next loss is a first one.
        for now in (40_000..46_000).step_by(100) {
            k.turn(now, Shown::Ours, true, false, false);
        }
        assert_eq!(k.turn(46_000, Shown::Player, true, false, false), Turn::Leave);
        assert_eq!(k.turn(46_500, Shown::Player, true, false, false), Turn::On);
    }

    #[test]
    fn the_switch_goes_off_only_after_the_scene() {
        let mut k = Keeper { off: true, ..Keeper::default() };
        assert_eq!(k.turn(1000, Shown::Scene, false, false, false), Turn::Leave);
        assert_eq!(k.turn(1100, Shown::Player, false, false, false), Turn::Off);
        assert_eq!(k.turn(1200, Shown::Player, false, false, false), Turn::Leave);
        // The table was opened again before the scene ended.
        let mut k = Keeper { off: true, ..Keeper::default() };
        k.wanted();
        assert_eq!(k.turn(1000, Shown::Ours, true, false, false), Turn::Leave);
    }

    /// `cam_point` makes a camera where the number is 0.
    #[test]
    fn a_camera_is_forgotten_with_its_maker_and_the_next_view_makes_one() {
        let (mut cam, mut on, mut k) = (514, true, Keeper::default());
        // Taken once by the title before the load, so the next loss would have to wait.
        assert_eq!(k.turn(1000, Shown::Player, true, false, false), Turn::Leave);
        assert_eq!(k.turn(1500, Shown::Player, true, false, false), Turn::On);
        gone(&mut cam, &mut on, &mut k);
        assert_eq!((cam, on), (0, false));
        assert_eq!((k.off, k.free, k.back, k.wait, k.objective), (false, None, 0, 0, false));
        // The number 0 is no camera to turn on again.
        assert_eq!(k.turn(5000, Shown::Player, on && cam != 0, false, false), Turn::Leave);
        assert_eq!(k.turn(6000, Shown::Player, on && cam != 0, false, false), Turn::Leave);
    }

    #[test]
    fn a_camera_of_the_title_is_left_alone_after_the_maker_has_gone() {
        // `off` was asked for while a scene of the title was drawn, then came the load.
        let (mut cam, mut on, mut k) = (514, false, Keeper { off: true, ..Keeper::default() });
        gone(&mut cam, &mut on, &mut k);
        // `cam_off` asks nothing of the title while `on` is false. Nor is the switch
        // turned later, neither in a scene of the title nor after it.
        assert!(!on);
        for (now, shown) in [(1000, Shown::Scene), (1100, Shown::Scene), (1200, Shown::Player), (9000, Shown::Player)] {
            assert_eq!(k.turn(now, shown, on, false, false), Turn::Leave, "{now}");
        }
    }
}
