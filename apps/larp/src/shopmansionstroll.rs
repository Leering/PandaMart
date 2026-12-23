//! The way of a player on foot from the open front door up every flight of
//! stairs into the upper hall and back out, for the record of a drawing. The
//! task of the game which walks him there goes straight and knows nothing of
//! the furniture, so every leg here is free of it.
use super::super::mansionplan::{Entrance, Plan, Rect, shaft::Shaft};
use super::house::House;
use super::{WALL_HEIGHT, facade, rooms, well};
use std::collections::VecDeque;

/// Room on each side of him, half his breadth and what he may miss a line by.
/// A narrow front door leaves less.
const BESIDE: [f32; 2] = [0.45, 0.32];
/// What a foot steps over, and what hangs over the head.
const TALL: [f32; 2] = [0.30, 1.85];
/// Every place on a floor which is tried.
const GRID: f32 = 0.25;
/// `Trial::can_walk` lets nobody go further than 12 m at once.
const FURTHEST: f32 = 11.;
/// He coasts this far past his goal, 0.51 to 0.58 m (`travel::aim`).
const COAST: f32 = 0.5;
/// A player's own place is this high over a floor.
const HIP: f32 = 1.05;

/// One straight walk, in metres of the drawing.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Leg {
    pub name: String,
    pub from: [f32; 3],
    pub to: [f32; 3],
}

impl Leg {
    pub fn long(&self) -> f32 {
        (0..3)
            .map(|i| (self.to[i] - self.from[i]).powi(2))
            .sum::<f32>()
            .sqrt()
    }

    /// Where to send him, so that he stops at the end.
    pub fn aim(&self) -> [f32; 3] {
        let d = [0, 1].map(|i| self.to[i] - self.from[i]);
        let flat = d[0].hypot(d[1]);
        let short = COAST.min(flat * 0.4) / flat.max(0.01);
        [
            self.to[0] - d[0] * short,
            self.to[1] - d[1] * short,
            self.to[2],
        ]
    }
}

/// What a player runs into on one floor.
struct Level {
    house: Rect,
    solid: Vec<Rect>,
    beside: f32,
}

fn gap(r: &Rect, p: [f32; 2]) -> f32 {
    let d = [0, 1].map(|i| (r.min[i] - p[i]).max(p[i] - r.max[i]).max(0.));
    d[0].hypot(d[1])
}

fn flat(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Level {
    fn new(h: &House, level: usize, beside: f32) -> Self {
        let base = level as f32 * WALL_HEIGHT;
        let boxes = h.shell.pieces.iter().filter_map(|p| {
            let p = super::explicit(p);
            match facade::around_pose(&p) {
                Some((_, b)) => p.collision.then_some(b),
                None => rooms::bounds(&p),
            }
        });
        let boxes = boxes.filter(|[a, b]| a[2] < base + TALL[1] && b[2] > base + TALL[0]);
        let mut solid: Vec<_> = boxes
            .map(|[a, b]| Rect::between([a[0], a[1]], [b[0], b[1]]))
            .collect();
        // Nothing stands in the open end of a flight which comes up here.
        let below = level
            .checked_sub(1)
            .and_then(|l| h.shell.climb.shafts.get(l));
        solid.extend(below.map(|s| {
            let cut = well::cut(s.make);
            s.rect([-cut.half, cut.half], [cut.lip, cut.end()])
        }));
        Self {
            house: h.plans[level].house,
            solid,
            beside,
        }
    }

    fn free(&self, p: [f32; 2]) -> bool {
        self.solid.iter().all(|r| gap(r, p) > self.beside)
    }

    fn open(&self, a: [f32; 2], b: [f32; 2]) -> bool {
        let n = (flat(a, b) / 0.05).ceil().max(1.);
        (0..=n as usize).all(|i| {
            let t = i as f32 / n;
            self.free([0, 1].map(|j| a[j] + (b[j] - a[j]) * t))
        })
    }

    /// At most three straight legs from one place to another, none of them so
    /// short that he coasts past its end.
    fn few(&self, from: [f32; 2], to: [f32; 2]) -> Option<Vec<[f32; 2]>> {
        const STEP: f32 = 0.5;
        const SHORT: f32 = 1.5;
        let cost = |way: &[[f32; 2]]| {
            let legs = way.windows(2).map(|w| flat(w[0], w[1]));
            legs.map(|l| if l < SHORT { l + 5. } else { l })
                .sum::<f32>()
        };
        let leg = |a, b| flat(a, b) <= FURTHEST && self.open(a, b);
        if leg(from, to) {
            return Some(vec![from, to]);
        }
        let Rect { min, max } = self.house;
        let count = [0, 1].map(|i| ((max[i] - min[i]) / STEP) as usize);
        let cells = (1..count[1]).flat_map(|y| (1..count[0]).map(move |x| [x, y]));
        let cells: Vec<_> = cells
            .map(|c| (c, [0, 1].map(|i| min[i] + c[i] as f32 * STEP)))
            .filter(|c| self.free(c.1))
            .collect();
        let near = |p| cells.iter().filter(move |c| leg(p, c.1));
        let [start, end]: [Vec<_>; 2] = [from, to].map(|p| near(p).collect());
        let two = start.iter().filter(|c| leg(c.1, to));
        let two = two.map(|c| vec![from, c.1, to]);
        let two = two.min_by(|a, b| cost(a).total_cmp(&cost(b)));
        // Every whole metre is enough for three.
        let whole = |c: &&&([usize; 2], [f32; 2])| c.0[0] % 2 + c.0[1] % 2 == 0;
        two.or_else(|| {
            let end: Vec<_> = end.iter().filter(whole).collect();
            let start = start.iter().filter(whole);
            let all = start.flat_map(|a| end.iter().map(|b| vec![from, a.1, b.1, to]));
            let mut all: Vec<_> = all.map(|w| (cost(&w), w)).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            all.into_iter().map(|w| w.1).find(|w| leg(w[1], w[2]))
        })
    }

    /// Straight legs from one place to the first of `goals` that can be
    /// reached.
    fn way(&self, from: [f32; 2], goals: &[[f32; 2]]) -> Option<Vec<[f32; 2]>> {
        let count = [0, 1].map(|i| ((self.house.max[i] - self.house.min[i]) / GRID) as usize + 1);
        let at = |c: [usize; 2]| [0, 1].map(|i| self.house.min[i] + c[i] as f32 * GRID);
        let index = |c: [usize; 2]| c[1] * count[0] + c[0];
        let mut before = vec![None; count[0] * count[1]];
        let mut queue = VecDeque::new();
        let near = |c: [usize; 2], p: [f32; 2]| flat(at(c), p) < GRID * 1.5 && self.open(at(c), p);
        for y in 0..count[1] {
            for x in 0..count[0] {
                if near([x, y], from) {
                    before[index([x, y])] = Some([x, y]);
                    queue.push_back([x, y]);
                }
            }
        }
        while let Some(c) = queue.pop_front() {
            for [dx, dy] in [
                [1, 0],
                [-1, 0],
                [0, 1],
                [0, -1],
                [1, 1],
                [1, -1],
                [-1, 1],
                [-1, -1],
            ] {
                let next = [c[0].wrapping_add_signed(dx), c[1].wrapping_add_signed(dy)];
                if next[0] < count[0]
                    && next[1] < count[1]
                    && before[index(next)].is_none()
                    && self.open(at(c), at(next))
                {
                    before[index(next)] = Some(c);
                    queue.push_back(next);
                }
            }
        }
        goals.iter().find_map(|&goal| {
            let all = (0..count[1]).flat_map(|y| (0..count[0]).map(move |x| [x, y]));
            let mut c = all
                .filter(|&c| before[index(c)].is_some() && near(c, goal))
                .min_by(|a, b| flat(at(*a), goal).total_cmp(&flat(at(*b), goal)))?;
            let mut all = vec![goal, at(c)];
            while let Some(b) = before[index(c)].filter(|&b| b != c) {
                c = b;
                all.push(at(c));
            }
            all.push(from);
            all.reverse();
            if let Some(way) = self.few(from, goal) {
                return Some(way);
            }
            // As few corners as there can be from one end to the other.
            let mut out = vec![from];
            let mut i = 0;
            while i + 1 < all.len() {
                let far = (i + 1..all.len()).rev().find(|&j| {
                    j == i + 1 || flat(all[i], all[j]) <= FURTHEST && self.open(all[i], all[j])
                })?;
                out.push(all[far]);
                i = far;
            }
            Some(out)
        })
    }
}

/// Before the door of every room, the first one first.
fn doors(plan: &Plan) -> Vec<[f32; 2]> {
    let rooms = plan.rooms.iter().filter_map(|r| {
        let (axis, sign) = r.inward(plan)?;
        let mut doors = plan.doors.iter();
        let door = doors.find(|d| d.entrance == Entrance::Room(r.id))?;
        let mut at = door.span.center();
        at[axis] -= sign;
        Some(at)
    });
    let [x, y] = plan.house.center();
    let [_, back] = plan.house.max;
    // A floor without a room has only its hall.
    let hall = [[x, y], [x, back - 1.5], [x, plan.house.min[1] + 1.5]];
    rooms.chain(hall).collect()
}

/// All legs in the order they are walked.
pub(super) fn legs(h: &House) -> Result<Vec<Leg>, String> {
    let shafts: &[Shaft] = &h.shell.climb.shafts;
    let front = h.plans[0].doors.iter();
    let front = front
        .clone()
        .find(|d| matches!(d.entrance, Entrance::Front(_)));
    let front = front.ok_or("no front door")?.span.center();
    let lift = |p: [f32; 2], level: usize| [p[0], p[1], level as f32 * WALL_HEIGHT + HIP];
    let foot = |s: Shaft| s.point(0., s.size().run + 1.);
    let head = |s: Shaft| s.point(0., -1.2);
    let mut up = Vec::new();
    // Between the open leaves of the front door, or beside the only one.
    let mut at = [front[0], front[1] + 0.4];
    let door = Level::new(h, 0, 0.);
    let room = |x: f32| {
        let p = [x, front[1] + 0.4];
        door.solid.iter().map(|r| gap(r, p)).fold(1., f32::min)
    };
    let mut best = room(at[0]);
    for i in -4..=4 {
        let x = front[0] + i as f32 * 0.1;
        if room(x) > best + 0.05 {
            (best, at[0]) = (room(x), x);
        }
    }
    for (level, _) in h.plans.iter().enumerate() {
        let goals = match shafts.get(level) {
            Some(&s) => vec![foot(s)],
            None => doors(&h.plans[level]),
        };
        let mut ways = BESIDE.iter().map(|&b| Level::new(h, level, b));
        let way = ways.find_map(|f| f.way(at, &goals));
        let way = way.ok_or_else(|| format!("floor {}: no free way", level + 1))?;
        let ends = way.windows(2).enumerate();
        up.extend(ends.map(|(i, w)| Leg {
            name: format!("floor{}{}", level + 1, (b'a' + i as u8) as char),
            from: lift(w[0], level),
            to: lift(w[1], level),
        }));
        if let Some(&s) = shafts.get(level) {
            up.push(Leg {
                name: format!("up{}", level + 1),
                from: lift(foot(s), level),
                to: lift(head(s), level + 1),
            });
            at = head(s);
        }
    }
    let down = up.iter().rev().map(|l| Leg {
        name: match l.name.strip_prefix("up") {
            Some(n) => format!("down{n}"),
            None => l.name.replace("floor", "back"),
        },
        from: l.to,
        to: l.from,
    });
    let down: Vec<_> = down.collect();
    up.extend(down);
    Ok(up)
}

#[test]
fn a_player_walks_from_the_front_door_into_the_upper_hall_and_back() {
    use super::house::{Choices, resolve, tests::GAME};
    use super::property::{Dice, drawn, sketch, storey};
    use super::site::Site;
    let mut houses = Vec::new();
    for seed in 1..40 {
        let mut d = Dice(seed * 6_607);
        let (mut l, mut floors) = sketch(&mut d);
        if floors.len() < 2 {
            floors.push(storey(&mut d, &mut l));
        }
        floors.truncate(2);
        l.rooms.clear();
        houses.extend(drawn(&l, &floors).map(|p| (seed, p)));
    }
    houses.push((0, super::house::tests::control()));
    let mut walked = 0;
    let mut stuck = Vec::new();
    for (seed, plans) in &houses {
        let Ok(h) = resolve(plans, Choices::default(), Site::SURVEY, GAME) else {
            continue;
        };
        if h.shell.climb.shafts.is_empty() {
            continue;
        }
        let legs = match legs(&h) {
            Ok(legs) => legs,
            Err(why) => {
                stuck.push((*seed, why));
                continue;
            }
        };
        for w in legs.windows(2) {
            assert_eq!(w[0].to, w[1].from);
        }
        assert_eq!(legs[0].from, legs[legs.len() - 1].to);
        assert!(legs.iter().any(|l| l.to[2] > WALL_HEIGHT + 1.));
        for l in &legs {
            // `Trial::can_walk` allows this.
            let level = (l.from[2] - l.to[2]).abs() < 0.01;
            assert!(!level || l.long() < 12., "seed {seed}: {l:?}");
            let short = flat([l.aim()[0], l.aim()[1]], [l.to[0], l.to[1]]);
            assert!(short < 0.51, "seed {seed}: {l:?}");
            if !level {
                continue;
            }
            // Nothing stands within 0.2 m of him on both axes, from the knee to
            // the head.
            let base = l.from[2] - HIP;
            for i in 0..=50 {
                let t = i as f32 / 50.;
                let p = [0, 1].map(|j| l.from[j] + (l.to[j] - l.from[j]) * t);
                for q in &h.shell.pieces {
                    let q = super::explicit(q);
                    let b = facade::around_pose(&q).filter(|_| q.collision).map(|b| b.1);
                    let Some([a, b]) = b.or_else(|| rooms::bounds(&q)) else {
                        continue;
                    };
                    let beside = (0..2).any(|j| p[j] < a[j] - 0.2 || b[j] + 0.2 < p[j]);
                    let past = b[2] < base + 0.31 || a[2] > base + 1.8;
                    assert!(
                        beside || past,
                        "seed {seed}: {p:?} {:x} {a:?} {b:?}",
                        q.model
                    );
                }
            }
        }
        walked += 1;
    }
    assert!(stuck.is_empty(), "{stuck:?}");
    assert!(walked > 15, "{walked}");
}
