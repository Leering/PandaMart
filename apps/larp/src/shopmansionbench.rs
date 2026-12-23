//! A stand for the stairs of `ship`: the bare model, one flight in the opening
//! of a real floor, and the largest sheet which has to carry a player beside
//! it. A test build puts it up in place of a house
//! (`LARP_MANSION_STAIR_PROBE=1`, `StairProbe.ps1`) and measures all of it with
//! the rays which check a house. Then the player walks up, around the opening
//! and down again.
use super::super::mansionplan::{
    Design,
    edit::Layout,
    shaft::{Make, Shaft},
    stair::{Check, Probe},
};
use super::super::{Prop, building};
use super::choice::Exterior;
use super::sheet::{self, Look, Stone};
use super::{
    Extra, ORIGIN, Role, Shell, WALL_HEIGHT, climb, envelope, explicit, facade, luxe, mm3, ship,
    site::Site, well, world,
};

/// Rays from one call, about as many as the object scout casts.
const BATCH: usize = 200;
/// How long the pieces may take, and the time they get to settle.
const LATE: u64 = 20_000;
const SETTLED: u64 = 1500;
/// As a contact of a house (`stair::Probe::accepts`).
const NEAR: f32 = 0.04;
/// Between two rays along a flight.
const FINE: f32 = 0.01;
/// Least head room over a nose.
const HIGH: f32 = 2.05;

/// Place of the bare model. The flight stands between it and the sheet, with
/// its head here in the house it is taken from, and moved by `BACK`.
const BARE: f32 = -19.;
const HEAD: [f32; 2] = [0., 9.];
const BACK: f32 = -4.8;
const FLIGHT: Shaft = Shaft {
    lip: HEAD,
    turn: 180,
    make: Make::Ship,
};
/// Sheets which carry a player, by their middle and scale: the largest that
/// lies under the stone of a house, and the floor before the flight. The
/// player starts and ends the walk on that.
const SHEET: Stone = Stone::Plaster;
const SHEETS: [([f32; 2], f32); 2] = [([19., 9.], sheet::EDGE), ([0., -2.5], 3.)];

type Point = [f32; 3];

/// What a row of rays is for.
#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    /// Down on a bare model from its foot to its head.
    Treads,
    /// Down on the beam which crosses the flight at the other end of its
    /// opening, along the flight.
    Beam,
    /// Only for the log: the first number is the axis along which the rays
    /// lie, the second one the axis they measure.
    Look(usize, usize),
    /// Down on every step of the finished flight.
    Walk,
    /// Up from every step to whatever is over it.
    Room,
    /// Each ray has a point to meet, on this kind of piece.
    Contacts(Kind),
    /// Down on a sheet, which has to carry a player.
    Floor,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Stairs,
    Floor,
}

#[derive(Clone, Copy, Debug)]
struct Ray {
    from: Point,
    to: Point,
    /// The piece it has to meet. None takes any.
    owner: Option<usize>,
    /// Where it has to end, for a contact.
    expected: Option<Point>,
}

struct Row {
    name: String,
    what: What,
    rays: Vec<Ray>,
    /// Where each ray ended, if it met its own piece.
    hits: Vec<Option<Point>>,
}

pub(super) struct Bench {
    pieces: Vec<Extra>,
    rows: Vec<Row>,
    began: u64,
    ready: Option<u64>,
    /// Row and ray that come next.
    next: [usize; 2],
}

/// A model on its pivot, in its natural size.
fn model(name: &str, at: Point) -> Extra {
    Extra {
        model: mm3(name),
        at: world(at),
        heading: 0.,
        nosnap: true,
        tilt: 0.,
        pitch: 0.,
        scale: 1.,
        collision: true,
        role: Role::Finish,
    }
}

fn steps(from: f32, to: f32, by: f32) -> impl Iterator<Item = f32> {
    (0..=((to - from) / by).round() as usize).map(move |i| from + i as f32 * by)
}

/// A point of the flight on the stand.
fn on_flight(p: Point) -> Point {
    moved(climb::lift(FLIGHT, 0, p))
}

fn moved([x, y, z]: Point) -> Point {
    [x, y + BACK, z]
}

/// The top floor of a small empty house around the flight, and its checks.
fn house() -> Result<(Vec<Extra>, Vec<Probe>), String> {
    let layout = |upstairs| Layout {
        upstairs,
        ..Layout::blank(14, 12, Design::default().garage)
    };
    let plans = [false, true].map(|up| layout(up).plan().map_err(|e| format!("{e:?}")));
    let plans = plans.into_iter().collect::<Result<Vec<_>, _>>()?;
    let mut shell = Shell::default();
    let inside = envelope::Inside {
        tanks: &[],
        cases: &[],
        solid: &[],
        walls: &[],
        garden: 0.,
    };
    let outside = envelope::build(&plans, &Exterior::default(), &Site::SURVEY, inside)?;
    shell.pieces = outside.pieces;
    shell.finishes = outside.finishes;
    shell.climb.shafts = vec![FLIGHT];
    climb::raise(&mut shell, &plans)?;
    // Whatever touches the flight or hangs over it, but not the ground or the
    // roof.
    let around = FLIGHT.rect([-1.3, 1.3], [-1.6, 4.4]);
    let near = |p: &&Extra| {
        facade::around_pose(p).is_some_and(|(_, [lo, hi])| {
            hi[2] > 0.1
                && lo[2] < WALL_HEIGHT + 1.
                && (0..2).all(|i| lo[i] < around.max[i] && hi[i] > around.min[i])
        })
    };
    let pieces = shell.pieces.iter().map(explicit).collect::<Vec<_>>();
    let pieces = pieces.iter().filter(near).copied().collect();
    Ok((pieces, shell.climb.probes))
}

impl Bench {
    pub fn new(now: u64) -> Result<Self, String> {
        let mut b = Self {
            pieces: Vec::new(),
            rows: Vec::new(),
            began: now,
            ready: None,
            next: [0; 2],
        };
        // No house shows the other one (`ship::MODELS`).
        b.stairs("02a", ship::MODELS[0], BARE);
        b.flight()?;
        b.floors();
        Ok(b)
    }

    fn add(&mut self, p: Extra) -> usize {
        self.pieces.push(p);
        self.pieces.len() - 1
    }

    fn row(
        &mut self,
        name: String,
        what: What,
        owner: Option<usize>,
        rays: impl Iterator<Item = [Point; 2]>,
    ) {
        let rays = rays.map(|[from, to]| Ray {
            from,
            to,
            owner,
            expected: None,
        });
        self.rows.push(Row {
            name,
            what,
            rays: rays.collect(),
            hits: Vec::new(),
        });
    }

    /// One bare model with its foot at y 0.
    fn stairs(&mut self, name: &str, id: &str, x: f32) {
        let owner = Some(self.add(model(id, [x, 0., 0.])));
        let put = move |ray: [Point; 2]| ray.map(|[u, y, z]| [x + u, y, z]);
        for u in [-0.55, 0., 0.55] {
            // From under the beam.
            let rays = steps(-0.3, 3.8, FINE).map(|y| {
                let z = ship::nose(0)[1] + y.max(0.) * 0.952;
                [[u, y, z + 1.9], [u, y, z - 0.6]]
            });
            let name = format!("{name} at {u}");
            self.row(name, What::Treads, owner, rays.map(put));
        }
        let rays = steps(0.2, 2.9, FINE).map(|y| [[0., y, 3.8], [0., y, 3.05]]);
        self.row(format!("{name} beam"), What::Beam, owner, rays.map(put));
        let rays = steps(0.4, 0.9, FINE).map(|y| [[0., y, 2.5], [0., y, 3.7]]);
        let beam = format!("{name} beam from below, y z");
        self.row(beam, What::Look(1, 2), owner, rays.map(put));
        for y in [0.65, 1.8, 3.4] {
            let rays = steps(-1.2, 1.2, 0.02).map(|u| [[u, y, 4.3], [u, y, 3.05]]);
            let name = format!("{name} beams across at {y}, x z");
            self.row(name, What::Look(0, 2), owner, rays.map(put));
        }
        for n in [3, 8, 13] {
            let [y, z] = ship::nose(n);
            let y = y + 0.09;
            let rays = steps(-1.1, 1.1, 0.02).map(|u| [[u, y, z + 1.4], [u, y, z - 0.9]]);
            let name = format!("{name} tread {}", n + 1);
            let across = format!("{name} across, x z");
            self.row(across, What::Look(0, 2), owner, rays.map(put));
            for side in [-1., 1.] {
                let rays = steps(0.1, 1.2, 0.05).map(|h| [[0., y, z + h], [side * 1.3, y, z + h]]);
                let name = format!("{name} to side {side}, z x");
                self.row(name, What::Look(2, 0), owner, rays.map(put));
            }
        }
        let rays = steps(0.4, 3.5, 0.1).map(|y| [[0., y, -0.3], [0., y, 3.6]]);
        let below = format!("{name} from below, y z");
        self.row(below, What::Look(1, 2), owner, rays.map(put));
    }

    /// The flight and the floor above it as a house gets them.
    fn flight(&mut self) -> Result<(), String> {
        let (pieces, probes) = house()?;
        let first = self.pieces.len();
        self.pieces.extend(pieces.iter().map(|p| {
            let [x, y, z] = p.at;
            Extra {
                at: [x, y + BACK, z],
                ..*p
            }
        }));
        let owner = |p: &Probe| {
            let at = world(p.owner.at);
            pieces.iter().position(|q| {
                q.model == mm3(p.owner.model) && (0..3).all(|i| (q.at[i] - at[i]).abs() < 0.001)
            })
        };
        for kind in [Kind::Stairs, Kind::Floor] {
            let of = |p: &&Probe| {
                let steps = matches!(p.check, Check::Ramp | Check::Guard);
                steps == (kind == Kind::Stairs)
            };
            let rays = probes.iter().filter(of).filter_map(|p| {
                let [from, to, expected] = [p.from, p.to, p.expected].map(moved);
                Some(Ray {
                    from,
                    to,
                    owner: Some(first + owner(p)?),
                    expected: Some(expected),
                })
            });
            self.rows.push(Row {
                name: format!("flight on {kind:?}"),
                what: What::Contacts(kind),
                rays: rays.collect(),
                hits: Vec::new(),
            });
        }
        let run = FLIGHT.size().run;
        for u in [-0.6, 0., 0.6] {
            let along = || steps(0.02, run - 0.01, 0.02);
            let rays = along().map(|v| {
                let z = ship::height(v);
                [[u, v, z + 0.8], [u, v, z - 0.5]].map(on_flight)
            });
            self.row(format!("flight walk at {u}"), What::Walk, None, rays);
            let rays = along().map(|v| {
                let z = ship::height(v);
                [[u, v, z + 0.3], [u, v, z + 4.]].map(on_flight)
            });
            self.row(format!("flight head room at {u}"), What::Room, None, rays);
        }
        // Down on the edge of the opening and the beam in it.
        let up = WALL_HEIGHT + 0.5;
        let far = well::cut(FLIGHT.make).far;
        for v in [far - 0.08, 1.5, -0.03] {
            let rays = steps(-1.3, 1.3, 0.02).map(|u| [[u, v, up], [u, v, up - 1.2]]);
            let name = format!("flight edge at {v:.2} from the head, x z");
            self.row(name, What::Look(0, 2), None, rays.map(|r| r.map(on_flight)));
        }
        let rays = steps(-0.3, far + 0.3, 0.02).map(|v| [[0., v, up], [0., v, up - 0.7]]);
        let rays = rays.map(|r| r.map(on_flight));
        self.row("flight edges, y z".into(), What::Look(1, 2), None, rays);
        Ok(())
    }

    /// A large sheet, and the floor before the flight.
    fn floors(&mut self) {
        let grid = |half: [f32; 2]| {
            steps(-0.9, 0.9, 0.3)
                .flat_map(move |a| steps(-0.9, 0.9, 0.3).map(move |b| [a * half[0], b * half[1]]))
        };
        for (at, k) in SHEETS {
            let [x, y] = at;
            let z = well::FACE - envelope::PROUD;
            let p = sheet::leaf(SHEET, [x, y, z], Look::Up, false, k);
            let owner = self.add(Extra {
                collision: true,
                ..p
            });
            let half = SHEET.size().map(|v| v * k * 0.5);
            // The lowest steps stand on the floor before the flight.
            let to = if x == 0. { 0.1 } else { f32::MAX };
            let rays = grid(half).map(|[a, b]| [x + a, y + b]);
            let rays = rays.filter(|p| p[1] < to).map(|[x, y]| Ray {
                from: [x, y, 0.8],
                to: [x, y, -0.8],
                owner: Some(owner),
                expected: Some([x, y, z]),
            });
            self.rows.push(Row {
                name: format!("sheet x{k}"),
                what: What::Floor,
                rays: rays.collect(),
                hits: Vec::new(),
            });
        }
    }

    pub fn pieces(&self) -> Vec<Extra> {
        self.pieces.clone()
    }

    /// Where the player stands before the foot of the flight and after its
    /// head, as `climb::Climb::ends`.
    pub fn ends() -> [Point; 2] {
        let foot = FLIGHT.size().run + 1.;
        let ends = [[0., foot, 1.05], [0., -1.2, WALL_HEIGHT + 1.05]];
        ends.map(|p| world(on_flight(p)))
    }

    /// Cast the next rays. True once everything is measured or has failed.
    ///
    /// # Safety
    /// Only on the current room maker's script thread.
    pub unsafe fn step(&mut self, image: usize, props: &[Prop], now: u64) -> bool {
        let live = |p: &Extra| luxe::live(props, now, *p);
        if self.ready.is_none() {
            let missing: Vec<_> = self.pieces.iter().filter(|p| live(p).is_none()).collect();
            if !missing.is_empty() && now < self.began + LATE {
                return false;
            }
            for p in missing {
                tracing::warn!("stair probe: {:#018x} was not made", p.model);
            }
            self.ready = Some(now);
        }
        if self.ready.is_some_and(|t| now < t + SETTLED) {
            return false;
        }
        let owners: Vec<_> = self.pieces.iter().map(live).collect();
        for _ in 0..BATCH {
            let [row, ray] = self.next;
            let Some(r) = self.rows.get_mut(row) else {
                break;
            };
            let Some(&Ray {
                from, to, owner, ..
            }) = r.rays.get(ray)
            else {
                self.next = [row + 1, 0];
                continue;
            };
            // SAFETY: by contract.
            let hit = unsafe { building::contact(image, world(from), world(to)) };
            r.hits.push(
                hit.filter(|h| owner.is_none_or(|i| owners[i] == Some(h.0)))
                    .map(|h| std::array::from_fn(|i| h.1[i] - ORIGIN[i])),
            );
            self.next[1] += 1;
        }
        if self.next[0] < self.rows.len() {
            return false;
        }
        for line in report(&self.rows) {
            tracing::info!("stair probe: {line}");
        }
        true
    }
}

/// Where every tread begins and how high it is, in a row of rays along a
/// flight. A slope gives none, for no part of it is level for 6 cm.
fn treads(hits: impl Iterator<Item = [f32; 2]>) -> Vec<[f32; 2]> {
    let mut out: Vec<([f32; 2], f32)> = Vec::new();
    for [at, z] in hits {
        match out.last_mut() {
            Some((t, end)) if (z - t[1]).abs() < 0.03 => *end = at,
            _ => out.push(([at, z], at)),
        }
    }
    out.retain(|(t, end)| (end - t[0]).abs() > 0.055);
    out.into_iter().map(|t| t.0).collect()
}

/// Do these treads lie where the house expects them?
fn expected(found: &[[f32; 2]]) -> bool {
    let near = |a: [f32; 2], b: [f32; 2]| (0..2).all(|i| (a[i] - b[i]).abs() < NEAR);
    found.len() < ship::TREADS + 3
        && (0..ship::TREADS).all(|n| found.iter().any(|&t| near(t, ship::nose(n))))
}

/// The results as lines for the log, with the answer at the end.
fn report(rows: &[Row]) -> Vec<String> {
    let mut out = Vec::new();
    // Steps and floor, as in `Kind`.
    let mut good = [true; 2];
    let list = |all: &[[f32; 2]]| {
        let all: Vec<_> = all.iter().map(|[a, b]| format!("{a:.3} {b:.3}")).collect();
        all.join(", ")
    };
    let word = |ok: bool| if ok { "as expected" } else { "NOT as expected" };
    for r in rows {
        let name = &r.name;
        let ends = || r.rays.iter().zip(&r.hits);
        let met = || ends().filter_map(|(ray, hit)| Some((ray, (*hit)?)));
        let [count, of] = [met().count(), r.rays.len()];
        // Distance from the head of the finished flight.
        let from_head = |y: f32| HEAD[1] + BACK - y;
        out.push(match r.what {
            What::Treads => {
                let found = treads(met().map(|(ray, h)| [ray.from[1], h[2]]));
                let ok = expected(&found);
                good[0] &= ok;
                format!(
                    "{name}: {count} of {of} rays, {} treads {}, y z: {}",
                    found.len(),
                    word(ok),
                    list(&found)
                )
            }
            What::Beam => {
                let ends = met().fold([[f32::MAX; 2], [f32::MIN; 2]], |[lo, hi], (ray, h)| {
                    let p = [ray.from[1], h[2]];
                    [
                        [lo[0].min(p[0]), lo[1].min(p[1])],
                        [hi[0].max(p[0]), hi[1].max(p[1])],
                    ]
                });
                let [[lo, _], [hi, z]] = ends;
                // It has to lie inside the floor behind the lining.
                let far = well::cut(FLIGHT.make).end();
                let hidden = ship::from_head(hi) > far && ship::over_floor(z) < well::FACE;
                let ok = count > 0 && (hi - lo) < 0.3 && hidden;
                good[0] &= ok;
                let [a, b] = [hi, lo].map(ship::from_head);
                format!(
                    "{name}: {lo:.3} to {hi:.3}, in a house {a:.3} to {b:.3} m from the head \
                     and the floor from {far:.3}, its top {:.3} m over the deck, {}",
                    ship::over_floor(z),
                    word(ok)
                )
            }
            What::Look(along, seen) => {
                let ends = ends().map(|(ray, hit)| {
                    let z = hit.map_or("-".into(), |h| format!("{:.3}", h[seen]));
                    format!("{:.2} {z}", ray.from[along])
                });
                format!("{name}: {}", ends.collect::<Vec<_>>().join(", "))
            }
            What::Walk => {
                let mut found = treads(met().map(|(ray, h)| [from_head(ray.from[1]), h[2]]));
                found.sort_by(|a, b| a[1].total_cmp(&b[1]));
                let rises: Vec<_> = found
                    .iter()
                    .map(|t| t[1])
                    .chain([WALL_HEIGHT + well::FACE])
                    .scan(well::FACE, |last, z| {
                        let rise = z - *last;
                        *last = z;
                        Some(rise)
                    })
                    .collect();
                let ok = found.len() == ship::steps().count()
                    && rises.iter().all(|r| (0.16..0.225).contains(r));
                good[0] &= ok;
                let rises: Vec<_> = rises.iter().map(|r| format!("{r:.3}")).collect();
                format!(
                    "{name}: {} rises {}: {}",
                    rises.len(),
                    word(ok),
                    rises.join(" ")
                )
            }
            What::Room => {
                let free = met().map(|(ray, h)| {
                    let v = from_head(ray.from[1]);
                    [h[2] - ship::height(v), v]
                });
                let least = free.min_by(|a, b| a[0].total_cmp(&b[0]));
                let [room, v] = least.unwrap_or([0.; 2]);
                let ok = room > HIGH;
                good[0] &= ok;
                format!(
                    "{name}: least {room:.3} m at {v:.2} from the head, {}",
                    word(ok)
                )
            }
            What::Contacts(kind) => {
                let mut fine = 0;
                let mut missed = Vec::new();
                for (ray, hit) in ends() {
                    let to = ray.expected.unwrap_or(ray.to);
                    if hit.is_some_and(|h| (0..3).all(|i| (h[i] - to[i]).abs() < NEAR)) {
                        fine += 1;
                    } else {
                        missed.push(format!("{to:.3?} hit {hit:.3?}"));
                    }
                }
                good[kind as usize] &= fine == of;
                format!("{name}: {fine} of {of} contacts{}", {
                    let list = missed.join(", ");
                    if list.is_empty() {
                        list
                    } else {
                        format!(", missed {list}")
                    }
                })
            }
            What::Floor => {
                let all = met().map(|(ray, h)| h[2] - ray.expected.map_or(0., |p| p[2]));
                let [lo, hi] = all.fold([f32::MAX, f32::MIN], |a, v| [a[0].min(v), a[1].max(v)]);
                let ok = count == of && lo.abs().max(hi.abs()) < NEAR;
                good[Kind::Floor as usize] &= ok;
                format!("{name}: {count} of {of} rays end on it, {lo:.3} to {hi:.3} m off")
            }
        });
    }
    let word = |ok: bool| if ok { "yes" } else { "no" };
    let [stairs, floor] = good;
    let make = if stairs && floor { "ship" } else { "oak" };
    out.push(format!(
        "result: steps {}, floor carries {}, use {make}",
        word(stairs),
        word(floor)
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bench as `ship` expects it, every ray on its own piece.
    fn ideal(b: &mut Bench) {
        let far = well::cut(FLIGHT.make).far;
        let under = |v: f32| {
            ship::steps()
                .filter(move |s| s[0] >= v - 0.001)
                .map(|s| s[1])
        };
        for r in &mut b.rows {
            let hit = |ray: &Ray| {
                let [x, y, _] = ray.from;
                let v = HEAD[1] + BACK - y;
                match r.what {
                    What::Treads => {
                        let mut up = (0..ship::TREADS).rev().map(ship::nose);
                        let z = up.find(|n| n[0] <= y + 0.0001)?[1];
                        Some([x, y, z])
                    }
                    What::Beam => {
                        let on = (0.605..0.655).contains(&y);
                        on.then_some([x, y, 3.405])
                    }
                    What::Walk => Some([x, y, under(v).fold(0., f32::max)]),
                    What::Room => (v > far).then_some([x, y, 3.58]),
                    What::Floor | What::Contacts(_) => ray.expected,
                    What::Look(..) => None,
                }
            };
            r.hits = r.rays.iter().map(hit).collect();
        }
    }

    fn last(b: &Bench) -> String {
        report(&b.rows).pop().unwrap()
    }

    #[test]
    fn the_stair_probe_names_the_stairs_which_a_house_may_have() {
        let mut b = Bench::new(0).unwrap();
        let rays: usize = b.rows.iter().map(|r| r.rays.len()).sum();
        // The bare flight, 14 parts of the one in a house, 6 strips in its
        // opening, 14 leaves around that, 3 sheets in the edge of the floor
        // and 2 sheets for the player.
        assert!(
            b.pieces.len() <= 40 && rays < 12_000,
            "{} {rays}",
            b.pieces.len()
        );
        // The head of the flight is among the contacts, and its floor.
        let count = |k| {
            let row = b.rows.iter().find(|r| r.what == What::Contacts(k));
            row.unwrap().rays.len()
        };
        assert!(count(Kind::Stairs) > 40 && count(Kind::Floor) >= 6);
        ideal(&mut b);
        let mut all = report(&b.rows);
        all.retain(|l| l.contains("NOT"));
        assert!(all.is_empty(), "{all:#?}");
        assert!(last(&b).ends_with("use ship"), "{}", last(&b));
        // A hole in the floor is as bad as one in the steps.
        let sheet = b.rows.iter_mut().find(|r| r.what == What::Floor).unwrap();
        assert_eq!(sheet.hits.len(), 49);
        sheet.hits[24] = None;
        assert!(last(&b).ends_with("steps yes, floor carries no, use oak"));
        for what in [What::Treads, What::Walk, What::Beam, What::Room] {
            let mut b = Bench::new(0).unwrap();
            ideal(&mut b);
            let row = b.rows.iter_mut().find(|r| r.what == what).unwrap();
            for (ray, hit) in row.rays.iter().zip(&mut row.hits) {
                let [x, y, _] = ray.from;
                let v = HEAD[1] + BACK - y;
                let z = match what {
                    // A slope in place of the steps does not pass for them.
                    What::Treads => 0.206 + y * 0.945,
                    What::Walk => ship::height(v),
                    What::Room => ship::height(v) + 1.9,
                    // A beam all over the steps.
                    _ => 3.405,
                };
                *hit = Some([x, y, z]);
            }
            assert!(last(&b).starts_with("result: steps no"), "{what:?}");
            assert!(last(&b).ends_with("use oak"));
        }
    }

    /// The stops of the player in `StairProbe.ps1`, on the stand.
    const FOOT: Point = [0., -0.8, 1.05];
    const STOPS: [Point; 6] = [
        [0., 5.4, 5.05],
        [-1.8, 5.4, 5.05],
        [-1.8, 0.6, 5.05],
        [1.8, 0.6, 5.05],
        [1.8, 5.4, 5.05],
        [0., 5.4, 5.05],
    ];

    #[test]
    fn the_player_has_a_floor_on_the_whole_walk_over_the_stand() {
        let ends = Bench::ends();
        for (a, b) in ends.iter().zip([world(FOOT), world(STOPS[0])]) {
            assert!((0..3).all(|i| (a[i] - b[i]).abs() < 0.01), "{a:?} {b:?}");
        }
        let b = Bench::new(0).unwrap();
        let boxes = b.pieces.iter().filter(|p| p.collision);
        let boxes: Vec<_> = boxes
            .filter_map(|p| Some((p, facade::around_pose(p)?.1)))
            .collect();
        // A shoulder beside the middle of the player.
        let around = [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]];
        let stands = |[x, y, z]: Point| {
            for [u, v] in around {
                let at = [x + u, y + v, z];
                let over = |m: &[Point; 2]| (0..2).all(|i| m[0][i] < at[i] && at[i] < m[1][i]);
                let floor = z - 1.05;
                let tops = boxes.iter().filter(|(_, m)| over(m));
                let mut tops = tops.map(|(_, m)| m[1][2]);
                assert!(
                    tops.any(|t| (t - floor).abs() < 0.04),
                    "no floor at {x} {y}"
                );
                // Nothing to run into on that floor.
                let free = |(_, m): &&(&Extra, [Point; 2])| {
                    over(m) && m[1][2] > at[2] - 0.7 && m[0][2] < at[2] + 0.8
                };
                let wall = boxes.iter().find(free);
                assert!(wall.is_none(), "{wall:?} at {x} {y}");
            }
        };
        stands(FOOT);
        for leg in STOPS.windows(2) {
            let long = (0..2)
                .map(|i| (leg[1][i] - leg[0][i]).abs())
                .fold(0., f32::max);
            for t in steps(0., 1., 0.1 / long) {
                stands(std::array::from_fn(|i| {
                    leg[0][i] + (leg[1][i] - leg[0][i]) * t.min(1.)
                }));
            }
        }
    }

    /// A step in front of the floor made the probe say that it does not carry.
    #[test]
    fn nothing_lies_over_the_sheets_which_have_to_carry() {
        let b = Bench::new(0).unwrap();
        let solid = b.pieces.iter().enumerate().filter(|(_, p)| p.collision);
        let boxes: Vec<_> = solid
            .filter_map(|(i, p)| Some((i, facade::around_pose(p)?.1)))
            .collect();
        let of = |r: &&Row| r.what == What::Floor;
        for r in b.rows.iter().filter(of) {
            assert!(r.rays.len() >= 35, "{} {}", r.name, r.rays.len());
            for ray in &r.rays {
                let [x, y, z] = ray.expected.unwrap();
                let over = boxes.iter().find(|(i, [lo, hi])| {
                    let at = [x, y];
                    let covers = (0..2).all(|i| lo[i] < at[i] && at[i] < hi[i]);
                    Some(*i) != ray.owner && covers && hi[2] > z && lo[2] < ray.from[2]
                });
                assert!(over.is_none(), "{} at {x} {y}: {over:?}", r.name);
            }
        }
    }

    #[test]
    fn nothing_on_the_stand_touches_the_next_thing() {
        let b = Bench::new(0).unwrap();
        let boxes: Vec<_> = b
            .pieces
            .iter()
            .filter_map(|p| Some((p, facade::around_pose(p)?.1)))
            .collect();
        assert_eq!(boxes.len(), b.pieces.len());
        // The flight and the floor around it belong together.
        let one = |[a, _]: &[Point; 2]| (-9.0..8.).contains(&a[0]);
        for (i, (p, m)) in boxes.iter().enumerate() {
            for (q, n) in &boxes[..i] {
                let apart = (0..3).any(|i| m[1][i] < n[0][i] || n[1][i] < m[0][i]);
                assert!(apart || one(m) && one(n), "{p:?} {q:?}");
            }
        }
    }
}
