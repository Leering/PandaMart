//! What stands on the covered terraces of a house: hedges at the street edge
//! and, on the garden side, what the player chose for it.
use super::super::mansionplan::{Entrance, Plan, Rect};
use super::{Extra, Shell, facade, furnish, mm3, refit, world};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Garden {
    /// Nothing, not even the hedges.
    Bare,
    /// Four sunbeds in a row.
    Sunbeds,
    Fountain,
    HotTub,
}

impl Garden {
    pub const ALL: [Self; 4] = [Self::Bare, Self::Sunbeds, Self::Fountain, Self::HotTub];

    /// Its name in saves and in the surveys.
    pub fn id(self) -> &'static str {
        match self {
            Self::Bare => "bare",
            Self::Sunbeds => "sunbeds",
            Self::Fountain => "fountain",
            Self::HotTub => "hot_tub",
        }
    }

    /// How deep the terrace towards the garden has to be for it, in metres from
    /// the line of the wall.
    pub(super) fn deep(self) -> f32 {
        match self {
            Self::Bare | Self::Sunbeds => 0.,
            Self::Fountain => FOUNTAIN_BOX[1][1] - FOUNTAIN_BOX[0][1] + GLASS + EDGE,
            Self::HotTub => (HOT_TUB_BOX[1][1] - HOT_TUB_BOX[0][1]) * TUB + GLASS + EDGE,
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.id() == id)
    }

    /// Whether what the player chose stands behind this house.
    pub(super) fn stands(self, plan: &Plan, s: &Shell) -> bool {
        let model = match self {
            Self::Bare => return true,
            Self::Sunbeds => SUNBED,
            Self::Fountain => FOUNTAIN,
            Self::HotTub => HOT_TUB,
        };
        // A bathroom can have the same tub.
        let back = world([0., plan.house.max[1], 0.])[1];
        let mut all = s.pieces.iter();
        all.any(|p| p.model == mm3(model) && p.at[1] > back)
    }
}

/// Clipped box in one row, 5.47 m long. Its box is from the object scout, and
/// it has no name in the game files.
const HEDGE: u64 = 0x67f2_d008_056e_5b72;
const HEDGE_BOX: [[f32; 3]; 2] = [[-0.6831, -2.7402, -0.0137], [0.1890, 2.7305, 0.7207]];
/// Rattan with a white cushion, 1.92 m long. The way past it on the terrace
/// stays free.
const SUNBED: &str = "prop_am_lounger_26a";
const SUNBED_BOX: [[f32; 3]; 2] = [[-0.3926, -0.9824, 0.], [0.3926, 0.9385, 0.8423]];

/// Two bowls of stone with running water, 1.9 m wide and 1.4 m high.
const FOUNTAIN: &str = "prop_am_garden_fountain_01a";
const FOUNTAIN_BOX: [[f32; 2]; 2] = [[-0.952, -0.952], [0.952, 0.952]];
/// 3.07 x 3.03 m and 0.95 m high at its own size.
const HOT_TUB: &str = "prefab_am_garden_hottub_01a";
const HOT_TUB_BOX: [[f32; 2]; 2] = [[-1.533, -1.64], [1.536, 1.39]];
/// 2.3 m wide, as much as a tub for five.
const TUB: f32 = 0.75;

/// From the edge of the marble, and from the glass.
const EDGE: f32 = 0.08;
const GLASS: f32 = 0.10;

/// The marble around the house, which everything here stands on. Its leaves
/// lie in one plate without a gap.
fn plate(house: Rect, s: &Shell) -> Option<Rect> {
    let floor = s.pieces.iter().filter_map(facade::bounds).map(|b| b.1);
    let floor = floor.filter(|[a, b]| (0. ..0.30).contains(&b[2]) && b[0] - a[0] > 3.);
    let floor = floor.map(|[a, b]| Rect::between([a[0], a[1]], [b[0], b[1]]));
    floor
        .filter(|r| holds(house, Rect::between(r.center(), r.center())))
        .reduce(Rect::union)
}

fn holds(r: Rect, q: Rect) -> bool {
    (0..2).all(|i| r.min[i] <= q.min[i] && q.max[i] <= r.max[i])
}

/// All of it for one house. None is the hedges and two sunbeds.
pub(super) fn pieces(plan: &Plan, s: &Shell, garden: Option<Garden>) -> Vec<Extra> {
    if garden == Some(Garden::Bare) {
        return Vec::new();
    }
    let Some(plate) = plate(plan.house, s) else {
        return Vec::new();
    };
    let set = match garden {
        None => sunbeds(plan.house, plate, 2),
        Some(Garden::Sunbeds) => {
            let row = sunbeds(plan.house, plate, 4);
            if row.is_empty() {
                sunbeds(plan.house, plate, 2)
            } else {
                row
            }
        }
        Some(Garden::Fountain) => beside_the_way(plan, plate, FOUNTAIN, FOUNTAIN_BOX, 1.),
        Some(Garden::HotTub) => beside_the_way(plan, plate, HOT_TUB, HOT_TUB_BOX, TUB),
        Some(Garden::Bare) => Vec::new(),
    };
    // Hedges alone are not what a player chose.
    if set.is_empty() && garden.is_some() {
        return set;
    }
    let mut out = hedges(plan, plate);
    out.extend(set);
    out
}

/// A low hedge at the street edge on both sides of the entrance.
fn hedges(plan: &Plan, plate: Rect) -> Vec<Extra> {
    /// Floor kept clear beside the plants of the entrance.
    const DOOR: f32 = 2.4;
    let house = plan.house;
    let front = |d: &&super::super::mansionplan::Door| matches!(d.entrance, Entrance::Front(_));
    let Some(door) = plan.doors.iter().find(front).map(|d| d.span) else {
        return Vec::new();
    };
    let [a, b] = HEDGE_BOX;
    let (long, deep) = (b[1] - a[1], b[0] - a[0]);
    let sides = [
        [house.min[0], door.low - DOOR],
        [door.high + DOOR, house.max[0]],
    ];
    // Both or none, or the front would look unfinished.
    let hedges = sides.map(|[from, to]| {
        let middle = (from + to) * 0.5;
        let y = plate.min[1] + EDGE + deep * 0.5;
        let r = Rect::between(
            [middle - long * 0.5, y - deep * 0.5],
            [middle + long * 0.5, y + deep * 0.5],
        );
        (to - from > long && holds(plate, r)).then(|| Extra {
            model: HEDGE,
            // Turned by a quarter, its X looks along the drawn Y.
            at: world([
                middle + (a[1] + b[1]) * 0.5,
                y - (a[0] + b[0]) * 0.5,
                furnish::SURFACE - a[2] - 0.01,
            ]),
            heading: 90.,
            nosnap: true,
            collision: false,
            ..Extra::PLAIN
        })
    });
    match hedges {
        [Some(left), Some(right)] => vec![left, right],
        _ => Vec::new(),
    }
}

/// `n` sunbeds along the garden edge, about the middle of the house. All or
/// none.
fn sunbeds(house: Rect, plate: Rect, n: usize) -> Vec<Extra> {
    /// From the edge, and the way between two of them.
    const BED: f32 = 0.20;
    const WAY: f32 = 1.20;
    let [a, b] = SUNBED_BOX;
    // They lie along the edge.
    let (wide, deep) = (b[1] - a[1], b[0] - a[0]);
    let y = plate.max[1] - BED - deep * 0.5;
    let beds = (0..n).map(|i| {
        let off = i as f32 - (n - 1) as f32 * 0.5;
        let x = house.center()[0] + off * (WAY + wide);
        let r = Rect::between(
            [x - wide * 0.5, y - deep * 0.5],
            [x + wide * 0.5, y + deep * 0.5],
        );
        let clear = r.min[1] > house.max[1] + 0.02 && holds(plate, r);
        let at = [x, y, furnish::SURFACE];
        clear.then(|| refit::part(SUNBED, at, 90. * off.signum(), 0.))
    });
    beds.collect::<Option<_>>().unwrap_or_default()
}

/// One large piece on the garden terrace, near the middle of the house, but
/// not in the way of a door.
fn beside_the_way(
    plan: &Plan,
    plate: Rect,
    model: &str,
    [a, b]: [[f32; 2]; 2],
    k: f32,
) -> Vec<Extra> {
    /// From the way through a door.
    const WAY: f32 = 0.40;
    const STEP: f32 = 0.25;
    let house = plan.house;
    let free = [house.max[1] + GLASS, plate.max[1] - EDGE];
    if free[1] - free[0] < (b[1] - a[1]) * k - 0.001 {
        return Vec::new();
    }
    let half = [0, 1].map(|i| (b[i] - a[i]) * k * 0.5);
    let doors: Vec<_> = plan
        .doors
        .iter()
        .filter(|d| d.entrance == Entrance::Garden)
        .map(|d| d.span)
        .collect();
    let clear = |x: f32| {
        let [low, high] = [x - half[0], x + half[0]];
        house.min[0] <= low
            && high <= house.max[0]
            && doors
                .iter()
                .all(|s| high + WAY <= s.low || s.high + WAY <= low)
    };
    let middle = house.center()[0];
    let n = ((house.max[0] - middle) / STEP) as i32;
    let near = (0..=n).flat_map(|i| [1., -1.].map(|side| middle + side * i as f32 * STEP));
    let Some(x) = near.into_iter().find(|&x| clear(x)) else {
        return Vec::new();
    };
    let y = (free[0] + free[1]) * 0.5;
    let mid = [0, 1].map(|i| (a[i] + b[i]) * 0.5 * k);
    vec![Extra {
        model: mm3(model),
        at: world([x - mid[0], y - mid[1], furnish::SURFACE]),
        nosnap: true,
        scale: k,
        ..Extra::PLAIN
    }]
}

#[cfg(test)]
mod tests {
    use super::super::budget::{Group, Want};
    use super::super::house::{self, Choices, House, tests::control};
    use super::super::interior::Interior;
    use super::super::property::{drawings, leaving};
    use super::super::{MAX_CLOSED, ORIGIN, site::Site};
    use super::*;

    fn raise(plans: &[Plan], garden: Option<Garden>) -> Result<House, String> {
        let mut interior = Interior::default();
        interior.garden = garden;
        let choices = Choices::styled(None, interior);
        house::resolve(plans, choices, Site::SURVEY, leaving(MAX_CLOSED as i32))
    }

    /// The hedges, beds, fountains and tubs outside of a house, with their
    /// ground. A bathroom can have the same tub.
    fn set(h: &House) -> Vec<(u64, Rect)> {
        let flat = |[a, b]: [[f32; 3]; 2]| [[a[0], a[1]], [b[0], b[1]]];
        let own = [
            (HEDGE, flat(HEDGE_BOX)),
            (mm3(SUNBED), flat(SUNBED_BOX)),
            (mm3(FOUNTAIN), FOUNTAIN_BOX),
            (mm3(HOT_TUB), HOT_TUB_BOX),
        ];
        let place = |p: &Extra| {
            let (_, [a, b]) = own.iter().find(|o| o.0 == p.model)?;
            let corners = [[a[0], a[1]], [b[0], b[1]]].map(|q| {
                let q = q.map(|v| v * p.scale);
                let (s, c) = p.heading.to_radians().sin_cos();
                [
                    p.at[0] - ORIGIN[0] + c * q[0] - s * q[1],
                    p.at[1] - ORIGIN[1] + s * q[0] + c * q[1],
                ]
            });
            Some((p.model, Rect::between(corners[0], corners[1])))
        };
        let house = h.plans[0].house;
        let all = h.shell.pieces.iter().filter_map(place);
        all.filter(|(_, r)| !holds(house, *r)).collect()
    }

    #[test]
    fn each_garden_is_found_by_its_id() {
        for g in Garden::ALL {
            assert_eq!(Garden::from_id(g.id()), Some(g));
        }
        assert_eq!(Garden::from_id("auto"), None);
    }

    #[test]
    fn a_garden_stands_on_the_marble_beside_every_way() {
        let drawn = drawings().into_iter().step_by(2).map(|d| d.plans);
        let (mut stood, mut refused, mut different) = ([0; 4], 0, false);
        for (n, plans) in [control()].into_iter().chain(drawn).enumerate() {
            let mut seen: Vec<Vec<(u64, [[i32; 2]; 2])>> = Vec::new();
            for garden in [None].into_iter().chain(Garden::ALL.map(Some)) {
                let Ok(h) = raise(&plans, garden) else {
                    continue;
                };
                let why = format!("house {n}, {garden:?}");
                let all = set(&h);
                let want = Some(Want::Hall(Group::Terrace));
                let own = h.features.iter().find(|f| f.want == want);
                if garden == Some(Garden::Bare) {
                    assert!(own.is_none() && all.is_empty(), "{why}");
                } else if own.unwrap().refused.is_some() {
                    assert!(all.is_empty(), "{why}");
                    refused += 1;
                } else {
                    // The marble below a deep piece belongs to it.
                    let marble = garden.is_some_and(|g| g.deep() > 0.);
                    let paid = own.unwrap().objects;
                    assert!(all.len() == paid || marble && all.len() < paid, "{why}");
                    assert!(
                        garden.is_none_or(|g| g.stands(&h.plans[0], &h.shell)),
                        "{why}"
                    );
                    // Bare never comes here.
                    let i = garden.map_or(0, |g| g as usize);
                    stood[i] += 1;
                }
                let house = h.plans[0].house;
                let marble = plate(house, &h.shell).unwrap();
                for (i, (_, r)) in all.iter().enumerate() {
                    assert!(holds(marble, *r), "{why}: {r:?} on {marble:?}");
                    let garden_side = r.min[1] > house.max[1];
                    assert!(garden_side || r.max[1] < house.min[1], "{why}: {r:?}");
                    let ways = h.plans[0].doors.iter().filter(|d| match d.entrance {
                        Entrance::Garden => garden_side && garden != Some(Garden::Sunbeds),
                        Entrance::Front(_) => !garden_side,
                        _ => false,
                    });
                    for d in ways.map(|d| d.span) {
                        let past = r.max[0] <= d.low - 0.3 || d.high + 0.3 <= r.min[0];
                        // A bed lies at the edge, past the door.
                        let bed = garden.is_none() && r.min[1] > house.max[1] + 0.8;
                        assert!(past || bed, "{why}: {r:?} before {d:?}");
                    }
                    for (_, q) in &all[..i] {
                        let apart = |i| r.max[i] <= q.min[i] || q.max[i] <= r.min[i];
                        assert!(apart(0) || apart(1), "{why}: {r:?} in {q:?}");
                    }
                }
                let cm = |v: [f32; 2]| v.map(|v| (v * 100.).round() as i32);
                let all: Vec<_> = all
                    .iter()
                    .map(|(m, r)| (*m, [cm(r.min), cm(r.max)]))
                    .collect();
                // Nothing for both, or two beds for two choices, is right
                // where there is no space.
                seen.push(all);
            }
            let differ = (0..seen.len()).all(|i| !seen[..i].contains(&seen[i]));
            different |= seen.len() == 5 && differ;
        }
        println!("{stood:?} gardens, {refused} without space");
        assert!(stood.iter().all(|&n| n > 0) && different);
    }
}
