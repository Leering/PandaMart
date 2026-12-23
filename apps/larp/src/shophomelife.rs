//! Short native walks between surveyed posts and nearby clear floor.
//! One resident moves at a time. All state belongs to the current visit.
use crate::modaddr::vise;
use super::{
    GET_COORDS, NEAR, POSTS, Rooms, SCENARIO_IN_PLACE, Staff, When, call, f, idle_of, joaat, mm3, our_ped,
    passive, place, shoppets, space, unplace,
};
use crate::{modaddr::Addr, shoprooms as rooms};
use std::sync::LazyLock;

type Point = [f32; 3];
type Handle = [u64; 2];
const PLAYER_CHARACTER: Addr = vise::PLAYER::_GET_PLAYER_CHARACTER_HASH; // Same player hashes as shopfitness.rs.
const GO_STRAIGHT: Addr = vise::TASK::TASK_GO_STRAIGHT_TO_COORD; // Same task as the island patrols.
static SURVEY: LazyLock<bool> =
    LazyLock::new(|| rooms::switch("LARP_STAFF_SCEN").is_some() || rooms::switch("LARP_PET_TRIAL").is_some());

#[derive(Clone, Copy)]
struct Walk {
    from: Point,
    to: Point,
    until: u64,
}

#[derive(Default)]
pub(super) struct Routine {
    welcome: Option<(String, u64)>,
    anchor: Option<Point>,
    walk: Option<Walk>,
    next: u64,
    direction: u8,
}

fn flat(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn welcome(character: u32, hour: i64) -> String {
    let hello = match hour {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        18..=22 => "Good evening",
        _ => "Welcome home",
    };
    match character {
        0xD058_819F => format!("{hello}, Lucia."),
        0x072B_3FF4 => format!("{hello}, Jason."),
        _ => "Welcome home.".into(),
    }
}

// A greeting is informational. Every nearby interaction takes precedence.
pub(super) fn greeting(staff: &[Staff]) -> Option<(f32, String, Option<usize>)> {
    let (text, until) = staff.iter().find_map(|st| st.routine.welcome.as_ref())?;
    (crate::shop::now_ms() < *until).then(|| (20., text.clone(), None))
}

fn present(s: &Staff) -> bool {
    s.same_room
        && !s.redo
        && !s.failed
        && s.set_up
        && s.entity != [0; 2]
        && POSTS[s.post].when == When::InHome
}

fn can_walk(st: &Staff) -> bool {
    match st.variant {
        Some(id) => passive::domestic(id),
        None => POSTS[st.post].who == "housekeeper" && st.idle_checked == 5,
    }
}

fn candidate(anchor: Point, from: Point, heading: f32, index: u8) -> Point {
    // Prefer returning to the actual spawn point, including pet search
    // offsets. Use another nearby point if the owner has since blocked it.
    if index % 4 == 0 && flat(anchor, from) > 0.85 {
        return anchor;
    }
    let (sin, cos) = (heading + 135. * f32::from(index)).to_radians().sin_cos();
    let reach = if index & 8 == 0 { 1.8 } else { 1.2 };
    [anchor[0] - reach * sin, anchor[1] + reach * cos, anchor[2]]
}

fn delay(pet: bool) -> u64 {
    if pet { 9_000 } else { 16_000 }
}

// At Vice Seven the housekeeper can still be putting the broom away
// five seconds after accepting a walk. Use the same deadline for the
// native task and our arrival check. Pets start directly from standing.
fn walk_timing(pet: bool, now: u64) -> (u64, u64) {
    let ms = if pet { 5_000 } else { 12_000 };
    (f(1.) | (ms << 32), now + ms)
}

/// # Safety
/// The current staff lock is held on the room maker thread. Watch has
/// checked the identity and relationship of each live pet this tick.
pub(super) unsafe fn tick(image: usize, me: Handle, pos: Point, s: &Rooms, staff: &mut [Staff], now: u64) {
    if *SURVEY || !staff.iter().any(present) {
        return;
    }
    if !s.editor.active()
        && !staff.iter().any(|st| st.routine.welcome.is_some())
        && let Some(st) = staff.iter_mut().find(|st| {
            present(st)
                && st.variant.is_none()
                && st
                    .at
                    .is_some_and(|a| (a[2] - pos[2]).abs() < 2. && (NEAR..=7.).contains(&flat(a, pos)))
        })
    {
        let who = if image + PLAYER_CHARACTER != 0 {
            unsafe { call(image + PLAYER_CHARACTER, &[0])[0] as u32 }
        } else {
            0
        };
        let text = welcome(who, unsafe { crate::shopclock::now(image) }.hours);
        tracing::info!("home life: {} says {text}", POSTS[st.post].who);
        st.routine.welcome = Some((text, now + 4_500));
    }

    let moving = staff
        .iter()
        .position(|st| present(st) && st.routine.walk.is_some());
    let busy = s.editor.active() || s.moving_weight.is_some();
    let index = if let Some(i) = moving {
        i
    } else {
        if busy || image + GO_STRAIGHT == 0 || staff.iter().any(|st| st.task.is_some()) {
            return;
        }
        // Stagger searches, including retries at blocked posts. A failed
        // candidate costs at most one short survey per maker tick.
        let Some(i) = staff
            .iter()
            .enumerate()
            .filter(|(_, st)| present(st) && can_walk(st) && st.at.is_some())
            .filter(|(_, st)| {
                now >= st
                    .routine
                    .next
                    .max(st.set_at + if st.variant.is_some() { 6_000 } else { 10_000 })
            })
            .min_by_key(|(_, st)| st.routine.next)
            .map(|(i, _)| i)
        else {
            return;
        };
        i
    };

    let st = &mut staff[index];
    let p = &POSTS[st.post];
    let e = st.entity;
    let name = st.variant.map_or(p.who, shoppets::name);
    if st.variant.is_none() && !unsafe { our_ped(image, e, mm3(p.model)) } {
        st.at = None;
        st.routine.walk = None;
        return;
    }
    let Some(mut at) = st.at else { return };
    let [x, y, z] = unsafe { unplace(&call(image + GET_COORDS, &[e[0], e[1], 1])) };
    at[..2].copy_from_slice(&[x, y]);
    st.at = Some(at);
    let foot = [x, y, if st.variant.is_some() { at[2] } else { p.at[2] }];
    let anchor = *st.routine.anchor.get_or_insert(foot);
    let near = flat(pos, foot) < if p.is_pet() { 1.05 } else { NEAR + 0.3 };
    if let Some(walk) = st.routine.walk {
        let arrived = flat(foot, walk.to) < 0.28;
        let unsafe_pos = ![x, y, z].into_iter().all(f32::is_finite)
            || flat(foot, anchor) > 2.4
            || !(anchor[2] - 0.2..=anchor[2] + 1.5).contains(&z);
        if !arrived && !near && !busy && !unsafe_pos && now < walk.until {
            return;
        }
        st.routine.walk = None;
        st.routine.next = now + delay(p.is_pet());
        unsafe {
            if let Some(id) = st.variant {
                st.watch.walk(image, e, id, false);
                if unsafe_pos {
                    st.remove_pet(image, id);
                    tracing::warn!("home life: {name} left the verified floor, retired for this visit");
                    return;
                }
            } else {
                let idle = idle_of(p);
                call(
                    image + SCENARIO_IN_PLACE,
                    &[e[0], e[1], u64::from(joaat(&idle)), 0, 1, 0, f(-1.0), 0],
                );
                st.idle_checked = 0;
                st.set_at = now;
            }
        }
        tracing::info!(
            "home life: {name} moved {:.2} m, arrived {arrived}, resting at {foot:.2?}",
            flat(foot, walk.from)
        );
        return;
    }

    st.routine.next = now + 1_200;
    if near || flat(anchor, foot) > 2.4 {
        return;
    }
    let to = candidate(anchor, foot, p.at[3], st.routine.direction);
    st.routine.direction = st.routine.direction.wrapping_add(1) % 16;
    let st = &staff[index];
    if !unsafe { space::clear_leg(image, me, s, staff, st, now, foot, to) } {
        return;
    }

    let st = &mut staff[index];
    let [xy, height] = place(to);
    let (pace, until) = walk_timing(p.is_pet(), now);
    unsafe {
        if let Some(id) = st.variant
            && !st.watch.walk(image, e, id, true)
        {
            return;
        }
        call(
            image + GO_STRAIGHT,
            &[e[0], e[1], xy, height, pace, 1, f(40_000.), 0, 0, 0, 0, 0],
        );
    }
    st.routine.walk = Some(Walk {
        from: foot,
        to,
        until,
    });
    st.routine.direction = (st.routine.direction + 3) & 12;
    tracing::info!("home life: {name} walking {foot:.2?} to {to:.2?}");
}

pub(super) fn walking(staff: &[Staff]) -> bool {
    staff.iter().any(|st| present(st) && st.routine.walk.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greeting_uses_the_current_protagonist_and_local_hour() {
        assert_eq!(welcome(0xD058_819F, 5), "Good morning, Lucia.");
        assert_eq!(welcome(0x072B_3FF4, 17), "Good afternoon, Jason.");
        assert_eq!(welcome(0xD058_819F, 18), "Good evening, Lucia.");
        assert_eq!(welcome(0x072B_3FF4, 1), "Welcome home, Jason.");
        assert_eq!(welcome(0, 12), "Welcome home.");
    }

    #[test]
    fn broom_exit_time_extends_both_deadlines_without_extending_pet_walks() {
        let now = 42_000;
        for (pet, ms) in [(false, 12_000), (true, 5_000)] {
            let (pace, until) = walk_timing(pet, now);
            assert_eq!(pace >> 32, ms);
            assert_eq!(until - now, ms);
            assert_eq!(f32::from_bits(pace as u32), 1.);
        }
    }

    #[test]
    fn short_walks_do_not_drift_from_the_measured_floor_or_anchor() {
        let anchor = [1380., -4710., 11.24];
        let mut at = anchor;
        for index in 0..=u8::MAX {
            at = candidate(anchor, at, 130., index % 16);
            assert_eq!(at[2], anchor[2]);
            assert!(flat(anchor, at) < 1.81);
        }
        let away = candidate(anchor, anchor, 90., 0);
        assert_eq!(candidate(anchor, away, 90., 4), anchor);
    }
}
