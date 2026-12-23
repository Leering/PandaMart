//! Temporary illumination for the inspected mansion. The camera may be
//! inside a different storey from the player, or on a scripted walk.
//! Keep the lamps still and submit all surveyed storeys together.
use super::super::{
    STARTED, call, gallery,
    mansionplan::{Entrance, Plan, Rect, Room, RoomKind, WALL_HEIGHT, reef, shaft::Shaft},
    place, stretch,
};
use super::mood::Mood;
use super::sheet::{Stone, WHITE_SHARE};
use super::{LANDING, world};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

type Point = [f32; 3];
pub(super) type Color = [u64; 3];

pub(super) const LIMIT: usize = 24;
const WARM: Color = [255, 213, 164];
const AMBER: Color = [255, 164, 83];
const STAIR_WASH: Color = [255, 193, 133];
const TURN_POWER: f32 = 1200.;
const SCREEN: Color = [191, 219, 255];
const WATER: Color = [42, 200, 247];
const DEEP_BLUE: Color = [20, 150, 255];
const REEF: Color = [44, 183, 255];
// Daylight tubes over the wall tank, and the blue-green water at its ends.
const SURF: Color = [200, 230, 255];
/// The same for a tank along the wall. Under the paler one its side walls looked
/// like dry stone (HomeScout 20261222-151122-667).
const SHALLOW: Color = [140, 200, 255];
const DEPTH: Color = [45, 195, 240];
/// The water in the wall tank of a styled room. A white wall sends back the
/// colour of its light, and this one stays blue on it.
const SEA: Color = [0, 110, 255];
/// Lowest share of its day power for a tank lamp or a street window. Both
/// stay lit after dark, when the rest of the house dims with the sky.
const TANK_NIGHT: f32 = 0.40;
/// By night a lamp lights as much as one of this range. By day the longer range
/// of the rooms brings the light to their walls.
const NIGHT_REACH: f32 = 5.5;
/// Neutral-warm light behind the street glass of the daylight pair.
const GLOW: Color = [255, 232, 205];
const ART: Color = [255, 222, 189];
const ORCHID: Color = [255, 207, 154];
const PORCH: Color = [255, 220, 176];
/// In front of the door, under the covered terrace of at least 1.8 m.
const PORCH_OUT: f32 = 1.05;
const BOUNCE: Color = [255, 234, 209];
/// Finished ceiling over the deck.
const CEILING: f32 = 3.505;
const BOUNCE_HEIGHT: f32 = 2.16;
const BOUNCE_RADIUS: f32 = 1.82;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Light {
    at: Point,
    color: Color,
    range: f32,
    power: f32,
    gain: f32,
    mood: Option<Mood>,
}

impl Light {
    pub(super) fn new(at: Point, color: Color, range: f32, power: f32) -> Self {
        Self {
            at,
            color,
            range,
            power,
            gain: 1.,
            mood: None,
        }
    }

    /// One of the lamps in or over an aquarium.
    pub(super) fn is_water(&self) -> bool {
        [WATER, DEEP_BLUE, REEF, SURF, SHALLOW, DEPTH, SEA].contains(&self.color)
    }

    #[cfg(test)]
    pub(super) fn source(&self) -> (Color, f32, f32) {
        (self.color, self.range, self.power)
    }

    #[cfg(test)]
    pub(super) fn range(&self) -> f32 {
        self.range
    }

    #[cfg(test)]
    pub(super) fn power(&self) -> f32 {
        self.power
    }

    /// Its power as an eye sees it: the shares of red, green and blue in what
    /// looks bright, times the linear colour.
    #[cfg(test)]
    pub(super) fn bright(&self) -> f32 {
        let of = |(share, c): (f32, u64)| share * (c as f32 / 255.).powf(2.2);
        let shares = [0.21, 0.72, 0.07].into_iter().zip(self.color);
        self.power * shares.map(of).sum::<f32>()
    }

    /// The same lamp as an eye sees it. Stone burns out when all three channels
    /// are full, and the blue light of a tank fills only one.
    #[cfg(test)]
    pub(super) fn as_seen(mut self) -> Self {
        if self.is_in_tank() {
            self.power = self.bright();
        }
        self
    }

    pub(super) fn position(&self) -> Point {
        self.at
    }

    fn is_in_tank(&self) -> bool {
        [SEA, SHALLOW].contains(&self.color)
    }

    /// Lights a whole room or a good part of a hall, and nobody sees why unless
    /// a fixture hangs over it.
    pub(super) fn needs_fixture(&self) -> bool {
        self.is_wide() && !self.is_in_tank()
    }

    /// Lights a whole room or a good part of a hall.
    pub(super) fn is_wide(&self) -> bool {
        self.range > super::rooms::WIDE
    }

    pub(super) fn on(mut self, stand: &super::site::Stand) -> Self {
        self.at = stand.point(self.at);
        self
    }

    pub(super) fn within(&self, level: usize, floor: Rect) -> bool {
        let [x, y, z]: Point = std::array::from_fn(|i| self.at[i] - super::ORIGIN[i]);
        (z / WALL_HEIGHT) as usize == level && inside(floor, [x, y], 0.)
    }

    /// Colour and power in the mood of the house.
    fn shown(&self, exposure: f32) -> (Color, f32) {
        let power = self.intensity(exposure);
        self.mood
            .map_or((self.color, power), |m| m.of(self.color, power))
    }

    /// Its colour, reach and power for the model on the desk, and what the mood
    /// makes of this power. The desk has lamps of its own for the tanks.
    pub(super) fn in_model(&self) -> Option<(Color, f32, f32, f32)> {
        let (color, tone) = self.mood.map_or((self.color, 1.), |m| m.of(self.color, 1.));
        (!self.is_water()).then_some((color, self.range, self.power, tone))
    }

    fn intensity(&self, exposure: f32) -> f32 {
        if self.is_wide() && !self.is_water() {
            // The same curve for the time of day, but a player below it
            // dims a whole hall only a little. By night the light of a
            // wide lamp has a longer way to go than that of the others.
            let base = self.power.min(225. * self.range.min(NIGHT_REACH) / 2.4);
            let fill = ((exposure - 0.30) / 0.70).clamp(0., 1.).powi(2);
            return (base + (self.power - base) * fill) * exposure * self.gain;
        }
        let factor = self.gain * exposure;
        // A stair seen against sunlit stone needs more fill than a
        // nearby face. Keep the normal response close to the actor and
        // soften the added light as the outside exposure drops.
        let base = self.power.min(225.);
        let fill = (self.power - base) * ((factor - 0.30) / 0.70).clamp(0., 1.).powi(2);
        let level = (base + fill) * factor;
        if [SURF, SHALLOW, DEPTH, SEA, GLOW].contains(&self.color) {
            level.max(self.power * self.gain * TANK_NIGHT)
        } else {
            level
        }
    }
}

/// Put a house in a mood. The water and a screen keep their own light.
pub(super) fn set_mood(lamps: &mut [Light], mood: Option<Mood>) {
    for l in lamps {
        l.mood = mood.filter(|_| !l.is_water() && l.color != SCREEN);
    }
}

fn inside(area: Rect, [x, y]: [f32; 2], inset: f32) -> bool {
    [x, y]
        .into_iter()
        .enumerate()
        .all(|(i, a)| a >= area.min[i] + inset && a <= area.max[i] - inset)
}

/// Plan once from the actual drawing. No fixtures, entity lookups or
/// dependence on how many decorative pieces fit in the object pool.
#[cfg(test)]
pub(super) fn layout(plans: &[Plan]) -> Vec<Light> {
    planned(plans, LIMIT, |level, i| {
        reef::display(&plans[level], &plans[level].rooms[i])
    })
}

/// One lamp over the front step, for the soffit and the marble on both sides
/// of the door. Only if the rooms leave one over.
pub(super) fn porch(plans: &[Plan], used: usize) -> Option<Light> {
    let front = plans
        .first()?
        .doors
        .iter()
        .find(|d| matches!(d.entrance, Entrance::Front(_)))?;
    let [x, _] = front.span.center();
    (used < LIMIT).then(|| Light {
        at: world([x, front.span.at - PORCH_OUT, 2.05]),
        color: PORCH,
        range: 1.90,
        power: 500.,
        gain: 1.,
        mood: None,
    })
}

/// A lamp in the tank of a styled room: the case it hangs in, its place across
/// this case, out from its back and up from its bottom in shares of the case,
/// its colour, its range and its power.
type Hung = (usize, [f32; 3], Color, f32, f32);
/// For a case of the scale 8.5, in a room 6 m wide. The range of every lamp
/// goes with the scale and its power with the square of it.
///
/// Two blue lamps hang behind the blue pane and light only the wall there. Two
/// pale ones hang behind the front pane at the height of the corals. At the
/// place where the blue pane mirrors them it gets half of the light with which
/// they were white points in it (HomeScout 20261222-151122-667).
const ONE: (f32, [Hung; 4]) = (
    8.5,
    [
        (0, [-0.160, 0.217, 0.631], SEA, 4., 12000.),
        (0, [0.216, 0.92, 0.435], SHALLOW, 2.25, 6800.),
        (0, [-0.216, 0.92, 0.435], SHALLOW, 2.25, 6800.),
        (0, [0.160, 0.217, 0.631], SEA, 4., 12000.),
    ],
);
/// For two cases of the scale 4.61 side by side, in a room 6.5 m wide. The
/// water is too shallow for a blue pane. Every pale lamp would also light the
/// wall behind it and make it grey, so all four are blue.
const TWO: (f32, [Hung; 4]) = (
    4.61,
    [
        (0, [-0.170, 0.850, 0.806], SEA, 5., 6200.),
        (1, [-0.350, 0.816, 0.254], SEA, 5., 10700.),
        (1, [0.112, 0.855, 0.971], SEA, 5., 5100.),
        (0, [0.188, 0.855, 0.612], SEA, 5., 9500.),
    ],
);
/// The most light on the floor above, as from the lamps in the halls.
const ABOVE: f32 = 1380.;
/// The most light on a pane where it mirrors a lamp. With 650 the lamp was a
/// white point in it (HomeScout 20261222-151122-667). With 570 in another house
/// none was seen (HomeScout 20261222-120233-351).
const MIRRORED: f32 = 300.;

/// The lamps of the case which stands on its table at `at`, the middle one
/// first. They are pale, because a blue-green light left its dark stones black
/// (HomeScout 20261222-120233-351).
///
/// They hang just behind the front pane, so that they light the sides which a
/// visitor sees and leave the outside of this pane dark. The picture at the back
/// of the case shines a little and shows a lamp as a pale patch. From 0.22 m over
/// the rim this patch is above the picture, for eyes in a seat and before the
/// glass. The range ends soon behind the case, so that the polished wall there
/// shows no bright spots.
pub(super) fn small_tank(at: Point, heading: f32) -> [Light; 3] {
    let (s, c) = heading.to_radians().sin_cos();
    let front = 0.26;
    [0., -1.11, 1.11].map(|u| {
        let (x, y) = (c * u + s * front, s * u - c * front);
        let at = [at[0] + x, at[1] + y, at[2] + 1.0];
        Light::new(at, SURF, 1.32, 1600.)
    })
}

/// The lamps in the wall tank of a styled room. A face turned to a lamp gets its
/// power over the square of the distance. 3000 looks well lit, a coral with
/// 6700 was white at the tips (HomeScout 20261222-051624-099) and with 500 the
/// tank was black (061418-259). The storey above gets as little of them as of
/// the lamps in the halls.
pub(super) fn tank(level: usize, d: &reef::Display) -> Vec<Light> {
    let t = d.tank;
    let [case, depth, height] = t.size();
    let (scale, hung) = if t.count == 1 { ONE } else { TWO };
    let k = t.scale / scale;
    let lamp = |(i, [across, out, up], color, range, power): Hung| {
        let middle = t.center(i).unwrap_or(0.);
        let [x, y] = d.point(middle + across * case, reef::END + out * depth);
        let power = power * k * k;
        // The floor above gets the most a little beside the lamp.
        let most = WALL_HEIGHT - (0.385 * power / ABOVE).sqrt();
        let z = (super::furnish::SURFACE + t.base + up * height).min(most);
        let at = [x, y, level as f32 * WALL_HEIGHT + z];
        Light::new(world(at), color, range * k, power)
    };
    hung.map(lamp).to_vec()
}

/// A lamp before a wall tank, weak enough that the front pane does not show it
/// as a bright point. One in the next room counts as well, because a wall is no
/// shade. The seats need their lamp, because those in the tank end at its panes.
pub(super) fn before(mut l: Light, level: usize, d: &reef::Display) -> Light {
    let at: Point = std::array::from_fn(|i| l.at[i] - super::ORIGIN[i]);
    let along = |to: [f32; 2]| -> f32 {
        let ([a, b], [p, q]) = (d.point(0., 0.), to);
        (at[0] - a) * (p - a) + (at[1] - b) * (q - b)
    };
    let out = along(d.point(0., 1.)) - d.tank.front();
    if (at[2] / WALL_HEIGHT) as usize == level && out > 0. {
        // To the nearest place on the pane.
        let far = out.hypot((along(d.point(1., 0.)).abs() - d.tank.span() * 0.5).max(0.));
        let fades = (1. - (far / l.range).min(1.).powi(4)).powi(2);
        let most = MIRRORED * far.powi(3) / (out * fades.max(1e-6));
        l.power = l.power.min(most);
    }
    l
}

/// Which lamps of a wall tank light the room before it as well.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Glow {
    pub pale: bool,
    pub blue: bool,
}

impl Glow {
    /// The range of a pale lamp which reaches the first seats, 2.9 m before the
    /// pane. The panes do not hold the light back: beside the frame the wall
    /// showed 0.06 to 0.13 for 1000 of the light calculated without them, and
    /// its stone alone sends back 0.08 (HomeScout 20261222-194751-431).
    const PALE: f32 = 5.;
    /// A blue lamp hangs 2.2 m behind the pane. With 9 it lights the floor of
    /// the storey below four times as much.
    const BLUE: f32 = 7.;

    pub(super) fn reach(self, l: &mut Light) {
        let least = match l.color {
            SHALLOW if self.pale => Self::PALE,
            SEA if self.blue => Self::BLUE,
            _ => return,
        };
        l.range = l.range.max(least);
    }
}

/// The most light under a lamp on white stone. Beside a table lamp it is a
/// tenth more, and from 4600 on a white floor burns out.
const FLOOR_MOST: f32 = 3700.;
/// The same for a wall at the height of the lamp.
const WALL_MOST: f32 = 4300.;

/// How much more light a stone may get than a white one. Darker stone gets no
/// more than travertine, because pale furniture stands on it as well.
pub(super) fn more_on(stone: Stone) -> f32 {
    WHITE_SHARE / stone.share().max(Stone::Pale.share())
}

/// The stone on the walls and on the floor, of the halls and of every room by
/// its level.
pub(super) struct Faces {
    pub halls: [Stone; 2],
    pub rooms: Vec<Vec<[Stone; 2]>>,
    /// White posts stand at the outer walls.
    pub posts: bool,
}

impl Faces {
    /// How much more light than white stone the floor at a place may get, a
    /// wall there between two rooms, and an outside wall of the house.
    pub(super) fn more(&self, plan: &Plan, level: usize, at: [f32; 2]) -> [f32; 3] {
        let room = plan.rooms.iter().position(|r| inside(r.floor, at, 0.));
        let own = room.and_then(|i| self.rooms.get(level)?.get(i));
        let [wall, floor] = own.unwrap_or(&self.halls).map(more_on);
        [floor, wall, if self.posts { 1. } else { wall }]
    }
}

/// Weaken the lamps over a floor or beside a wall which gets too much light.
/// Those of the neighbouring rooms count, because a wall is no shade.
pub(super) fn calm(all: &mut [Light], plans: &[Plan], stones: &Faces) {
    // The lamps share what is too much, so it takes a few rounds, each half of
    // the way.
    const ROUNDS: usize = 8;
    // One lamp does not go out for the light of the others.
    const LEAST: f32 = 0.35;
    // The light in a tank is made for its own walls.
    let own = |l: &Light| !l.is_in_tank();
    let first = all.to_vec();
    for _ in 0..ROUNDS {
        let seen: Vec<_> = all.iter().filter(|l| own(l)).copied().collect();
        for (l, first) in all.iter_mut().zip(&first) {
            if !(l.is_wide() && own(l)) {
                continue;
            }
            let at: Point = std::array::from_fn(|i| l.at[i] - super::ORIGIN[i]);
            let level = (at[2] / WALL_HEIGHT).max(0.) as usize;
            let Some(plan) = plans.get(level) else {
                continue;
            };
            let floor = [at[0], at[1], level as f32 * WALL_HEIGHT];
            let [under, inner, outer] = stones.more(plan, level, [at[0], at[1]]);
            let walls = beside(plan, [at[0], at[1]]).map(|(on, out)| {
                let most = if is_outer(plan, on, out) {
                    outer
                } else {
                    inner
                };
                (
                    [on[0], on[1], at[2]],
                    [out[0], out[1], 0.],
                    WALL_MOST * most,
                )
            });
            let faces = walls
                .into_iter()
                .chain([(floor, [0., 0., 1.], FLOOR_MOST * under)]);
            let most = faces.map(|(at, out, most)| {
                let mine = on(&[*l], at, out).max(1.);
                let rest = on(&seen, at, out) - mine;
                l.power * (most - rest).max(most * LEAST) / mine
            });
            l.power = (l.power + most.fold(first.power, f32::min)) * 0.5;
        }
    }
}

/// Weaken the lamps around the case on a table until its front pane shows the
/// water: first those of the halls and of other rooms, which reach it through a
/// wall, down to the power in the sets, and then those of its own room. The
/// pane was clear with 570 on it (HomeScout 20261222-120233-351), and the
/// stones behind it are 1.6 times as bright now.
pub(super) fn clear_pane(all: &mut [Light], level: usize, room: Rect, at: Point, heading: f32) {
    const MOST: f32 = 880.;
    const LEAST: f32 = 0.35 / super::rooms::BRIGHT;
    /// Less than this from one lamp makes no difference.
    const FAINT: f32 = 50.;
    let (s, c) = heading.to_radians().sin_cos();
    let front = super::furnish::CASE_FRONT;
    let pane = [
        at[0] - super::ORIGIN[0] + s * front,
        at[1] - super::ORIGIN[1] - c * front,
        at[2] - super::ORIGIN[2] + 0.4,
    ];
    let light = |all: &[Light]| on(all, pane, [s, -c, 0.]);
    let (mut mine, mut far) = (Vec::new(), Vec::new());
    for (i, l) in all.iter().enumerate().filter(|(_, l)| l.needs_fixture()) {
        if l.within(level, room) {
            mine.push(i);
        } else if light(&[*l]) > FAINT {
            far.push(i);
        }
    }
    for (some, least) in [(far, 1. / super::rooms::BRIGHT), (mine, LEAST)] {
        let theirs: Vec<_> = some.iter().map(|&i| all[i]).collect();
        let theirs = light(&theirs);
        let rest = light(all) - theirs;
        let part = ((MOST - rest) / theirs.max(1.)).clamp(least, 1.);
        some.into_iter().for_each(|i| all[i].power *= part);
    }
}

/// The light on a face at `at` in drawing metres which looks along `out`.
pub(super) fn on(all: &[Light], at: Point, out: Point) -> f32 {
    let one = |l: &Light| {
        let to: Point = std::array::from_fn(|i| l.at[i] - super::ORIGIN[i] - at[i]);
        let far = to.iter().map(|v| v * v).sum::<f32>().sqrt().max(0.1);
        let towards = (0..3).map(|i| to[i] * out[i]).sum::<f32>().max(0.);
        let left = (1. - (far / l.range).powi(4)).max(0.).powi(2);
        l.power * towards / far.powi(3) * left
    };
    all.iter().map(one).sum()
}

/// Whether the wall at `on`, which faces `out`, is one of the house and not
/// between two rooms.
pub(super) fn is_outer(plan: &Plan, on: [f32; 2], out: [f32; 2]) -> bool {
    /// An outside wall is thinner than this.
    const THICK: f32 = 0.5;
    let i = usize::from(out[0] == 0.);
    let end = if out[i] > 0. {
        plan.house.min[i]
    } else {
        plan.house.max[i]
    };
    (on[i] - end).abs() < THICK
}

/// The nearest wall on every side of a place, and the way it faces.
fn beside(plan: &Plan, at: [f32; 2]) -> [([f32; 2], [f32; 2]); 4] {
    let own = plan.rooms.iter().map(|r| r.floor).find(|r| {
        let mut both = 0..2;
        both.all(|i| r.min[i] < at[i] && at[i] < r.max[i])
    });
    let walls = |i: usize, up: bool| -> f32 {
        let area = own.unwrap_or(plan.house);
        let end = if up { area.max[i] } else { area.min[i] };
        let j = 1 - i;
        let rooms = plan.rooms.iter().map(|r| r.floor);
        let across = rooms.filter(|r| own.is_none() && r.min[j] < at[j] && at[j] < r.max[j]);
        if up {
            let faces = across.map(|r| r.min[i]).filter(|&v| v >= at[i]);
            faces.fold(end, f32::min)
        } else {
            let faces = across.map(|r| r.max[i]).filter(|&v| v <= at[i]);
            faces.fold(end, f32::max)
        }
    };
    [(0, false), (0, true), (1, false), (1, true)].map(|(i, up)| {
        let (mut wall, mut out) = (at, [0.; 2]);
        wall[i] = walls(i, up);
        out[i] = if up { -1. } else { 1. };
        (wall, out)
    })
}

/// The lamps of a finished house. The usual arrangement stays if it leaves no
/// furnished room dark. Otherwise one lamp at the door and in every hall and
/// furnished room goes in first, then the complete groups, tanks and cinemas
/// ahead of the rest.
pub(super) fn share(
    plans: &[Plan],
    tanks: &[(usize, usize, reef::Display)],
    furnished: &[(usize, usize)],
) -> Vec<Light> {
    let tank = |level, i| {
        let found = tanks.iter().find(|t| (t.0, t.1) == (level, i));
        found.map(|t| t.2)
    };
    let floor = |(level, i): (usize, usize)| plans[level].rooms[i].floor;
    let usual = planned(plans, LIMIT, tank);
    let lit = |&r: &(usize, usize)| usual.iter().any(|l| l.within(r.0, floor(r)));
    if furnished.iter().all(lit) {
        return usual;
    }
    // Every lamp anyone asks for, far more than a house can have.
    let all = planned(plans, usize::from(u8::MAX) * LIMIT, tank);
    let extra = |l: &Light| [BOUNCE, ORCHID].contains(&l.color);
    let mut first = Vec::new();
    let mut later = Vec::new();
    for (level, plan) in plans.iter().enumerate() {
        let mut hall = all.iter().filter(|l| {
            l.within(level, plan.house) && !plan.rooms.iter().any(|r| l.within(level, r.floor))
        });
        // Both sides of the front door.
        first.extend(hall.by_ref().take(if level == 0 { 2 } else { 1 }).copied());
        later.extend(hall.copied());
    }
    let mut rooms: Vec<_> = furnished.to_vec();
    rooms.sort_by_key(|&(level, i)| {
        !matches!(
            plans[level].rooms[i].spec.kind,
            RoomKind::Cinema | RoomKind::Aquarium
        )
    });
    // The lamps of each room, then the same with its extra fill.
    let sets: Vec<[Vec<Light>; 2]> = rooms
        .iter()
        .map(|&r| {
            let mine = all.iter().filter(|l| l.within(r.0, floor(r)));
            let whole: Vec<_> = mine.copied().collect();
            [whole.iter().filter(|l| !extra(l)).copied().collect(), whole]
        })
        .collect();
    let single = |&r: &(usize, usize)| {
        let [x, y] = floor(r).center();
        Light {
            at: world([x, y, r.0 as f32 * WALL_HEIGHT + 1.86]),
            color: WARM,
            range: 2.10,
            power: 178.,
            gain: 1.,
            mood: None,
        }
    };
    let mut chosen: Vec<Vec<Light>> = rooms.iter().map(|r| vec![single(r)]).collect();
    first.truncate(LIMIT);
    chosen.truncate(LIMIT - first.len());
    let mut spare = LIMIT - first.len() - chosen.len();
    for step in 0..2 {
        for (now, set) in chosen.iter_mut().zip(&sets) {
            let next = &set[step];
            if !next.is_empty() && next.len() <= now.len() + spare {
                spare = spare + now.len() - next.len();
                now.clone_from(next);
            }
        }
    }
    later.truncate(spare);
    first.extend(chosen.into_iter().flatten());
    first.extend(later);
    first
}

/// One warm lamp in the middle of each flight. If the house has its `most`
/// already, the nearest hall lamp of that floor moves there.
pub(super) fn stairs(lamps: &mut Vec<Light>, plans: &[Plan], shafts: &[Shaft], most: usize) {
    for (level, shaft) in shafts.iter().enumerate() {
        let [v, z] = shaft.size().lamp;
        let [x, y] = shaft.point(0., v);
        let base = level as f32 * WALL_HEIGHT;
        let lamp = Light {
            at: world([x, y, base + z]),
            color: STAIR_WASH,
            range: 1.64,
            power: TURN_POWER,
            gain: 1.,
            mood: None,
        };
        if lamps.len() < most {
            lamps.push(lamp);
            continue;
        }
        let plan = &plans[level];
        let far = |l: &Light| super::super::dist(l.at, lamp.at);
        let hall = |l: &&mut Light| {
            l.color != STAIR_WASH
                && l.within(level, plan.house)
                && !plan.rooms.iter().any(|r| l.within(level, r.floor))
        };
        let nearest = lamps
            .iter_mut()
            .filter(hall)
            .min_by(|a, b| far(a).total_cmp(&far(b)));
        if let Some(old) = nearest {
            *old = lamp;
        }
    }
}

/// The lamps of a house of up to `most`, with the wall tanks it really has.
pub(super) fn planned(
    plans: &[Plan],
    most: usize,
    tank: impl Fn(usize, usize) -> Option<reef::Display>,
) -> Vec<Light> {
    let mut out = Vec::with_capacity(LIMIT);
    let suite = plans.len() == 3 && super::stair::pair::suite().is_ok_and(|p| plans == p);
    let seated = plans.len() == 2 && super::garden_seats(&plans[1]).is_some();
    let mut add = |level: usize, [x, y]: [f32; 2], z: f32, color, range: f32, power| {
        // These lights have a spherical range. Stop the beam before it
        // reaches the next floor, particularly the pool of blue at the tank.
        if out.len() < most && z + range < WALL_HEIGHT && z > 0. && range > 0. {
            out.push(Light {
                at: world([x, y, level as f32 * WALL_HEIGHT + z]),
                color,
                range,
                power,
                gain: 1.,
                mood: None,
            });
        }
    };

    // Reserve the route through the house first. The paired stairs flank
    // the central 1.22 m passage. Move the rear lamps to the actual runner
    // feet and seating in the measured suite, keeping the same light count.
    for (level, plan) in plans.iter().enumerate() {
        let hall = |xy| {
            inside(plan.house, xy, 0.65)
                && !plan.rooms.iter().any(|room| inside(room.floor, xy, -0.5))
        };
        let near = plan.house.min[1];
        if level == 0
            && let Some(front) = plan
                .doors
                .iter()
                .find(|d| matches!(d.entrance, Entrance::Front(_)))
        {
            for x in [front.span.low - 0.75, front.span.high + 0.75] {
                let xy = [x, front.span.at + 1.05];
                if hall(xy) {
                    let (color, power) = if seated { (GLOW, 700.) } else { (AMBER, 128.) };
                    add(level, xy, 1.76, color, 1.85, power);
                }
            }
        }
        if seated {
            // One pool just inside each wide street bay, on both floors.
            // It takes in the floor, the ceiling and the piers beside it.
            for x in [-8.5, 8.5] {
                if hall([x, near + 1.30]) {
                    add(level, [x, near + 1.30], 1.90, GLOW, 2.05, 1400.);
                }
            }
        }
        for distance in [1.75, 4.55, 7.25, 10.05, 12.85] {
            // Two of these slots went to the windows on this floor.
            if seated && level == 0 && matches!(distance, 4.55 | 10.05) {
                continue;
            }
            // The upper exit already has a lamp at [1.60, 2.60].
            // Reserve its overlapping hall lamp for the darker turn below.
            if suite && level == 2 && distance == 1.75 {
                continue;
            }
            if suite && level < 2 && distance == 10.05 {
                // Carry the light from the woven incline onto the landing.
                // The last metre past the runner includes the turn at y=10.35.
                let xy = [if level == 0 { -1.60 } else { 1.60 }, 9.59];
                if hall(xy) {
                    add(level, xy, 1.82, STAIR_WASH, 2.105, TURN_POWER);
                }
                continue;
            }
            if suite && distance == 12.85 {
                let xy = match level {
                    0 => [-5.65, 9.25],
                    // Graze the sculpture and its stone backing from the side.
                    1 => [0.40, 12.85],
                    _ => [1.60, 2.60],
                };
                if hall(xy) {
                    add(level, xy, 1.85, WARM, 2.13, 220.);
                }
                continue;
            }
            let xy = [LANDING.center()[0], near + distance];
            if hall(xy) {
                let power = if distance == 1.75 || distance == 10.05 {
                    225.
                } else {
                    142.
                };
                add(level, xy, 1.85, WARM, 2.13, power);
            }
        }
    }

    // Give the cinema and aquarium their own light before spending any
    // remaining capacity on general fill. Local +v faces away from the door.
    let mut sideboards = [None; LIMIT * 2];
    let mut washes = [None; LIMIT * 2];
    let mut wide_tank = false;
    for feature in [true, false] {
        for (level, plan) in plans.iter().enumerate() {
            for (i, room) in plan.rooms.iter().enumerate() {
                let kind = room.spec.kind;
                if kind == RoomKind::Empty
                    || feature != matches!(kind, RoomKind::Cinema | RoomKind::Aquarium)
                {
                    continue;
                }
                let Some((axis, sign)) = room.inward(plan) else {
                    continue;
                };
                let floor = room.floor;
                let half = |i: usize| (floor.max[i] - floor.min[i]) * 0.5;
                let (rear, side) = (half(axis), half(1 - axis));
                let position = |u: f32, v: f32| {
                    let mut xy = floor.center();
                    xy[axis] += sign * v;
                    xy[1 - axis] += if axis == 0 { -sign * u } else { sign * u };
                    xy
                };
                let wall_tank = tank(level, i);
                // Put a pool on each side wall and the 3.505 m ceiling.
                // The light is high enough to clear the table and kept
                // back from the aquarium glass. Keep cinema light low.
                // Beside the daylight pair's tank this fill shone back from the
                // glass as two warm points, so that room lives off the tank.
                let dark = seated && kind == RoomKind::Aquarium;
                if !suite
                    && !dark
                    && let Some(slot) = washes.iter_mut().find(|p| p.is_none())
                {
                    let u = (side - 1.15).max(0.50);
                    let v = match kind {
                        RoomKind::Aquarium if wall_tank.is_some() => {
                            let front = wall_tank.map_or(0., |d| d.tank.front());
                            (rear - front - 1.90).max(0.60 - rear)
                        }
                        RoomKind::Aquarium => (rear - 3.45).min(0.55).max(0.60 - rear),
                        RoomKind::Dining => -0.20,
                        RoomKind::Cinema => 0.60,
                        _ => 0.,
                    };
                    // In the measured pair the side-wall lights missed the
                    // actual cushions. Bring the pools in over the seats.
                    let (u, v) = match kind {
                        RoomKind::Dining if seated && level == 1 => (1.4, 0.15),
                        _ => (u, v),
                    };
                    let pair = [-u, u].map(|a| position(a, v));
                    if pair.iter().all(|&xy| inside(floor, xy, 0.60)) {
                        let priority = matches!(kind, RoomKind::Aquarium | RoomKind::Dining);
                        let power = if kind == RoomKind::Cinema {
                            420.
                        } else if side < 2. {
                            620.
                        } else {
                            1100.
                        };
                        *slot = Some((priority, level, pair, power));
                    }
                }
                let mut lamp = |u, v, z, color, range, power| {
                    let xy = position(u, v);
                    if inside(floor, xy, 0.60) {
                        add(level, xy, z, color, range, power);
                    }
                };
                if let Some(d) = wall_tank {
                    wide_tank = true;
                    let half = d.tank.span() * 0.5;
                    if seated && level == 1 {
                        // Three pale lamps along the top of the water, over
                        // the fish and the sand. They cast no shadow, so
                        // right behind the frame they would burn a patch
                        // into the ceiling. Here their beams end in the
                        // canopy. Two blue ones wash the matte sheet, no
                        // stronger than the pale ones.
                        for u in [-0.6285, 0., 0.6285].map(|f| f * half) {
                            let v = rear - d.tank.front() + 1.25;
                            lamp(u, v, 2.05, SURF, 1.91, 3800.);
                        }
                        // Close together, they make one pool behind the fish.
                        for u in [-0.2873, 0.2873].map(|f| f * half) {
                            lamp(u, rear - 0.95, 2.20, DEPTH, 1.78, 3800.);
                        }
                        continue;
                    }
                    // The same height for the pale row along the top of the
                    // water, spread evenly over the whole case. The blue row
                    // behind the fish keeps as far from the sheet as its
                    // beams allow, so that it leaves no bright spots there.
                    let (front, rim) = (d.tank.front(), d.tank.rim());
                    let row = if half > 3. { 4 } else { 3 };
                    let along = |i: usize, end: f32| {
                        let end = half - end;
                        end * (2. * i as f32 / (row - 1) as f32 - 1.)
                    };
                    for i in 0..row {
                        let u = along(i, 1.03);
                        let range = (side - u.abs() + 0.30).min(1.91);
                        lamp(u, rear - front + 1.25, 2.05, SURF, range, 3800.);
                    }
                    // They end at the canopy, and in front of the case at
                    // the end walls.
                    let (out, z) = ((front * 0.42).min(1.20), rim - 1.);
                    let wall = side - half + 0.93;
                    let past = |gap: f32, most: f32| gap.hypot(most.max(0.));
                    let range = past(wall, front - 0.21 - out)
                        .min(past(CEILING - z, (front - 0.51 - out).min(wall - 0.01)))
                        .min(1.65);
                    for i in 0..row {
                        lamp(along(i, 0.93), rear - out, z, DEPTH, range, 3800.);
                    }
                    continue;
                }
                match kind {
                    RoomKind::Cinema if side >= 2.5 && rear >= 3. => {
                        // Amber pools on the outer ends of both sofa rows.
                        // Leave the projector screen a separate pale reflection.
                        for dir in [-1., 1.] {
                            lamp(
                                dir * (side - 0.95),
                                rear - rear.min(4.),
                                1.84,
                                AMBER,
                                2.06,
                                138.,
                            );
                        }
                        lamp(0., rear - 1.60, 1.85, SCREEN, 1.98, 110.);
                    }
                    RoomKind::Aquarium
                        if plans.len() == 2 && level == 1 && (rear, side) == (3., 2.) =>
                    {
                        // From the entrance, the polished wall reflected
                        // three pinpoints through the glass. Aim their
                        // reflections into the top frame. The wider, paler
                        // centre wash reaches across both ends of the school.
                        let glass = rear - 0.96;
                        for u in [-0.45, 0.45] {
                            lamp(u, glass + 0.14, 1.884, DEEP_BLUE, 1.39, 2180.);
                        }
                        lamp(0., glass - 0.16, 1.898, REEF, 1.59, 2100.);
                    }
                    RoomKind::Aquarium if side >= 2. && rear >= 2. => {
                        // Hide the points under the back of the top rim.
                        // Light the stone behind the fish without reflecting
                        // the sources in the middle of the viewing pane.
                        for u in [-0.64, 0.64] {
                            lamp(u, rear - 0.68, 1.80, WATER, 1.35, 220.);
                        }
                    }
                    RoomKind::Dining
                        if plans.len() == 2
                            && level == 1
                            && matches!((rear, side), (3., 2.5) | (4., 3.)) =>
                    {
                        // Widen the pools over the 3 × 1 m oak surface in
                        // the garden bay. Clear the serving domes and keep
                        // the footprint off the floor and chair feet.
                        let wide = rear == 4.;
                        for v in [-0.70, 0.70] {
                            if wide {
                                lamp(0., 0.15 + v, 1.55, WARM, 1.40, 2320.);
                            } else {
                                lamp(0., 0.15 + v, 1.25, WARM, 1.12, 1320.);
                            }
                        }
                        // Light the high red sculpture from the front.
                        // The large bay has no spare lamps for the console
                        // below, so one lower, wider pool covers both.
                        if wide {
                            lamp(0., rear - 1.16, 1.90, ART, 1.45, 2840.);
                        } else {
                            lamp(0., rear - 1.10, 2.37, ART, 0.93, 1850.);
                        }
                        // Save both flanks of the console for spare slots.
                        if let Some(pair) = sideboards.iter_mut().find(|p| p.is_none()) {
                            let (u, v, z, range, power) = if wide {
                                (0.48, 1.19, 1.32, 1.02, 2160.)
                            } else {
                                (0.44, 1.16, 1.43, 0.99, 1120.)
                            };
                            *pair = Some(([-u, u].map(|a| position(a, rear - v)), z, range, power));
                        }
                    }
                    RoomKind::Library if rear >= 2. => {
                        // Move the existing warm fill over the chair's right arm.
                        lamp(0.46, rear - Room::READING_INSET, 1.86, WARM, 2.10, 178.);
                    }
                    _ => lamp(0., 0., 1.86, WARM, 2.10, 178.),
                }
            }
        }
    }
    // Wash the dark lower section of each runner up to the sunlit turn.
    // Centre the beam on the stair. Both edges of the runner must
    // stay out of the last tenth of the falloff, even at the handoff.
    if suite {
        // From the top floor the strip of stone beyond the bottom
        // of the second flight is visible through the opening.
        add(1, [1.60, 12.10], 1.82, STAIR_WASH, 2.105, TURN_POWER);
        for (level, x) in [(0, -1.60), (1, 1.60)] {
            add(level, [x, 7.18], 2.04, STAIR_WASH, 1.95, TURN_POWER);
        }
    }
    // Only the measured two-storey dining room can request these.
    // Reserve the original lighting in every room before filling a pair.
    // The wall tank takes two more lamps. Give the seats their fill first.
    let fill = if wide_tank {
        2 * washes.iter().flatten().filter(|p| p.0).count()
    } else {
        0
    };
    let pairs = (most - out.len()).saturating_sub(fill) / 2;
    for (pair, z, range, power) in sideboards.into_iter().flatten().take(pairs) {
        out.extend(pair.map(|[x, y]| Light {
            at: world([x, y, WALL_HEIGHT + z]),
            color: ORCHID,
            range,
            power,
            gain: 1.,
            mood: None,
        }));
    }
    // The route and furnishings always keep their slots. Never light
    // only half a room or let a crowded plan dim the stair landings.
    // Over the seats the pools hang lower and spread wider.
    for first in [true, false] {
        let pairs = (most - out.len()) / 2;
        for &(_, level, pair, power) in washes.iter().flatten().filter(|p| p.0 == first).take(pairs)
        {
            let (height, radius) = if seated && level == 1 {
                (1.75, 2.05)
            } else {
                (BOUNCE_HEIGHT, BOUNCE_RADIUS)
            };
            out.extend(pair.map(|[x, y]| Light {
                at: world([x, y, level as f32 * WALL_HEIGHT + height]),
                color: BOUNCE,
                range: radius,
                power,
                gain: 1.,
                mood: None,
            }));
        }
    }
    out
}

/// Without a room pass for this many frames with script calls the lamps go out.
/// A pass comes every 0.1 s, so this is 0.75 s at 60 frames a second.
const LEASE: u32 = 45;

struct Scene {
    lamps: Vec<Light>,
    generation: u64,
    /// Frames since the last room pass.
    age: u32,
    /// Whether they went out because no pass came.
    out: bool,
    /// When to read the hour again, in milliseconds.
    next_clock: u64,
    /// When to log again, after a frame without lamps and anyway.
    next_log: [u64; 2],
    exposure: f32,
    tally: Tally,
    /// The last lamp while it shines at another place.
    lent: Option<Light>,
}

/// The frames of the title while a house has lamps.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Tally {
    lit: u64,
    /// Without a lamp because no script call came, and most of these in a row.
    dark: u64,
    row: u32,
    /// Lit more than once.
    twice: u64,
    /// Without a lamp because no room pass came.
    away: u64,
    /// Lit, but without one of the usual reads. See `movement_reads`.
    rare: u64,
    /// Script calls while the lamps were on.
    calls: u64,
}

impl Tally {
    fn line(&self) -> String {
        let Self {
            lit,
            dark,
            row,
            twice,
            away,
            rare,
            calls,
        } = self;
        let all = lit + dark;
        let share = 100. * *dark as f64 / all.max(1) as f64;
        format!(
            "{all} frames, {dark} without a lamp ({share:.2} %, at most {row} in a row), {twice} with the lamps twice, {rare} without a usual read, {} calls a frame, {away} more without a room pass",
            calls / (*lit).max(1)
        )
    }
}

/// A lamp of a script lasts one frame of the title, and only a script can give
/// it out. The first call of any script in a frame does that. The title numbers
/// its frames, and that number decides. A clock cannot: the last call of one
/// frame and the first of the next may come in the same millisecond.
struct Lighting {
    scene: Option<Scene>,
    /// The last frame which had its lamps. It outlives a scene, so that a frame
    /// in which the house changes is not lit twice.
    given: Option<u32>,
    /// The last frame in which lamps were really drawn.
    drawn: Option<u32>,
}

/// What is due at a call.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Due {
    Nothing,
    Lamps {
        /// Whether to read the hour.
        clock: bool,
        /// Whether to log how many frames had lamps.
        log: bool,
    },
    /// Nothing until the next room pass.
    Out,
}

impl Lighting {
    /// At a script call. `usual` says whether the last lit frame had one of the
    /// usual reads, `save` is the current save or None while there is none.
    fn turn(&mut self, now: u64, frame: u32, usual: bool, save: Option<u64>) -> Due {
        let Some(s) = self.scene.as_mut() else {
            return Due::Nothing;
        };
        if self.given == Some(frame) || save != Some(s.generation) {
            return Due::Nothing;
        }
        if s.age >= LEASE {
            s.out = true;
            return Due::Out;
        }
        s.age += 1;
        // Frames before the first lit one of a house are not missing, nor is
        // anything when the title begins to count anew.
        let last = self.given.replace(frame).filter(|_| s.tally.lit > 0);
        let missed = last.map_or(0, |l| (frame.wrapping_sub(l) as i32 - 1).max(0) as u32);
        let t = &mut s.tally;
        t.rare += u64::from(last.is_some() && !usual);
        t.lit += 1;
        if std::mem::take(&mut s.out) {
            t.away += u64::from(missed);
        } else {
            t.dark += u64::from(missed);
            t.row = t.row.max(missed);
        }
        let clock = now >= s.next_clock;
        if clock {
            s.next_clock = now + 1000;
        }
        let [gap, minute] = s.next_log;
        let log = missed > 0 && now >= gap || now >= minute;
        if log {
            s.next_log = [now + 1000, now + 60_000];
        }
        Due::Lamps { clock, log }
    }

    /// The lamps are drawn in this frame.
    fn draws(&mut self, frame: u32) {
        let again = self.drawn.replace(frame) == Some(frame);
        if let Some(s) = self.scene.as_mut().filter(|_| again) {
            s.tally.twice += 1;
        }
    }

    /// Another house, or none. Returns the one before.
    fn change(&mut self, scene: Option<Scene>) -> Option<Scene> {
        std::mem::replace(&mut self.scene, scene)
    }
}

impl Scene {
    fn new(lamps: Vec<Light>, generation: u64, now: u64) -> Self {
        Self {
            lamps,
            generation,
            age: 0,
            out: false,
            next_clock: now,
            next_log: [now, now + 60_000],
            exposure: 0.35,
            tally: Tally::default(),
            lent: None,
        }
    }

    fn lend(&mut self, at: Option<Point>) {
        let Some(last) = self.lamps.last_mut() else {
            return;
        };
        if let Some(at) = at {
            self.lent.get_or_insert(*last);
            *last = Light::new(at, WARM, 5., 460.);
        } else if let Some(own) = self.lent.take() {
            *last = own;
        }
    }

    fn follow(&mut self, [x, y, z]: Point) {
        self.age = 0;
        // Keep an actor crossing a lamp out of its brightest core.
        // The native pivot is about 1.05 m above the walking surface.
        // Sample on the room scan, not for every render callback.
        for lamp in &mut self.lamps {
            let [a, b, c] = lamp.at;
            let distance2 = (a - x).powi(2) + (b - y).powi(2) + (c - (z + 0.6)).powi(2);
            let [near, deep, least] = if lamp.is_wide() {
                [0.25, 3.75, 0.30]
            } else {
                [0.09, 1.60, 0.15]
            };
            let t = ((distance2 - near) / deep).clamp(0., 1.);
            lamp.gain = least + (1. - least) * t * t * (3. - 2. * t);
        }
    }
}

static ACTIVE: Mutex<Lighting> = Mutex::new(Lighting {
    scene: None,
    given: None,
    drawn: None,
});

/// `Lighting::given`, for the many calls after the first of a frame.
static GIVEN: AtomicU64 = AtomicU64::new(u64::MAX);
/// Whether that frame had a usual read.
static USUAL: AtomicBool = AtomicBool::new(false);
/// Calls since the lamps were last given out.
static CALLS: AtomicU64 = AtomicU64::new(0);

fn ended(old: Option<Scene>) {
    if let Some(s) = old {
        let (n, tally) = (s.lamps.len(), s.tally.line());
        tracing::info!("mansion trial: lighting {n} sources, {tally}");
    }
}

pub(super) fn activate(lamps: Vec<Light>, generation: u64, now: u64) {
    if lamps.is_empty() || !crate::modsave::ready() || generation != crate::modsave::generation() {
        return;
    }
    let scene = Some(Scene::new(lamps, generation, now));
    let old = {
        let mut state = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
        state.change(scene)
    };
    ended(old);
    gallery::mansion_lights(true);
}

/// A stalled room scan must not leave lights drawing indefinitely.
pub(super) fn refresh(pos: Point) {
    if let Ok(mut state) = ACTIVE.try_lock()
        && let Some(s) = state.scene.as_mut()
    {
        // The frame before may have cleared the bit.
        gallery::mansion_lights(true);
        s.follow(pos);
    }
}

/// For a test beside the house: its last lamp lights a room at this place in
/// the world, and with None its own place again. False without a lit house.
pub(in super::super) fn lend(at: Option<Point>) -> bool {
    let mut state = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
    state.scene.as_mut().map(|s| s.lend(at)).is_some()
}

pub(super) fn clear() {
    gallery::mansion_lights(false);
    let mut state = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
    let old = state.change(None);
    drop(state);
    ended(old);
}

/// `usual` says whether the call is one of the reads which most frames have.
///
/// # Safety
/// Only on the title's script thread, inside a script call or right after it.
pub(in super::super) unsafe fn frame(image: usize, usual: bool) {
    let counter = image + stretch::GET_FRAME_COUNT;
    let light = image + gallery::LIGHT;
    if light == 0 || counter == 0 {
        return;
    }
    // Reads one number of the title, which is cheaper than a clock.
    let id = unsafe { call(counter, &[])[0] as u32 };
    // Only this thread writes these three.
    CALLS.store(CALLS.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
    if GIVEN.load(Ordering::Relaxed) == u64::from(id) {
        if usual {
            USUAL.store(true, Ordering::Relaxed);
        }
        return;
    }
    let Some(start) = STARTED.get() else { return };
    let Ok(mut state) = ACTIVE.try_lock() else {
        return;
    };
    let now = start.elapsed().as_millis() as u64;
    let save = crate::modsave::ready().then(crate::modsave::generation);
    let (clock, log) = match state.turn(now, id, USUAL.load(Ordering::Relaxed), save) {
        Due::Nothing => return,
        Due::Lamps { clock, log } => (clock, log),
        Due::Out => {
            // Stop the callbacks until a live room pass resumes.
            gallery::mansion_lights(false);
            drop(state);
            tracing::info!("mansion trial: lamps out at frame {id}, no room pass");
            return;
        }
    };
    GIVEN.store(id.into(), Ordering::Relaxed);
    USUAL.store(usual, Ordering::Relaxed);
    state.draws(id);
    let Some(s) = state.scene.as_mut() else {
        return;
    };
    s.tally.calls += CALLS.swap(0, Ordering::Relaxed);
    if clock {
        s.exposure = unsafe { gallery::daylight(image) };
    }
    for lamp in &s.lamps {
        let q = place(lamp.at);
        let ([r, g, b], power) = lamp.shown(s.exposure);
        unsafe {
            call(
                light,
                &[
                    q[0],
                    q[1],
                    r,
                    g,
                    b,
                    u64::from(lamp.range.to_bits()),
                    u64::from(power.to_bits()),
                ],
            );
        }
    }
    if log {
        let line = s.tally.line();
        drop(state);
        tracing::info!("mansion trial: lamps until frame {id}: {line}");
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::mansionplan::{
        Design, RoomDoor,
        edit::{Edge, Layout},
        stair,
    };
    use super::*;

    /// What a stone sends back decides how much light it gets, up to what pale
    /// furniture on a dark floor can take.
    #[test]
    fn white_stone_gets_less_light_than_travertine() {
        let more = [Stone::Plaster, Stone::Pale, Stone::Pale84, Stone::Grey].map(more_on);
        for (more, by) in more.into_iter().zip([1., 1.6, 1.6, 1.6]) {
            assert!((more - by).abs() < 0.001, "{more}");
        }
        let plan = Design::default().plan().unwrap();
        let mut faces = Faces {
            halls: [Stone::Pale; 2],
            rooms: vec![vec![[Stone::Grey, Stone::Plaster]; plan.rooms.len()]],
            posts: false,
        };
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 0.001);
        let inside = plan.rooms[0].floor.center();
        assert!(near(faces.more(&plan, 0, inside), [1., 1.6, 1.6]));
        let hall = plan.halls[0].center();
        assert!(near(faces.more(&plan, 0, hall), [1.6; 3]));
        // The white posts of a classic house stand at its outside walls.
        faces.posts = true;
        assert!(near(faces.more(&plan, 0, hall), [1.6, 1.6, 1.]));
        let [x, y] = plan.house.center();
        let [a, b] = [plan.house.min, plan.house.max];
        assert!(is_outer(&plan, [a[0] + 0.1, y], [1., 0.]));
        assert!(is_outer(&plan, [x, b[1] - 0.1], [0., -1.]));
        assert!(!is_outer(&plan, [x, y], [1., 0.]) && !is_outer(&plan, [x, y], [0., 1.]));
    }

    #[test]
    fn a_lent_lamp_comes_back_as_it_was() {
        let own = |x: f32| Light::new([x, 2., 3.], AMBER, 1.5, 100.);
        let mut s = Scene::new(vec![own(1.), own(2.)], 1, 0);
        s.lend(None);
        s.lend(Some([50., 60., 70.]));
        s.lend(Some([51., 60., 70.]));
        assert_eq!((s.lamps.len(), s.lamps[0]), (2, own(1.)));
        assert_eq!(s.lamps[1].at, [51., 60., 70.]);
        assert!(s.lamps[1].is_wide());
        s.lend(None);
        assert_eq!(s.lamps, [own(1.), own(2.)]);
    }

    #[test]
    fn paired_lights_trace_the_actual_entry_aisle_seats_and_tank() {
        let plans = stair::pair::suite().unwrap();
        let saved = plans.clone();
        let lamps = layout(&plans);
        assert_eq!(plans, saved);
        assert_eq!(lamps.len(), 24);
        let at = |color, p| lamps.iter().any(|l| l.color == color && l.at == world(p));
        for x in [-2., 2.] {
            assert!(at(AMBER, [x, 1.05, 1.76]));
        }
        for i in 0..3 {
            let z = 1.85 + i as f32 * WALL_HEIGHT;
            for y in [1.75, 4.55, 7.25] {
                assert_eq!(at(WARM, [0., y, z]), i != 2 || y != 1.75);
            }
        }
        assert!(at(STAIR_WASH, [-1.60, 9.59, 1.82]));
        assert!(at(STAIR_WASH, [1.60, 9.59, 5.82]));
        assert!(at(WARM, [0., 10.05, 9.85]));
        assert!(at(WARM, [-5.65, 9.25, 1.85]));
        assert!(at(WARM, [0.40, 12.85, 5.85]));
        assert!(at(STAIR_WASH, [1.60, 12.10, 5.82]));
        assert!(at(WARM, [1.6, 2.60, 9.85]));
        assert!(at(STAIR_WASH, [-1.60, 7.18, 2.04]));
        assert!(at(STAIR_WASH, [1.60, 7.18, 6.04]));
        assert!(at(AMBER, [-8., 4.95, 5.84]));
        assert!(at(AMBER, [-8., 9.05, 5.84]));
        assert!(at(SCREEN, [-10.4, 7., 5.85]));
        assert!(at(WATER, [-7.32, 5.36, 9.80]));
        assert!(at(WATER, [-7.32, 6.64, 9.80]));
        for (i, lamp) in lamps.iter().enumerate() {
            let z = (lamp.at[2] - super::super::ORIGIN[2]) % WALL_HEIGHT;
            assert!(z + lamp.range < WALL_HEIGHT);
            assert!(z - lamp.range >= -0.29);
            assert!(lamp.at.into_iter().all(f32::is_finite));
            if lamp.color == STAIR_WASH {
                assert_eq!(lamp.power, TURN_POWER);
            } else {
                assert!((0. ..=225.).contains(&lamp.power));
            }
            assert!(lamps[..i].iter().all(|other| lamp.at != other.at));
        }
    }

    #[test]
    fn stair_lights_reach_both_sides_of_the_runner_below_the_opening() {
        let plans = stair::pair::suite().unwrap();
        let lamps = layout(&plans);
        for flight in stair::pair::build(&plans).unwrap().flights {
            let [x, _, base] = flight.entry;
            let foot = lamps
                .iter()
                .find(|l| l.at == world([x, 9.59, base + 1.82]))
                .unwrap();
            let end = flight.opening.min[1] + flight.run;
            for sample in 0..=12 {
                let y = end + (flight.entry[1] - end) * sample as f32 / 12.;
                for side in [-0.51, 0.51] {
                    let tile = world([x + side, y, base + 0.024]);
                    let d2: f32 = (0..3).map(|i| (tile[i] - foot.at[i]).powi(2)).sum();
                    assert!(d2 < (foot.range * 0.96).powi(2));
                }
            }
            for offset in [-0.51, 0., 0.51] {
                let target = world([x + offset, end, base + 0.024]);
                let d2: f32 = (0..3).map(|i| (target[i] - foot.at[i]).powi(2)).sum();
                assert!(d2 < (foot.range - 0.08).powi(2));
            }
            let lamp = lamps
                .iter()
                .find(|l| l.at == world([x, 7.18, base + 2.04]))
                .unwrap();
            assert!(lamp.at[2] - lamp.range > world(flight.entry)[2]);
            assert!(lamp.at[2] + lamp.range < world(flight.exit)[2]);
            for step in 0..=40 {
                let y = 5.60 + (end - 5.60) * step as f32 / 40.;
                for offset in [-0.51, 0.51] {
                    let edge = world([x + offset, y, flight.height(y) + 0.024]);
                    assert!([lamp, foot].iter().any(|l| {
                        let d2: f32 = (0..3).map(|i| (edge[i] - l.at[i]).powi(2)).sum();
                        d2 < (0.90 * l.range).powi(2)
                    }));
                }
            }
            for y in [5.60, flight.opening.max[1], 8.35] {
                for side in [-0.51, 0.51] {
                    let edge = world([x + side, y, flight.height(y) + 0.024]);
                    let d2: f32 = (0..3).map(|i| (edge[i] - lamp.at[i]).powi(2)).sum();
                    assert!(d2 < lamp.range.powi(2));
                }
            }
        }
    }

    #[test]
    fn stair_turn_washes_the_visible_floor_beyond_the_lower_end() {
        let lamps = layout(&stair::pair::suite().unwrap());
        let lamp = lamps
            .iter()
            .find(|l| l.at == world([1.60, 12.10, 5.82]))
            .unwrap();
        for y in [11.65, 12.10, 12.55] {
            for x in [1.1, 1.6, 2.1] {
                let tile = world([x, y, 4.024]);
                let d2: f32 = (0..3).map(|i| (tile[i] - lamp.at[i]).powi(2)).sum();
                assert!(d2 < (lamp.range * 0.93).powi(2));
            }
        }
    }

    #[test]
    fn covered_rooms_light_the_visible_side_and_keep_every_beam_on_the_floor() {
        let d = Design::default();
        let mut drawing = Layout::blank(28, 18, d.garage);
        let ground = drawing.plan().unwrap();
        drawing.upstairs = true;
        let mut room = Layout::from_design(&d).unwrap().rooms[0];
        room.offset_m = 0.;
        room.room.spec.door = RoomDoor::Single;
        for (edge, axis, sign) in [
            (Edge::Right, 0, -1.),
            (Edge::Left, 0, 1.),
            (Edge::Front, 1, 1.),
            (Edge::Rear, 1, -1.),
        ] {
            room.door_edge = edge;
            for (kind, width, depth) in [
                (RoomKind::Aquarium, 4., 6.),
                (RoomKind::Dining, 5., 6.),
                (RoomKind::Dining, 6., 8.),
            ] {
                room.room.spec.kind = kind;
                let [w, h] = if axis == 0 {
                    [depth, width]
                } else {
                    [width, depth]
                };
                room.room.floor = Rect::between([-11., 4.], [-11. + w, 4. + h]);
                let rear = depth * 0.5;
                let shift = rear - 3.;
                drawing.rooms = vec![room];
                let plan = drawing.plan().unwrap();
                let lamps = layout(&[ground.clone(), plan]);
                let bright: Vec<_> = lamps
                    .iter()
                    .filter(|l| l.power > 225. && l.color != BOUNCE)
                    .collect();
                assert_eq!(bright.len(), if kind == RoomKind::Dining { 5 } else { 3 });
                let [x, y] = room.room.floor.center();
                let center = world([x, y, WALL_HEIGHT]);
                let washes: Vec<_> = lamps.iter().filter(|l| l.color == BOUNCE).collect();
                assert_eq!(washes.len(), 2);
                for (l, dir) in washes.into_iter().zip([-1., 1.]) {
                    let [dx, dy, z] = std::array::from_fn(|j| l.at[j] - center[j]);
                    let (u, v) = if axis == 0 {
                        (-sign * dy, sign * dx)
                    } else {
                        (sign * dx, sign * dy)
                    };
                    let distance = |a: f32, b: f32, h: f32| (u - a).hypot(v - b).hypot(z - h);
                    assert!(z + l.range < WALL_HEIGHT && z > l.range);
                    assert!(l.intensity(1.) > 1000. && l.intensity(0.14) < 32.);
                    for h in [1.20, 2.16, 3.12] {
                        assert!(distance(dir * width / 2., v, h) < 0.86 * l.range);
                    }
                    assert!(distance(u, v, 3.505) < 0.80 * l.range);
                    if kind == RoomKind::Aquarium {
                        assert!(v + l.range < rear - 0.96 - 0.167 * 3.25);
                    } else {
                        assert!(distance(0., 0.15, 0.95) > l.range);
                        assert!(distance(0., 2.33 + shift, 2.37) > l.range);
                        assert!(distance(0., v, 0.768) > l.range);
                    }
                }
                let mut reach = [false; 3];
                for (i, l) in bright.into_iter().enumerate() {
                    let [dx, dy, z] = std::array::from_fn(|j| l.at[j] - center[j]);
                    let (u, v) = if axis == 0 {
                        (-sign * dy, sign * dx)
                    } else {
                        (sign * dx, sign * dy)
                    };
                    assert!(z + l.range < 3.50 && z - l.range > 0.10);
                    assert!(l.intensity(1.) > 1000. && l.intensity(0.14) < 32.);
                    let hits =
                        |a: f32, b: f32, h: f32| (u - a).hypot(v - b).hypot(z - h) < 0.90 * l.range;
                    if kind == RoomKind::Aquarium {
                        // View 25 cm inside the door, h=1.55. Mirror the
                        // source in the rear stone, then intersect the ray
                        // with the front glass. The measured top trim spans
                        // 1.74 to 1.85 m. Include both upright panel offsets.
                        let glass = rear - 0.96;
                        let rel = v - glass;
                        assert!(rel.abs() < 0.20 && (1.86..1.94).contains(&z));
                        assert!(u.abs() + l.range < width * 0.5 - 0.15);
                        let camera = -rear + 0.25;
                        for wall in [rear - 0.15, rear - 0.13] {
                            let t = (glass - 0.167 * 3.25 - camera) / (2. * wall - v - camera);
                            let reflected = 1.55 + (z - 1.55) * t;
                            assert!((1.76..1.81).contains(&reflected));
                            assert!(u.abs() * t < 0.98);
                        }
                        if i < 2 {
                            assert_eq!(l.color, DEEP_BLUE);
                            assert!((u - [-0.45, 0.45][i]).abs() < 0.001);
                            assert!(
                                rel > 0.
                                    && hits(if i == 0 { -0.60 } else { 0.57 }, rear - 0.14, 1.05)
                                    && hits(0., rear - 0.14, 1.05)
                            );
                        } else {
                            assert_eq!(l.color, REEF);
                            assert!(rel < 0. && u.abs() < 0.001);
                            for (j, (a, b, h)) in
                                [(-0.60, 1.98, 1.448), (0., 2.16, 1.268), (0.57, 1.96, 1.528)]
                                    .into_iter()
                                    .enumerate()
                            {
                                reach[j] = b + shift > v && hits(a, b + shift, h);
                            }
                        }
                    } else if i < 2 {
                        assert_eq!(l.color, WARM);
                        assert!(u.abs() < 0.001 && hits(0., 0.15, 0.768));
                        if rear == 4. {
                            assert!((1.50..1.60).contains(&z) && v - l.range > -2.);
                            assert!(l.power >= 2200.);
                            // A covered setting on either side of each pair
                            // of chairs, plus the full width of the table.
                            let end = if i == 0 { -1. } else { 1. };
                            for side in [-1., 1.] {
                                assert!(hits(side * 0.26, 0.15 + end * 0.78, 0.768 + 0.187405));
                                assert!(hits(side * 0.5, 0.15 + end * 1.50, 0.768));
                            }
                        } else {
                            assert!((z - 0.768).abs() < 0.50 && v - l.range > -1.70);
                        }
                        assert!(0.55_f32.hypot(z - 0.25) > l.range);
                        reach[i] = hits(0., if i == 0 { -1.35 } else { 1.65 }, 0.768);
                    } else if i == 2 {
                        assert_eq!(l.color, ART);
                        assert!(u.abs() < 0.001);
                        if rear == 4. {
                            // From the sculpture's head to the full length
                            // of the console top, 0.98 m above the floor.
                            assert!([-0.75, 0., 0.75].iter().all(|&a| hits(a, 3.20, 0.98)));
                        } else {
                            assert!(v + l.range < rear - 0.15);
                        }
                        reach[2] = hits(0., 2.52 + shift, 2.89) && hits(0., 2.33 + shift, 1.74);
                        if rear == 4. {
                            assert!(l.power >= 2750. && hits(0., 3.52, 2.89623));
                        }
                    } else {
                        assert_eq!(l.color, ORCHID);
                        let flower = if i == 3 { -0.60 } else { 0.60 };
                        assert!(v + l.range < rear - 0.15 && u * flower > 0.);
                        assert!(hits(flower, 2.52 + shift, 1.) && hits(flower, 2.52 + shift, 1.59));
                        assert!(hits(0., 2.33 + shift, 1.));
                        if rear == 4. {
                            assert!(l.power >= 2000. && hits(flower, 3.262, 0.64));
                        }
                    }
                }
                assert!(reach.into_iter().all(|hit| hit));
            }
        }
    }

    #[test]
    fn daylight_pair_keeps_its_route_and_fills_the_wall_tank() {
        let d = Design::default();
        let mut drawing = Layout::blank(28, 18, d.garage);
        let ground = drawing.plan().unwrap();
        drawing.upstairs = true;
        let template = Layout::from_design(&d).unwrap();
        for (x, kind, edge) in [
            (-14., RoomKind::Aquarium, Edge::Right),
            (6., RoomKind::Dining, Edge::Left),
        ] {
            let mut bay = template.rooms[drawing.rooms.len()];
            bay.room.floor = Rect::between([x, 12.], [x + 8., 18.]);
            bay.room.spec.kind = kind;
            bay.room.spec.door = RoomDoor::Double;
            bay.door_edge = edge;
            bay.offset_m = 0.;
            drawing.rooms.push(bay);
        }
        let lamps = layout(&[ground, drawing.plan().unwrap()]);
        assert_eq!(lamps.len(), LIMIT);
        // Two of the four fills and two hall lamps moved to the windows.
        assert_eq!(lamps.iter().filter(|l| l.color == BOUNCE).count(), 2);
        assert_eq!(lamps.iter().filter(|l| l.power <= 225.).count(), 8);
        assert_eq!(lamps.iter().filter(|l| l.color == GLOW).count(), 6);
        for (color, target) in [
            (SURF, [-12.19934, 13.25, 6.05]),
            (SURF, [-12.19934, 15., 6.05]),
            (SURF, [-12.19934, 16.75, 6.05]),
            (DEPTH, [-13.05, 14.20, 6.20]),
            (DEPTH, [-13.05, 15.80, 6.20]),
            (GLOW, [-2., 1.05, 1.76]),
            (GLOW, [2., 1.05, 1.76]),
            (GLOW, [-8.5, 1.30, 1.90]),
            (GLOW, [8.5, 1.30, 1.90]),
            (GLOW, [-8.5, 1.30, 5.90]),
            (GLOW, [8.5, 1.30, 5.90]),
            (BOUNCE, [10.15, 13.60, 5.75]),
            (BOUNCE, [10.15, 16.40, 5.75]),
            (WARM, [9.45, 15., 5.55]),
            (WARM, [10.85, 15., 5.55]),
            (ART, [12.84, 15., 5.90]),
        ] {
            let p = world(target);
            assert!(
                lamps.iter().any(|l| {
                    l.color == color && (0..3).all(|j| (l.at[j] - p[j]).abs() < 0.001)
                })
            );
        }
        assert!(!lamps.iter().any(|l| l.color == ORCHID));
        // The tank and the street windows keep 40 % of their daylight. All
        // other lamps go down.
        for l in &lamps {
            if [SURF, DEPTH, SEA, GLOW].contains(&l.color) {
                let share = l.intensity(0.14) / l.intensity(1.);
                assert!((share - 0.40).abs() < 0.001, "{share}");
                assert!((l.intensity(0.) - 0.4 * l.power).abs() < 0.01);
                assert!(l.intensity(0.8) >= l.intensity(0.14));
            } else {
                assert!(l.intensity(0.14) < 32. && l.intensity(0.) == 0.);
            }
        }
        // Every pale lamp ends above the floor. Where its beam meets the
        // finished ceiling, it stays behind the front of the case.
        for l in lamps.iter().filter(|l| l.color == SURF) {
            let z = l.at[2] - super::super::ORIGIN[2] - WALL_HEIGHT;
            let out = l.at[0] - super::super::ORIGIN[0] + 14.;
            let pool = (l.range.powi(2) - (3.505 - z).powi(2)).sqrt();
            assert!(z > l.range && out + pool < 3.0507 && z + l.range < WALL_HEIGHT);
        }
        // Dining chairs and the floor under each light. A
        // beam must stop in the slab, above its -0.441 m face.
        let fill = lamps.iter().filter(|l| l.color == BOUNCE);
        for lamp in fill.clone() {
            let z = lamp.at[2] - super::super::ORIGIN[2] - WALL_HEIGHT;
            assert!(z + lamp.range < WALL_HEIGHT);
            assert!((-0.4..0.).contains(&(z - lamp.range)));
        }
        for side in [-1., 1.] {
            for (x, y) in [(9.37, 0.91), (10.93, 0.91)] {
                let seat = world([x, 15. + side * y, WALL_HEIGHT + 0.45]);
                assert!(fill.clone().any(|lamp| {
                    let d2: f32 = (0..3).map(|i| (seat[i] - lamp.at[i]).powi(2)).sum();
                    d2 < (0.8 * lamp.range).powi(2)
                }));
            }
        }
    }

    #[test]
    fn wall_tank_is_lit_from_end_to_end_inside_the_glass() {
        let d = Design::default();
        let mut drawing = Layout::blank(28, 18, d.garage);
        let mut room = Layout::from_design(&d).unwrap().rooms[0];
        room.offset_m = 0.;
        room.room.spec.kind = RoomKind::Aquarium;
        room.room.spec.door = RoomDoor::Single;
        for edge in [Edge::Front, Edge::Rear, Edge::Left, Edge::Right] {
            room.door_edge = edge;
            for (across, depth) in [(6., 8.), (5., 6.), (8., 6.), (6., 5.)] {
                let [w, h] = match edge {
                    Edge::Front | Edge::Rear => [across, depth],
                    Edge::Left | Edge::Right => [depth, across],
                };
                room.room.floor = Rect::between([-12., 4.], [w - 12., 4. + h]);
                drawing.rooms = vec![room];
                let plan = drawing.plan().unwrap();
                let tank = reef::display(&plan, &plan.rooms[0]).unwrap();
                let lamps = layout(&[plan]);
                assert!(lamps.len() <= LIMIT);
                let [ox, oy, oz] = super::super::ORIGIN;
                let water: Vec<_> = lamps
                    .iter()
                    .filter(|l| l.color == SURF || l.color == DEPTH)
                    .collect();
                // A pale and a blue lamp for each 1.9 m of the case.
                let row = if across == 8. { 4 } else { 3 };
                assert_eq!(water.len(), 2 * row);
                let glass = tank.glass();
                for l in &water {
                    let [x, y, z] = [l.at[0] - ox, l.at[1] - oy, l.at[2] - oz];
                    assert!(inside(glass, [x, y], 0.20));
                    assert!(z > tank.tank.base && z < tank.tank.rim());
                    let side = usize::from(matches!(edge, Edge::Left | Edge::Right));
                    let at = [x, y][side];
                    let wall = (at - room.room.floor.min[side]).min(room.room.floor.max[side] - at);
                    // Radius of the pool this lamp makes on a flat surface
                    // at a given distance. None if it stops short.
                    let pool =
                        |gap: f32| (l.range > gap).then(|| (l.range.powi(2) - gap * gap).sqrt());
                    // Never into the storey above. Below, end in the slab.
                    assert!(z + l.range < WALL_HEIGHT && z - l.range > -0.44);
                    // Seen across the wall, out from the wall.
                    let axis = 1 - side;
                    let line = tank.point(0., 0.)[axis];
                    let out = ([x, y][axis] - line).abs();
                    let front = tank.tank.front();
                    if l.color == DEPTH {
                        // Deliberate exception. The beam may reach the
                        // 3.505 m ceiling, but only behind the case front,
                        // where the canopy closes the recess. It never
                        // reaches the ceiling beyond the end walls.
                        let r = pool(3.505 - z).unwrap_or(0.);
                        assert!(out + r < front - 0.5, "{out} {r}");
                        assert!(r < wall, "{r} {wall}");
                        assert_eq!(r > 0., tank.tank.rim() > 2.88);
                        // Nor does it leave the case at the end walls, or
                        // light a floor in the next room.
                        assert!(pool(wall).is_none_or(|r| out + r < front - 0.2));
                        assert!(pool(z).is_none());
                    } else {
                        // Over the water. It ends at the canopy too, and
                        // never lights the floor in front of the glass.
                        let r = pool(3.505 - z).unwrap_or(0.);
                        assert!(out + r < front && pool(z).is_none());
                        // At most 0.15 m into the next room.
                        assert!(l.range < wall + 0.31);
                    }
                }
                assert_eq!(
                    water.iter().filter(|l| l.color == SURF).count(),
                    row,
                    "{across}"
                );
                // Sample the stone behind the fish at mid height, and the
                // sand and driftwood halfway to the front pane.
                let rim = tank.tank.rim();
                let sand = tank.tank.base + 0.25;
                let middle = tank.tank.front() - 0.90;
                for (out, h, color) in [
                    (0.24, rim - 1.42, DEPTH),
                    (0.24, rim - 0.42, DEPTH),
                    (middle, sand, SURF),
                ] {
                    for i in -4..=4 {
                        let u = i as f32 / 4. * tank.tank.span() * 0.42;
                        let [x, y] = tank.point(u, out);
                        assert!(
                            water.iter().filter(|l| l.color == color).any(|l| {
                                let q = world([x, y, h]);
                                (0..3).map(|j| (q[j] - l.at[j]).powi(2)).sum::<f32>()
                                    < l.range.powi(2)
                            }),
                            "{across} x {depth}, {u} {out} {h}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn shifted_dining_and_tank_use_the_walkthrough_coordinates() {
        let d = Design::default();
        let mut drawing = Layout::blank(28, 18, d.garage);
        let ground = drawing.plan().unwrap();
        let template = Layout::from_design(&d).unwrap();
        drawing.upstairs = true;
        let mut tank = template.rooms[0];
        tank.room.floor = Rect::between([-8., 4.], [-2., 8.]);
        tank.room.spec.kind = RoomKind::Aquarium;
        tank.room.spec.door = RoomDoor::Single;
        tank.door_edge = Edge::Right;
        tank.offset_m = 0.;
        let mut dining = template.rooms[1];
        dining.room.floor = Rect::between([4., 6.], [10., 11.]);
        dining.room.spec.kind = RoomKind::Dining;
        dining.room.spec.door = RoomDoor::Double;
        dining.door_edge = Edge::Left;
        dining.offset_m = 0.;
        drawing.rooms = vec![tank, dining];
        let upper = drawing.plan().unwrap();
        let lamps = layout(&[ground.clone(), upper.clone()]);
        assert_eq!(lamps.len(), LIMIT);
        for (color, target) in [
            (DEEP_BLUE, [-7.18, 5.55, 5.884]),
            (DEEP_BLUE, [-7.18, 6.45, 5.884]),
            (REEF, [-6.88, 6., 5.898]),
            (WARM, [6.45, 8.50, 5.25]),
            (WARM, [7.85, 8.50, 5.25]),
            (ART, [8.90, 8.50, 6.37]),
            (ORCHID, [8.84, 8.06, 5.43]),
            (ORCHID, [8.84, 8.94, 5.43]),
            (BOUNCE, [-4.55, 5.15, 6.16]),
            (BOUNCE, [-4.55, 6.85, 6.16]),
            (BOUNCE, [6.80, 7.15, 6.16]),
            (BOUNCE, [6.80, 9.85, 6.16]),
        ] {
            let p = world(target);
            assert!(
                lamps.iter().any(|l| {
                    l.color == color && (0..3).all(|j| (p[j] - l.at[j]).abs() < 0.001)
                })
            );
        }
        // Leave a lone spare slot unused instead of displacing a room
        // or lighting just one orchid.
        let mut crowded = Layout::blank(28, 18, d.garage);
        for (mut extra, [x, y]) in template.rooms.into_iter().zip([
            [-11., 1.],
            [-11., 7.],
            [-11., 13.],
            [6., 1.],
            [6., 13.],
        ]) {
            extra.room.spec.kind = RoomKind::Study;
            extra.room.spec.door = RoomDoor::Single;
            extra.room.floor = Rect::between([x, y], [x + 5., y + 4.]);
            extra.door_edge = if x < 0. { Edge::Right } else { Edge::Left };
            extra.offset_m = 0.;
            crowded.rooms.push(extra);
        }
        let full = layout(&[crowded.plan().unwrap(), upper]);
        assert_eq!(full.len(), LIMIT - 1);
        assert!(!full.iter().any(|l| l.color == ORCHID));
        assert!(!full.iter().any(|l| l.color == BOUNCE));
        assert!(full.iter().any(|l| l.color == ART));
    }

    #[test]
    fn library_turns_one_warm_fill_with_the_reading_seat() {
        let d = Design::default();
        let mut drawing = Layout::blank(28, 18, d.garage);
        let mut room = Layout::from_design(&d).unwrap().rooms[0];
        room.room.spec.kind = RoomKind::Library;
        room.room.spec.door = RoomDoor::Single;
        room.room.floor = Rect::between([-3., 4.], [3., 10.]);
        for (edge, x, y) in [
            (Edge::Front, 0.46, 8.35),
            (Edge::Rear, -0.46, 5.65),
            (Edge::Left, 1.35, 6.54),
            (Edge::Right, -1.35, 7.46),
        ] {
            room.door_edge = edge;
            drawing.rooms = vec![room];
            let lamps = layout(&[drawing.plan().unwrap()]);
            let mut inside = lamps.iter().filter(|l| {
                let y = l.at[1] - super::super::ORIGIN[1];
                (4. ..=10.).contains(&y) && l.color != BOUNCE
            });
            let reading = inside.next().unwrap();
            assert!(inside.next().is_none());
            assert_eq!(reading.color, WARM);
            assert_eq!(reading.at, world([x, y, 1.86]));
        }
    }

    #[test]
    fn tank_wash_turns_with_the_room_and_hall_lamps_avoid_edited_rooms() {
        let d = Design::default();
        let mut layout_data = Layout::blank(28, 18, d.garage);
        layout_data.upstairs = true;
        let mut aquarium = Layout::from_design(&d).unwrap().rooms[0];
        aquarium.room.spec.kind = RoomKind::Aquarium;
        aquarium.room.spec.door = RoomDoor::Single;
        for (edge, axis, sign) in [
            (Edge::Right, 0, -1.),
            (Edge::Left, 0, 1.),
            (Edge::Front, 1, 1.),
            (Edge::Rear, 1, -1.),
        ] {
            aquarium.door_edge = edge;
            aquarium.offset_m = 0.5;
            // The wall is too short for the wide display, so this keeps
            // the smaller tank on its table.
            aquarium.room.floor = if axis == 0 {
                Rect::between([-3., 4.], [3., 8.])
            } else {
                Rect::between([-2., 4.], [2., 10.])
            };
            layout_data.rooms = vec![aquarium];
            let plan = layout_data.plan().unwrap();
            let lights = layout(&[plan]);
            let water: Vec<_> = lights.iter().filter(|l| l.color == WATER).collect();
            assert_eq!(water.len(), 2);
            for lamp in water {
                let center = aquarium.room.floor.center();
                let v = lamp.at[axis] - super::super::ORIGIN[axis] - center[axis];
                let z = lamp.at[2] - super::super::ORIGIN[2];
                let rearward = sign * v - (3. - 0.96);
                let half_depth = 0.165 * 3.25;
                let rim = super::super::furnish::SURFACE + 0.752 + 0.331 * 3.25;
                assert!((0.2..half_depth).contains(&rearward));
                assert!((0.0..0.08).contains(&(rim - z)));
                assert!(3. - sign * v < lamp.range);
                assert!(z > lamp.range);
            }
            for lamp in lights.iter().filter(|l| l.color == WARM) {
                let y = lamp.at[1] - super::super::ORIGIN[1];
                let r = aquarium.room.floor;
                assert!(!(r.min[1] - 0.5..=r.max[1] + 0.5).contains(&y));
            }
        }
    }

    #[test]
    fn light_budget_is_fixed_and_prefers_the_common_route() {
        let plans = vec![Design::guest_wing().plan().unwrap(); 3];
        let lamps = layout(&plans);
        assert_eq!(lamps.len(), LIMIT);
        assert_eq!(lamps, layout(&plans));
        assert!(
            lamps
                .iter()
                .any(|l| l.color == WARM && l.at == world([0., 1.75, 9.85]))
        );
    }

    fn lighting() -> Lighting {
        Lighting {
            scene: Some(Scene::new(Vec::new(), 31, 500)),
            given: None,
            drawn: None,
        }
    }

    fn tally(l: &Lighting) -> Tally {
        l.scene.as_ref().unwrap().tally
    }

    /// The frames which got their lamps. A call is the millisecond and the
    /// frame in which it comes, and whether it is one of the usual reads.
    fn lit(l: &mut Lighting, calls: &[(u64, u32, bool)]) -> Vec<u32> {
        let mut out = Vec::new();
        for &(now, id, usual) in calls {
            let [lamps, _] = gallery::drawn(gallery::MANSION_BIT, usual);
            if lamps && matches!(l.turn(now, id, usual, Some(31)), Due::Lamps { .. }) {
                l.draws(id);
                out.push(id);
            }
        }
        out
    }

    #[test]
    fn stale_duplicate_and_different_slot_callbacks_never_draw() {
        let last = u32::MAX;
        let mut l = lighting();
        assert_eq!(l.turn(500, last, true, None), Due::Nothing);
        assert_eq!(l.turn(500, last, true, Some(32)), Due::Nothing);
        assert_eq!(lit(&mut l, &[(500, last, true), (500, last, true)]), [last]);
        assert_eq!(lit(&mut l, &[(501, last, true), (520, 0, true)]), [0]);
        assert_eq!(tally(&l).lit, 2);
        assert_eq!(l.turn(521, 1, true, Some(32)), Due::Nothing);
    }

    #[test]
    fn a_frame_without_any_usual_read_gets_its_lamps() {
        let mut l = lighting();
        let calls = [
            (500, 7, true),
            (520, 8, false),
            (521, 8, false),
            (540, 9, false),
            (560, 10, true),
        ];
        assert_eq!(lit(&mut l, &calls), [7, 8, 9, 10]);
        let t = tally(&l);
        assert_eq!((t.lit, t.dark, t.twice), (4, 0, 0));
    }

    /// The last call of frame 7 and the only one of frame 8 come in one
    /// millisecond, and so do all of frame 9 and the first of frame 10.
    #[test]
    fn a_new_frame_in_the_same_millisecond_gets_its_lamps() {
        let mut l = lighting();
        let calls = [
            (500, 7),
            (521, 7),
            (521, 8),
            (540, 9),
            (540, 9),
            (540, 10),
            (541, 10),
        ];
        let calls = calls.map(|(now, id)| (now, id, true));
        assert_eq!(lit(&mut l, &calls), [7, 8, 9, 10]);
        let t = tally(&l);
        assert_eq!((t.lit, t.dark, t.twice), (4, 0, 0));
    }

    /// A lamp drawn twice shines twice as bright. The house changes in the
    /// middle of the frame.
    #[test]
    fn many_calls_in_one_frame_draw_its_lamps_once() {
        let mut l = lighting();
        let calls: Vec<_> = (0..4000).map(|i| (500 + i / 400, 7, i % 9 == 0)).collect();
        assert_eq!(lit(&mut l, &calls), [7]);
        let old = l.change(Some(Scene::new(Vec::new(), 31, 510)));
        assert_eq!(old.unwrap().tally.twice, 0);
        assert_eq!(lit(&mut l, &calls), [0; 0]);
        assert_eq!(lit(&mut l, &[(520, 8, false), (521, 8, true)]), [8]);
        let t = tally(&l);
        assert_eq!((t.lit, t.dark, t.twice), (1, 0, 0));
        l.draws(8);
        assert_eq!(tally(&l).twice, 1);
    }

    #[test]
    fn frames_without_a_script_call_are_counted_and_logged() {
        let mut l = lighting();
        // Whatever passed before the first lit frame is not missing.
        l.given = Some(2);
        let mut logs = Vec::new();
        for (now, id) in [
            (500, 5),
            (520, 6),
            (580, 9),
            (620, 11),
            (640, 12),
            (1600, 14),
            (61_599, 15),
            (61_600, 16),
        ] {
            let Due::Lamps { log, .. } = l.turn(now, id, id != 9, Some(31)) else {
                panic!("{id}");
            };
            logs.extend(log.then_some(id));
        }
        let t = tally(&l);
        assert_eq!((t.lit, t.dark, t.row, t.away), (8, 4, 2, 0));
        // After a gap at most once a second, and else once a minute.
        assert_eq!(logs, [9, 14, 16]);
        // One lit frame had none of the usual reads.
        assert_eq!(t.rare, 1);
        let line = t.line();
        let start = "12 frames, 4 without a lamp (33.33 %, at most 2 in a row), 0 with";
        assert!(line.starts_with(start), "{line}");
        // The title begins to count anew.
        assert_eq!(lit(&mut l, &[(61_620, 3, true)]), [3]);
        assert_eq!(tally(&l).dark, 4);
    }

    #[test]
    fn a_long_frame_keeps_its_lamps_and_a_stalled_room_scan_does_not() {
        let mut l = lighting();
        assert_eq!(lit(&mut l, &[(500, 7, true), (4500, 8, true)]), [7, 8]);
        let calls = (9..80).map(|i| (4500 + 16 * u64::from(i), i, true));
        let calls: Vec<_> = calls.collect();
        let last = 6 + LEASE;
        assert_eq!(lit(&mut l, &calls).last(), Some(&last));
        assert_eq!(l.turn(6000, 80, true, Some(31)), Due::Out);
        // The pass comes in the middle of a frame.
        l.scene.as_mut().unwrap().follow(world([0., 2., 1.05]));
        assert_eq!(lit(&mut l, &[(6001, 80, true)]), [80]);
        let t = tally(&l);
        assert_eq!((t.dark, t.away), (0, u64::from(80 - last - 1)));
    }

    #[test]
    fn a_mood_changes_every_lamp_but_the_water_and_the_screen() {
        let lamp = |color| Light::new([0.; 3], color, 4.8, 10_000.);
        let own = [WARM, GLOW, ART, SCREEN, SURF, DEPTH].map(lamp);
        let shown = |l: &Light| l.shown(1.);
        let mut last = own;
        for mood in Mood::ALL {
            let mut lamps = own;
            set_mood(&mut lamps, Some(mood));
            for (i, (l, o)) in lamps.iter().zip(&own).enumerate() {
                assert_eq!(shown(l) == shown(o), i > 2, "{mood:?} {i}");
                assert!(i > 2 || shown(l) != shown(&last[i]), "{mood:?} {i}");
                assert_eq!((l.at, l.range), (o.at, o.range));
            }
            last = lamps;
            set_mood(&mut lamps, None);
            assert_eq!(lamps, own);
        }
    }

    #[test]
    fn wash_is_limited_near_the_actor_and_at_night() {
        let mut scene = Scene::new(layout(&stair::pair::suite().unwrap()), 1, 0);
        let index = scene
            .lamps
            .iter()
            .position(|l| l.at == world([1.60, 9.59, 5.82]))
            .unwrap();
        assert_eq!(scene.lamps[index].intensity(1.), TURN_POWER);
        assert!(scene.lamps[index].intensity(0.14) < 32.);
        scene.follow(world([1.60, 9.59, 5.05]));
        let lamp = &scene.lamps[index];
        assert!(lamp.intensity(1.) < 35.);
        assert!(lamp.intensity(1.) > 0.);
        for l in scene.lamps.iter().filter(|l| l.color != STAIR_WASH) {
            assert!((l.intensity(0.66) - l.power * l.gain * 0.66).abs() < 0.0001);
        }
    }

    #[test]
    fn crossing_a_light_only_softens_the_nearest_source() {
        let plans = stair::pair::suite().unwrap();
        let mut scene = Scene::new(layout(&plans), 1, 0);
        scene.follow(world([0., 4.55, 5.05]));
        let dimmed: Vec<_> = scene.lamps.iter().filter(|l| l.gain < 0.99).collect();
        assert_eq!(dimmed.len(), 1);
        assert_eq!(dimmed[0].at, world([0., 4.55, 5.85]));
        assert!((dimmed[0].gain - 0.15).abs() < 0.0001);
        scene.follow(world([-1., 2., -7.]));
        assert_eq!(scene.lamps, layout(&plans));
    }
}
