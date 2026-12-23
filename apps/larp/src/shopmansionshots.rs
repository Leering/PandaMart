//! A survey fires at a large pane. The player takes a gun, turns to the glass
//! and shoots, and the rays of the survey look at the same sheet again. Only
//! for the survey of a plan file which asks for it.
use super::panes::{self, Look};
use super::site::Stand;
use crate::modaddr::{Addr, vise};

/// GET_GAMEPLAY_CAM_ROT(2), pitch, roll and yaw.
const CAMERA: Addr = vise::CAMERA::GET_GAMEPLAY_CAM_ROT;
/// How near the player has to be to the place the record sends them to.
const NEAR: f32 = 3.;
const TURNS: u8 = 10;
const BATCH: usize = 12;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Wait,
    Turn(u8),
    Fire,
    Look,
    Done,
}

pub(super) struct Shots {
    place: [f32; 3],
    /// Heading from there to the glass.
    toward: f32,
    looks: Vec<Look>,
    found: Vec<Option<[f32; 3]>>,
    step: Step,
    at: u64,
    /// Degrees the camera turned in a second at half stick.
    rate: f32,
    last: Option<(f32, f32)>,
}

/// `to` minus `from` in degrees, from -180 to 180.
fn turn(from: f32, to: f32) -> f32 {
    (to - from + 180.).rem_euclid(360.) - 180.
}

/// Steps for the pad which turn the camera by `by` degrees, and how long they
/// take. Headings grow to the left.
fn stick(by: f32, rate: f32) -> (String, f32) {
    let seconds = (by.abs() / rate).clamp(0.06, 1.2);
    let x = -0.5 * by.signum();
    let steps = format!("0s stick r {x} 0\n{seconds:.2}s stick r 0 0\n");
    (steps, seconds)
}

const FIRE: &str = "0s trigger l 1\n2s trigger r 1\n5s trigger r 0\n6s trigger l 0\n";

fn press(steps: &str) -> bool {
    let Some(live) = super::super::switch("LARP_INPUT_LIVE") else {
        return false;
    };
    let live = std::path::PathBuf::from(live);
    let new = live.with_extension("tmp");
    std::fs::write(&new, steps).is_ok() && std::fs::rename(&new, &live).is_ok()
}

impl Shots {
    pub fn new(looks: &[Look], sheets: &[super::Extra], stand: &Stand) -> Option<Self> {
        let t = panes::target(looks, sheets)?;
        Some(Self {
            place: stand.point(super::world(t.place)),
            toward: stand.site.yaw,
            looks: looks.iter().filter(|l| l.pane == t.pane).copied().collect(),
            found: Vec::new(),
            step: Step::Wait,
            at: 0,
            rate: 90.,
            last: None,
        })
    }

    /// # Safety
    /// On the room maker's script thread, with the player's own handle.
    pub unsafe fn tick(
        &mut self,
        image: usize,
        me: [u64; 2],
        pos: [f32; 3],
        now: u64,
        mut strike: impl FnMut([[f32; 3]; 2]) -> Option<[f32; 3]>,
    ) {
        if self.step == Step::Done || now < self.at || image + CAMERA == 0 {
            return;
        }
        let arm = || unsafe { super::super::guards::check_medic_weapon(image, me) };
        let camera = || {
            let yaw =
                super::super::unplace(&unsafe { super::super::call(image + CAMERA, &[2]) })[2];
            // The title answers in degrees or in radians.
            if yaw.abs() > 6.3 {
                yaw
            } else {
                yaw.to_degrees()
            }
        };
        match self.step {
            Step::Wait => {
                if (0..2).any(|i| (pos[i] - self.place[i]).abs() > NEAR) {
                    return;
                }
                arm();
                tracing::info!("mansion trial: shots: the player stands before the glass");
                (self.step, self.at) = (Step::Turn(0), now + 3000);
            }
            Step::Turn(n) => {
                let yaw = camera();
                if let Some((was, seconds)) = self.last {
                    let speed = turn(was, yaw).abs() / seconds;
                    if speed > 5. {
                        self.rate = speed.clamp(20., 400.);
                    }
                }
                let by = turn(yaw, self.toward);
                if by.abs() < 4. || n >= TURNS {
                    arm();
                    let pressed = press(FIRE);
                    tracing::info!(
                        "mansion trial: shots: fired {by:.0} degrees off the glass after {n} turns, trigger pressed {pressed}"
                    );
                    (self.step, self.at) = (Step::Fire, now + 8000);
                    return;
                }
                let (steps, seconds) = stick(by, self.rate);
                press(&steps);
                self.last = Some((yaw, seconds));
                self.at = now + (seconds * 1000.) as u64 + 600;
                self.step = Step::Turn(n + 1);
            }
            Step::Fire => {
                arm();
                self.step = Step::Look;
            }
            Step::Look => {
                let from = self.found.len();
                let to = (from + BATCH).min(self.looks.len());
                let new = self.looks[from..to].iter().map(|l| strike(l.world()));
                self.found.extend(new);
                if to < self.looks.len() {
                    return;
                }
                let hits = self.found.iter().copied();
                let all: Vec<_> = self.looks.iter().copied().zip(hits).collect();
                for line in panes::amiss(&all).take(12) {
                    tracing::info!("mansion trial: shots: {line}");
                }
                let (good, line) = panes::told(&all);
                let what = if good { "pane" } else { "missed pane" };
                tracing::info!("mansion trial: {what} after the shots: {line}");
                self.step = Step::Done;
            }
            Step::Done => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_turns_the_short_way() {
        assert_eq!(turn(350., 10.), 20.);
        assert_eq!(turn(10., 350.), -20.);
        assert!((turn(-110., 330.) - 80.).abs() < 0.01);
        // To the left, which is a stick to the left.
        assert_eq!(
            stick(45., 90.),
            ("0s stick r -0.5 0\n0.50s stick r 0 0\n".into(), 0.5)
        );
        assert_eq!(stick(-1., 90.).1, 0.06);
    }
}
