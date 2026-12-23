//! Rays over the edges of the floors. Stone which a player sees has to carry
//! and stop them. At West Key the floor stone reached 0.7 m past the slab
//! under it, and a player stood inside it (HomeScout 20261222-070404-430).
use super::super::{Role, mansionplan::Rect};
use super::fabric::{self, Solid};
use super::{
    Extra, ORIGIN, Shell, facade, finish, floor, jamb, mm3, rooms, sheet, ship, site, tread, world,
};

/// How far behind the face one sees the player may be stopped.
pub(super) const GIVE: f32 = 0.05;
/// Where the floor carries the player lies at most this far from the stone
/// one sees there.
#[cfg(test)]
pub(super) const SINK: f32 = 0.02;
/// How far inside the edge a ray comes down.
const INSIDE: f32 = 0.10;
/// A body needs this much room beside a wall.
const BODY: f32 = 0.25;
/// Places tried along each half of a side, because furniture stands on some.
const TRIES: usize = 8;
/// Height of the shins, and of the lowest strip of the base under the white
/// edge, down from the floor.
const SHIN: f32 = 0.20;
const STRIP: f32 = 0.30;

/// A floor out in the open, as far as one sees it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Deck {
    pub name: &'static str,
    pub level: usize,
    pub seen: Rect,
    pub top: f32,
}

/// A ray in house metres and the first stone one sees along it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Kerb {
    pub ray: [[f32; 3]; 2],
    pub seen: [f32; 3],
    /// For the base of the house: the lowest and the highest place to look.
    pub base: Option<[f32; 2]>,
}

impl Kerb {
    pub fn world(&self) -> [[f32; 3]; 2] {
        self.ray.map(world)
    }

    /// Whether a hit in the world lies at the face one sees. `slack` is for
    /// the measurement.
    pub fn met(&self, hit: [f32; 3], slack: f32) -> bool {
        let [a, b] = self.ray;
        let i = (0..3).find(|&i| a[i] != b[i]).unwrap_or(2);
        let behind = (hit[i] - ORIGIN[i] - self.seen[i]) * (b[i] - a[i]).signum();
        // The scaled marble of the base stops one up to 1 cm before its face
        // per unit of scale (HomeScout 20261222-080648-367), and the edge
        // over it stands out farther than that.
        let before = if self.base.is_some() { 0.10 } else { GIVE };
        (-before - slack..=GIVE + slack).contains(&behind)
    }

    /// Straight down in front of the base, to find the ground there.
    pub fn plumb(&self) -> [[f32; 3]; 2] {
        let [x, y, _] = self.ray[0];
        let low = self.base.map_or(0., |b| b[0]);
        [0., low - 1.].map(|z| world([x, y, z]))
    }

    /// The same look at the base over the ground, whose height in the world
    /// the plumb line found, and once more right under the white edge. None
    /// where the ground hides all of it.
    pub fn over(&self, ground: Option<f32>) -> Vec<Self> {
        let Some([low, high]) = self.base else {
            return vec![*self];
        };
        let ground = ground.map_or(low - SHIN, |z| z - ORIGIN[2]);
        let from = ground + 0.05;
        if from >= high {
            return Vec::new();
        }
        let at = |z: f32| {
            let mut k = *self;
            for p in k.ray.iter_mut().chain([&mut k.seen]) {
                p[2] = z;
            }
            k
        };
        vec![at((ground + SHIN).min(high)), at(high)]
    }

    /// Where the base has to go on below the lowest ground of the plot. Only
    /// for the log: a ray under the ground may end on nothing (HomeScout
    /// 20261222-081148-215).
    pub fn lowest(&self) -> Option<Self> {
        let [low, _] = self.base?;
        let mut k = *self;
        for p in k.ray.iter_mut().chain([&mut k.seen]) {
            p[2] = low;
        }
        Some(k)
    }

    /// The same look from 3 m outside to 3 m inside. Only for the log, to tell
    /// how far from its face a stone is solid.
    pub fn long(&self) -> Self {
        const FAR: f32 = 3.;
        let mut k = *self;
        let [a, b] = self.ray;
        if let Some(i) = (0..3).find(|&i| a[i] != b[i]) {
            let way = (b[i] - a[i]).signum();
            k.ray[0][i] = self.seen[i] - FAR * way;
            k.ray[1][i] = self.seen[i] + FAR * way;
        }
        k
    }

    /// What a look at the base ended on, in words.
    pub fn said(&self, hit: Option<([u64; 2], [f32; 3])>) -> String {
        let z = self.seen[2];
        let Some((id, at)) = hit else {
            return format!("at {z:.2} nothing");
        };
        let [a, b] = self.ray;
        let i = (0..3).find(|&i| a[i] != b[i]).unwrap_or(2);
        let before = (self.seen[i] - at[i] + ORIGIN[i]) * (b[i] - a[i]).signum();
        let what = if id[0] == 0 { "the ground" } else { "a piece" };
        format!("at {z:.2} {what} {before:.3} m before the stone")
    }
}

/// A look down at a floor, to measure how level it carries a player. The
/// collision of the marble grows uneven with its scale.
#[derive(Clone, Copy, Debug)]
pub(super) struct Foot {
    /// Among the decks of the house.
    pub deck: usize,
    pub at: [f32; 2],
    /// Height and model of what one sees there, stone or a low built-in.
    pub top: f32,
    pub stone: u64,
    /// Lies across a joint from the one before.
    pub across: bool,
    /// The drawing has a wall here, or so near that no body fits between. It
    /// is looked at all the same and told apart.
    pub tight: bool,
}

impl Foot {
    pub fn world(&self) -> [[f32; 3]; 2] {
        let [x, y] = self.at;
        [0.30, -0.30].map(|up| world([x, y, self.top + up]))
    }

    /// Height of a hit in the world over the floor one sees.
    pub fn over(&self, hit: [f32; 3]) -> f32 {
        hit[2] - ORIGIN[2] - self.top
    }
}

/// What a look at a floor met.
#[derive(Clone, Copy, Debug)]
struct Met {
    over: f32,
    at: [f32; 2],
    stone: u64,
    model: u64,
}

impl Met {
    fn said(&self) -> String {
        let [x, y] = self.at;
        let [stone, model] = [self.stone, self.model].map(name);
        format!("{:+.3} at {x:.2} {y:.2} on {stone} over {model}", self.over)
    }
}

/// Stands for the model of what is built into the house.
pub(super) const BUILT_IN: u64 = u64::MAX;

/// The name of a piece which a floor is made of, or its number.
fn name(model: u64) -> String {
    if model == BUILT_IN {
        return "a built-in".into();
    }
    let stones = sheet::Stone::ALL.map(sheet::Stone::model);
    let more = [finish::MODEL, tread::MODEL, floor::MODEL, jamb::MODEL];
    let mut all = stones.into_iter().chain(more);
    let known = all.find(|n| mm3(n) == model);
    known.map_or_else(|| format!("{model:016x}"), str::to_owned)
}

/// What was found on one floor.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Level {
    points: usize,
    low: Option<Met>,
    high: Option<Met>,
    joints: usize,
    step: f32,
    last: Option<f32>,
    /// Looks which ended on no floor, such as on furniture.
    other: usize,
    /// Places at a wall, how many of them ended on no floor, and the worst.
    tight: [usize; 2],
    worst: Option<Met>,
}

impl Level {
    /// `hit` is the height over the stone one sees and the model which was
    /// hit there, or None where furniture or a wall was hit first.
    pub fn add(&mut self, foot: &Foot, hit: Option<(f32, u64)>) {
        let met = hit.map(|(over, model)| Met {
            over,
            at: foot.at,
            stone: foot.stone,
            model,
        });
        let last = self.last.take();
        if foot.tight {
            self.tight[0] += 1;
            self.tight[1] += usize::from(met.is_none());
            let all = [self.worst, met].into_iter().flatten();
            self.worst = all.max_by(|a, b| a.over.abs().total_cmp(&b.over.abs()));
            return;
        }
        let Some(met) = met else {
            self.other += 1;
            return;
        };
        if let (true, Some(last)) = (foot.across, last) {
            self.joints += 1;
            self.step = self.step.max((last - met.over).abs());
        }
        self.last = Some(met.over);
        self.points += 1;
        if self.low.is_none_or(|l| met.over < l.over) {
            self.low = Some(met);
        }
        if self.high.is_none_or(|h| met.over > h.over) {
            self.high = Some(met);
        }
    }

    pub fn line(&self) -> String {
        let over = |m: &Option<Met>| m.map_or(0., |m| m.over);
        let said = |m: &Option<Met>| m.map_or("none".to_owned(), |m| m.said());
        let [tight, missed] = self.tight;
        format!(
            "carries at {:+.3} to {:+.3} m from what one sees at {} points, largest step {:.3} m at {} places along its joints; lowest {}, highest {}; {} looks met no floor; left out {tight} places in a wall or within {BODY} m of one, of which {missed} met no floor, worst {}",
            over(&self.low),
            over(&self.high),
            self.points,
            self.step,
            self.joints,
            said(&self.low),
            said(&self.high),
            self.other,
            said(&self.worst),
        )
    }
}

/// Whether a piece stands or lies square to the walls. The box around any
/// other says little about its place.
fn square(p: &Extra) -> bool {
    let p = super::explicit(p);
    let ways = [[1., 0., 0.], [0., 1., 0.]].map(|v| site::turned(v, &p));
    let mut parts = ways.into_iter().flatten().map(f32::abs);
    parts.all(|v| !(0.02..0.98).contains(&v))
}

/// The walls which the drawing puts on a floor at `top`: stone, glass, posts
/// and partitions, whatever reaches higher than a rail. An open door is none.
fn walls(s: &Shell, top: f32) -> Vec<[[f32; 3]; 2]> {
    const RAIL: f32 = 1.2;
    let door = mm3(sheet::DOOR);
    let square = s.pieces.iter().filter(|p| p.model != door && square(p));
    let boxes = square.filter_map(|p| Some(sheet::solid(p.model, facade::bounds(p)?.1)));
    boxes
        .filter(|[a, b]| a[2] < top + RAIL && top + RAIL < b[2])
        .collect()
}

/// The top which one sees of a built-in that lies on a floor at `top`, where
/// its player can step on it: the step of a tub, or the tray of a shower.
/// Anything higher is furniture. None as well under or in a higher one, unless
/// that stands on a step itself.
fn stepped(parts: &[&Solid], top: f32, at: &[f32; 2]) -> Option<f32> {
    /// Highest of a step, and the least room for a foot (m).
    const STEP: f32 = 0.25;
    const FOOT: f32 = 0.20;
    let (mut seen, mut carried, mut closed) = (None, false, false);
    for s in parts {
        let [a, b] = fabric::corners(s);
        let here = (0..2).all(|i| a[i] <= at[i] && at[i] <= b[i]);
        // From the floor up, or from the deck under its stone.
        if !here || a[2] > top + 0.005 || b[2] <= top {
            continue;
        }
        let low = b[2] < top + STEP;
        carried |= s.stops && low;
        closed |= s.stops && !low;
        if s.drawn && low && (0..2).all(|i| b[i] - a[i] >= FOOT) {
            seen = Some(b[2].max(seen.unwrap_or(b[2])));
        }
    }
    seen.filter(|_| carried || !closed)
}

/// A grid over every floor, and pairs of points across the joints of its
/// stone.
pub(super) fn feet(s: &Shell) -> Vec<Foot> {
    /// From the edge of a leaf, and pairs along it.
    const BESIDE: f32 = 0.08;
    const PAIRS: usize = 6;
    const RIM: f32 = 0.015;
    let own = [sheet::Stone::Grey, sheet::Stone::Pale].map(|s| mm3(s.broad()));
    // The box of this flight ends 36 mm over the floor it leads to, and its
    // steel under the stone of that floor. One sees the stone there, and on the
    // cut posts of its rail a cap which nobody can step on.
    let models = ship::MODELS.map(mm3);
    let flights = s.pieces.iter().filter(|p| models.contains(&p.model));
    let flights: Vec<_> = flights.filter_map(|p| Some(facade::bounds(p)?.1)).collect();
    let on_flight = |[a, b]: &[[f32; 3]; 2]| {
        flights.iter().any(|[lo, hi]| {
            (0..2).all(|i| a[i] < hi[i] && lo[i] < b[i]) && (a[2] - hi[2]).abs() < 0.005
        })
    };
    let boxes: Vec<_> = s
        .pieces
        .iter()
        // Not the walnut beside the steps of a flight, which ends at a floor.
        .filter(|p| p.role == Role::Finish && square(p) && !models.contains(&p.model))
        .filter_map(|p| {
            Some((
                p.collision,
                p.model,
                [facade::bounds(p)?.1[0], sheet::top(p)?],
            ))
        })
        .filter(|(_, _, b)| !on_flight(b))
        .collect();
    let mut out = Vec::new();
    for (deck, d) in s.decks.iter().enumerate() {
        let walls = walls(s, d.top);
        // Whatever is built in on this floor or a little over it.
        let near = |s: &&Solid| {
            let [a, b] = fabric::corners(s);
            a[2] < d.top + 0.05 && d.top < b[2]
        };
        let furniture: Vec<_> = s.fabric.furniture().iter().filter(near).collect();
        let tight = |at: &[f32; 2]| {
            walls.iter().any(|[a, b]| {
                let by = |i: usize| (a[i] - at[i]).max(at[i] - b[i]).max(0.);
                by(0).hypot(by(1)) < BODY
            })
        };
        // The uppermost stone at a place. The leaves lie on each other.
        let highest = |at: &[f32; 2]| {
            let here = boxes.iter().filter(|(_, _, [a, b])| {
                (b[2] - d.top).abs() < 0.05 && (0..2).all(|i| a[i] <= at[i] && at[i] <= b[i])
            });
            here.max_by(|a, b| a.2[1][2].total_cmp(&b.2[1][2]))
        };
        let foot = |mut at: [f32; 2], across, tight| {
            let mut high = highest(&at);
            // What carries the floor of a room ends just inside its outer edge
            // (`paint`). A body is broader than that rim, so look beside it.
            if let Some((false, model, [a, b])) = high
                && own.contains(model)
            {
                at = std::array::from_fn(|i| at[i].clamp(a[i] + RIM, b[i] - RIM));
                high = highest(&at);
            }
            let (mut top, mut stone) = high.map_or((d.top, 0), |b| (b.2[1][2], b.1));
            if let Some(z) = stepped(&furniture, top, &at) {
                (top, stone) = (z, BUILT_IN);
            }
            Foot {
                deck,
                at,
                top,
                stone,
                across,
                tight,
            }
        };
        // Its own leaves lie within it with their faces at its height.
        let mine: Vec<_> = boxes
            .iter()
            .filter(|(solid, _, [a, b])| {
                *solid
                    && (b[2] - d.top).abs() < 0.03
                    && (0..2).all(|i| a[i] > d.seen.min[i] - 0.1 && b[i] < d.seen.max[i] + 0.1)
            })
            .map(|b| b.2)
            .collect();
        let mut pairs = Vec::new();
        for (i, a) in mine.iter().enumerate() {
            for b in &mine[i + 1..] {
                let low = [0, 1].map(|n| a[0][n].max(b[0][n]));
                let high = [0, 1].map(|n| a[1][n].min(b[1][n]));
                let wide = [high[0] - low[0], high[1] - low[1]];
                let n = usize::from(wide[1] < wide[0]);
                if wide[n] < -0.01 || wide[1 - n] < 1. {
                    continue;
                }
                // One leaf ends on the other at both sides of the lap.
                for (k, edge) in (0..PAIRS).flat_map(|k| [(k, low[n]), (k, high[n])]) {
                    let pair = |f: f32| {
                        [-BESIDE, BESIDE].map(|by| {
                            let mut p = [0.; 2];
                            p[1 - n] = low[1 - n] + wide[1 - n] * (k as f32 + f) / PAIRS as f32;
                            p[n] = edge + by;
                            p
                        })
                    };
                    // Two leaves which end together at the edge of the floor
                    // have no joint there.
                    let within = |p: &[f32; 2]| {
                        (0..2).all(|i| d.seen.min[i] + 0.05 < p[i] && p[i] < d.seen.max[i] - 0.05)
                    };
                    let usual = pair(0.5);
                    if !usual.iter().all(within) {
                        continue;
                    }
                    let near = usual.iter().any(tight);
                    pairs.push((usual, near));
                    if near {
                        // Farther along the same joint.
                        let more = [0.3, 0.7, 0.1, 0.9].map(pair).into_iter();
                        let free = |p: &[[f32; 2]; 2]| p.iter().all(|p| within(p) && !tight(p));
                        pairs.extend(more.filter(free).map(|p| (p, false)).next());
                    }
                }
            }
        }
        // Walls take many of the usual places. The others make up for them and
        // for a few more, because some looks end on furniture.
        let usual = grid(d.seen, 4);
        let near = pairs.iter().filter(|p| p.1).count();
        let free = pairs.len() - near;
        let want = (usual.len() + 2 * pairs.len()) * 21 / 20;
        let mut places = Vec::new();
        for dense in 4..=40 {
            places = grid(d.seen, dense);
            places.retain(|at| !tight(at));
            if places.len() + 2 * free >= want {
                break;
            }
        }
        out.extend(places.into_iter().map(|at| foot(at, false, false)));
        for ([a, b], tight) in pairs {
            out.extend([foot(a, false, tight), foot(b, true, tight)]);
        }
        let left = usual.into_iter().filter(tight);
        out.extend(left.map(|at| foot(at, false, true)));
    }
    out
}

/// Places over a floor, about 1.5 m apart when `dense` is 4 and closer by its
/// share of that when it is more.
pub(super) fn grid(seen: Rect, dense: usize) -> Vec<[f32; 2]> {
    /// Between two points of the grid, and the most along one side.
    const APART: f32 = 1.5;
    const MOST: usize = 14;
    let n = [0, 1].map(|i| {
        let long = seen.max[i] - seen.min[i];
        let usual = ((long / APART).ceil() as usize).clamp(1, MOST);
        (usual * dense).div_ceil(4)
    });
    let on = |i: usize, k: usize| {
        let [a, b] = [seen.min[i] + INSIDE, seen.max[i] - INSIDE];
        a + (b - a) * k as f32 / n[i] as f32
    };
    let all = (0..=n[0]).flat_map(|x| (0..=n[1]).map(move |y| [x, y]));
    all.map(|[x, y]| [on(0, x), on(1, y)]).collect()
}

/// Where a ray along one axis first meets a box, as a share of its length.
pub(super) fn meets([a, b]: [[f32; 3]; 2], [lo, hi]: [[f32; 3]; 2]) -> Option<f32> {
    let (mut near, mut far) = (0f32, 1f32);
    for i in 0..3 {
        let d = b[i] - a[i];
        if d == 0. {
            if a[i] < lo[i] || a[i] > hi[i] {
                return None;
            }
            continue;
        }
        let ends = [(lo[i] - a[i]) / d, (hi[i] - a[i]) / d];
        near = near.max(ends[0].min(ends[1]));
        far = far.min(ends[0].max(ends[1]));
    }
    (near <= far).then_some(near)
}

/// On every open side of every floor two rays from above and one from
/// outside, and on the ground two more against the base under it.
pub(super) fn kerbs(s: &Shell) -> Vec<Kerb> {
    let boxes: Vec<_> = s
        .pieces
        .iter()
        .filter_map(|p| {
            let shell = facade::bounds(p).map(|b| b.1);
            let b = shell.or_else(|| rooms::bounds(p))?;
            Some((p.role == Role::Finish, b))
        })
        .collect();
    let mut out = Vec::new();
    for d in &s.decks {
        for (n, sign) in [(1, -1.), (1, 1.), (0, -1.), (0, 1.)] {
            let edge = if sign > 0. {
                d.seen.max[n]
            } else {
                d.seen.min[n]
            };
            let [lo, hi] = [d.seen.min[1 - n], d.seen.max[1 - n]];
            let at = |x: f32, from: f32, z: f32| {
                let mut p = [x, x, z];
                p[n] = edge + sign * from;
                p
            };
            // Beside the garage, the path or the drive the floor simply goes on.
            let drive = s.drive.as_ref().map(|t| (0, t.area()));
            let open = |x: f32| {
                let p = at(x, INSIDE, 0.);
                let decks = s.decks.iter().map(|q| (q.level, q.seen));
                !decks.chain(drive).any(|(level, r)| {
                    level == d.level && (0..2).all(|i| r.min[i] < p[i] && p[i] < r.max[i])
                })
            };
            // `deep` is how far behind the edge the stone may lie. A look at
            // the base comes with its lowest and its highest place.
            let mut look = |half: usize, from: [f32; 2], z: [f32; 2], deep: [f32; 2], base| {
                let tries = (0..TRIES).map(|i| {
                    let f = i.div_ceil(2) as f32 / TRIES as f32 * 0.9;
                    let f = 0.5 + if i % 2 == 0 { f } else { -f };
                    lo + (hi - lo) * (half as f32 + f) * 0.5
                });
                let sees = |x: f32, z: [f32; 2]| {
                    let ray = [at(x, from[0], z[0]), at(x, from[1], z[1])];
                    let hits = boxes.iter().filter_map(|b| Some((meets(ray, b.1)?, b.0)));
                    let (t, stone) = hits.min_by(|a, b| a.0.total_cmp(&b.0))?;
                    let seen: [f32; 3] =
                        std::array::from_fn(|i| ray[0][i] + (ray[1][i] - ray[0][i]) * t);
                    let near = (seen[2] - d.top).abs() <= GIVE || z[0] == z[1];
                    let behind = (edge - seen[n]) * sign;
                    let beside = (deep[0]..=deep[1]).contains(&behind);
                    (stone && near && beside).then_some(Kerb { ray, seen, base })
                };
                out.extend(tries.filter(|&x| open(x)).find_map(|x| {
                    // No step may stand in front of the base lower down.
                    let low = base.map_or(z, |[low, _]: [f32; 2]| [low; 2]);
                    sees(x, low).and_then(|_| sees(x, z))
                }));
            };
            for half in 0..2 {
                let z = [d.top + 0.35, d.top - 0.25];
                look(half, [-INSIDE; 2], z, [0., INSIDE + 0.01], None);
            }
            look(1, [0.5, -0.3], [d.top - 0.045; 2], [-0.01, GIVE], None);
            let [low, high] = [SHIN - s.drop, d.top - STRIP];
            if d.level == 0 && low <= high {
                for half in 0..2 {
                    // The apron of the garage reaches a metre over its base,
                    // and its walls stand before the edge of its floor.
                    let base = Some([low, high]);
                    look(half, [0.5, -1.3], [high; 2], [-0.1, 1.2], base);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_at_a_low_built_in_compares_with_its_top() {
        let skin = Some(fabric::white(1.));
        let seen = |lo, hi| Solid {
            stops: false,
            ..Solid::between(1, lo, hi, [skin; 6])
        };
        let solid = |lo, hi| Solid {
            drawn: false,
            ..Solid::between(1, lo, hi, [None; 6])
        };
        let all = [
            // The step of a tub and the tub on it.
            solid([0., 0., 4.], [3.6, 1.8, 4.16]),
            seen([0., 0., 4.], [3.6, 1.8, 4.16]),
            solid([0.8, 0.35, 4.], [2.8, 1.45, 4.76]),
            seen([0.9, 0.44, 4.16], [2.7, 1.36, 4.26]),
            // The tray of a shower.
            seen([5., 0., 4.], [6.6, 1.2, 4.03]),
            // A wardrobe on a plinth.
            solid([8., 0., 4.], [10., 0.58, 7.2]),
            seen([8., 0., 4.], [10., 0.53, 4.08]),
            // A bench, and a strip which no foot fits on.
            solid([11., 0., 4.], [13., 0.6, 4.42]),
            seen([11., 0., 4.], [13., 0.6, 4.42]),
            seen([14., 0., 4.], [16., 0.03, 4.12]),
        ];
        let all: Vec<_> = all.iter().collect();
        for (at, top) in [
            ([0.3, 0.1], Some(4.16)),
            ([1.8, 0.9], Some(4.16)),
            ([5.8, 0.6], Some(4.03)),
            ([9., 0.3], None),
            ([12., 0.3], None),
            ([15., 0.02], None),
            ([4.5, 0.5], None),
        ] {
            let met = stepped(&all, 4.018, &at);
            let same = met
                .zip(top)
                .map_or(met == top, |(a, b)| (a - b).abs() < 0.001);
            assert!(same, "{at:?}: {met:?}, not {top:?}");
        }
    }

    #[test]
    fn a_floor_tells_where_it_is_lowest_and_highest() {
        let mut floor = Level::default();
        assert!(floor.line().starts_with("carries at +0.000 to +0.000 m"));
        assert!(floor.line().contains("; lowest none, highest none; 0 looks"));
        let white = sheet::Stone::Plaster.model();
        let grey = sheet::Stone::Grey.broad();
        let mut look = |across, tight, x, hit: Option<(f32, &str)>| {
            let foot = Foot {
                deck: 0,
                at: [x, 2.],
                top: 0.018,
                stone: mm3(grey),
                across,
                tight,
            };
            floor.add(&foot, hit.map(|(over, model)| (over, mm3(model))));
        };
        look(false, false, 1., Some((0.004, white)));
        look(true, false, 1.5, Some((-0.039, white)));
        look(false, false, 2., None);
        look(false, false, 3., Some((0.071, tread::MODEL)));
        // The same height once more does not move the place.
        look(false, false, 4., Some((0.071, white)));
        // At a wall it counts apart, even where it is worse.
        look(false, true, 5., Some((-0.12, white)));
        look(false, true, 6., None);
        let line = floor.line();
        let on = format!("on {} over", name(mm3(grey)));
        assert!(line.starts_with("carries at -0.039 to +0.071 m from what one sees at 4 points, largest step 0.043 m at 1 places along its joints; "), "{line}");
        assert!(line.contains(&format!("lowest -0.039 at 1.50 2.00 {on} {white}, highest +0.071 at 3.00 2.00 {on} {}; 1 looks met no floor; ", tread::MODEL)), "{line}");
        assert!(line.ends_with(&format!("left out 2 places in a wall or within 0.25 m of one, of which 1 met no floor, worst -0.120 at 5.00 2.00 {on} {white}")), "{line}");
        assert_eq!(name(0x2a), "000000000000002a");
    }
}
