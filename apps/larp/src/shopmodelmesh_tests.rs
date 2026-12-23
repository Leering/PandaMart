//! Tests of the shapes. The expected numbers come from calculating by hand or
//! from a second, slow and plain method in this file, which shares no code
//! with the generator.
use super::sample::*;
use super::*;

/// A triangle in the house's own metres.
#[derive(Clone, Copy)]
struct Tri {
    at: [V3; 3],
    normal: V3,
    look: Look,
    floor: usize,
}

fn minus(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}

fn length(a: V3) -> f64 {
    dot(a, a).sqrt()
}

impl Tri {
    fn double(&self) -> V3 {
        cross(minus(self.at[1], self.at[0]), minus(self.at[2], self.at[0]))
    }

    fn area(&self) -> f64 {
        length(self.double()) / 2.
    }

    /// Where a ray meets it, in lengths of `way`.
    fn hit(&self, from: V3, way: V3) -> Option<f64> {
        let n = self.double();
        let down = dot(n, way);
        if down.abs() < 1e-12 {
            return None;
        }
        let t = dot(n, minus(self.at[0], from)) / down;
        let p: V3 = std::array::from_fn(|i| from[i] + way[i] * t);
        self.holds(p, 0.).then_some(t)
    }

    /// Whether a point of its plane lies in it, by more than `inside`.
    fn holds(&self, p: V3, inside: f64) -> bool {
        let n = self.double();
        (0..3).all(|i| {
            let (a, b) = (self.at[i], self.at[(i + 1) % 3]);
            let edge = minus(b, a);
            dot(cross(edge, minus(p, a)), n) / (length(edge) * length(n)) > inside
        })
    }
}

fn triangles_of(house: &House) -> Vec<Tri> {
    let mut out = Vec::new();
    for s in &house.storeys {
        for (look, m) in &s.meshes {
            for t in m.indices.chunks(3) {
                let v = [0, 1, 2].map(|i| m.vertices[usize::from(t[i])]);
                out.push(Tri {
                    at: v.map(|v| {
                        std::array::from_fn(|i| f64::from(v.at[i]) + f64::from(s.origin[i]))
                    }),
                    normal: v[0].normal.map(f64::from),
                    look: *look,
                    floor: s.floor,
                });
            }
        }
    }
    out
}

fn area(t: &[Tri]) -> f64 {
    t.iter().map(Tri::area).sum()
}

/// Six times the volume over each triangle, seen from `from`.
fn volume(t: &[Tri], from: V3) -> f64 {
    t.iter()
        .map(|t| {
            let [a, b, c] = t.at.map(|p| minus(p, from));
            dot(a, cross(b, c)) / 6.
        })
        .sum()
}

/// How often each edge is used, there and back, in tenths of a millimetre.
fn edges_of(t: &[Tri]) -> BTreeMap<[[i64; 3]; 2], [usize; 2]> {
    let mut out = BTreeMap::new();
    for t in t {
        let p = t.at.map(|p| p.map(|v| (v * 1e4).round() as i64));
        for i in 0..3 {
            let (a, b) = (p[i], p[(i + 1) % 3]);
            let back = usize::from(b < a);
            out.entry([a.min(b), a.max(b)]).or_insert([0; 2])[back] += 1;
        }
    }
    out
}

/// Everything that has to be true of the meshes of any house. Without tilted
/// parts every corner lies in the plane of its face.
fn sound(house: &House) {
    sound_within(house, 1e-5);
}

/// All corners lie on a grid of 0.1 mm, so one of a tilted face is off by up
/// to half the way across a cell, sqrt(3) * 0.05 = 0.087 mm, and two of them
/// by 0.173 mm.
const GRID: f64 = 0.00018;

/// `off` is how far a corner may lie beside the plane of its face. Where a
/// tilted part cuts others, corners move by up to 2 mm to meet each other.
fn sound_within(house: &House, off: f64) {
    for s in &house.storeys {
        let corners: Vec<&Vertex> = s.meshes.iter().flat_map(|(_, m)| &m.vertices).collect();
        for (_, m) in &s.meshes {
            assert_eq!((m.min, m.max), (s.min, s.max));
            assert!(m.vertices.len() <= 65_535 && !m.indices.is_empty());
            assert_eq!(m.indices.len() % 3, 0);
            let mut used = vec![false; m.vertices.len()];
            m.indices.iter().for_each(|&i| used[usize::from(i)] = true);
            assert!(used.iter().all(|u| *u));
            for v in &m.vertices {
                let all =
                    v.at.iter()
                        .chain(&v.normal)
                        .chain(&v.tangent)
                        .chain(&v.texture);
                assert!(all.clone().all(|v| v.is_finite()));
                assert!((0..3).all(|i| (s.min[i]..=s.max[i]).contains(&v.at[i])));
                let [n, t] = [v.normal, [v.tangent[0], v.tangent[1], v.tangent[2]]];
                let [n, t] = [n, t].map(|v| v.map(f64::from));
                assert!((length(n) - 1.).abs() < 1e-6 && (length(t) - 1.).abs() < 1e-6);
                assert!(dot(n, t).abs() < 1e-6 && v.tangent[3] == 1.);
            }
        }
        assert!(s.min.iter().chain(&s.max).all(|v| v.is_finite()));
        // The origin is near the middle and exact.
        for i in 0..3 {
            assert!((s.min[i] + s.max[i]).abs() < 0.13);
            assert_eq!(s.origin[i] * 8., (s.origin[i] * 8.).round());
        }
        // Corners in the same place are the same numbers, bit by bit.
        let mut places: HashMap<[i64; 3], [u32; 3]> = HashMap::new();
        for v in corners {
            let place = v.at.map(|v| (f64::from(v) * 1e4).round() as i64);
            assert!((0..3).all(|i| (f64::from(v.at[i]) - place[i] as f64 * 1e-4).abs() < 2e-6));
            let bits = v.at.map(f32::to_bits);
            assert_eq!(*places.entry(place).or_insert(bits), bits);
        }
    }
    for t in &triangles_of(house) {
        // Counter-clockwise as seen from outside, as in `Model::slab`.
        let n = t.double();
        assert!(dot(n, t.normal) / length(n) > if off < 1e-4 { 0.999 } else { 0. });
        for p in t.at {
            assert!(dot(minus(p, t.at[0]), t.normal).abs() < off, "{:?}", t.at);
        }
        let long = (0..3).map(|i| length(minus(t.at[i], t.at[(i + 1) % 3])));
        let thin = length(n) / long.fold(0., f64::max);
        assert!(thin > 0.000_999, "{thin} thin: {:?} {:?}", t.at, t.normal);
    }
}

/// No corner lies in the middle of an edge, or within 0.5 mm beside it. Slow.
fn no_corner_in_an_edge(t: &[Tri]) {
    let mut corners: Vec<[i64; 3]> = Vec::new();
    let whole = |p: V3| p.map(|v| (v * 1e4).round() as i64);
    corners.extend(t.iter().flat_map(|t| t.at.map(whole)));
    corners.sort_unstable();
    corners.dedup();
    for [a, b] in edges_of(t).into_keys() {
        let way = minus(b.map(|v| v as f64), a.map(|v| v as f64));
        let from = corners.partition_point(|c| c[0] < a[0].min(b[0]) - 5);
        let to = corners.partition_point(|c| c[0] <= a[0].max(b[0]) + 5);
        for c in &corners[from..to] {
            if *c == a || *c == b {
                continue;
            }
            let d = minus(c.map(|v| v as f64), a.map(|v| v as f64));
            let along = dot(d, way) / dot(way, way);
            if along <= 0. || along >= 1. {
                continue;
            }
            let beside = length(cross(d, way)) / length(way);
            assert!(beside > 5., "{c:?} lies in the edge from {a:?} to {b:?}");
        }
    }
}

struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn within(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }

    fn whole(&mut self, n: usize) -> usize {
        (self.next() * n as f64) as usize
    }
}

/// How deep a point lies in a part. Below 0: outside.
fn depth(s: &Solid, p: V3) -> f64 {
    let d = minus(p, s.middle.map(f64::from));
    (0..3)
        .map(|j| f64::from(s.half[j]) - dot(d, s.axes[j].map(f64::from)).abs())
        .fold(f64::INFINITY, f64::min)
}

/// Throws points on every side of every part. Right in front of it another
/// part covers the point, and then no face may be there; or nothing does, and
/// then exactly one face with the look of the part is there. Where a tilted
/// part cuts another, corners move by up to 2 mm.
fn only_the_visible(solids: &[Solid], t: &[Tri], random: &mut Random, points: usize) -> [usize; 2] {
    let drawn: Vec<&Solid> = solids.iter().filter(|s| s.drawn).collect();
    let tilted = drawn.iter().any(|s| s.axes != SQUARE);
    let (by, ahead) = if tilted {
        (0.0021, 0.003)
    } else {
        (0.0005, 0.0015)
    };
    // The triangles by the way they look and how far along it they lie, in
    // steps of 1 cm. That is only to find them faster.
    let key = |n: V3, p: V3| {
        (
            n.map(|v| (v * 1e3).round() as i64),
            (dot(n, p) * 100.).round() as i64,
        )
    };
    let mut planes: HashMap<([i64; 3], i64), Vec<&Tri>> = HashMap::new();
    for t in t {
        planes.entry(key(t.normal, t.at[0])).or_default().push(t);
    }
    let mut found = [0; 2];
    for (n, s) in drawn.iter().enumerate() {
        for side in 0..6 {
            let normal = s.axes[side / 2].map(|v| f64::from(v) * [-1., 1.][side % 2]);
            for _ in 0..points {
                let own: V3 = std::array::from_fn(|j| {
                    let h = f64::from(s.half[j]);
                    if j == side / 2 {
                        h * [-1., 1.][side % 2]
                    } else {
                        random.within(-h, h)
                    }
                });
                let p: V3 = std::array::from_fn(|i| {
                    f64::from(s.middle[i])
                        + (0..3)
                            .map(|j| f64::from(s.axes[j][i]) * own[j])
                            .sum::<f64>()
                });
                let front: V3 = std::array::from_fn(|i| p[i] + normal[i] * ahead);
                // Too close to an edge of another part to tell.
                if drawn.iter().any(|s| depth(s, front).abs() < ahead * 0.8) {
                    continue;
                }
                let covered = drawn.iter().any(|s| depth(s, front) > 0.);
                let (way, at) = key(normal, p);
                let there: Vec<&Tri> = [-1, 0, 1]
                    .iter()
                    .filter_map(|n| planes.get(&(way, at + n)))
                    .flatten()
                    .copied()
                    .filter(|t| dot(minus(p, t.at[0]), t.normal).abs() < by && t.holds(p, 0.))
                    .collect();
                // Right beside a moved edge.
                let beside = |p| t.iter().any(|t| near_edge(t, p, by));
                if covered && !there.is_empty() && tilted && beside(p) {
                    continue;
                }
                if covered {
                    assert!(
                        there.is_empty(),
                        "part {n} side {side}: a hidden face at {p:?}"
                    );
                    found[0] += 1;
                    continue;
                }
                // The first part with a face here gives the look.
                let first = drawn.iter().find_map(|o| {
                    let inside: V3 = std::array::from_fn(|i| p[i] - normal[i] * 0.0015);
                    let i = (0..6).find(|&i| {
                        dot(o.axes[i / 2].map(f64::from), normal) * [-1., 1.][i % 2] > 0.999_99
                    })?;
                    (depth(o, p).abs() < 1e-5 && depth(o, inside) > 0.).then_some(())?;
                    o.skins[i].map(|s| (s.look, o.floor))
                });
                let looks: Vec<_> = there.iter().map(|t| (t.look, t.floor)).collect();
                if looks != Vec::from_iter(first) && beside(p) {
                    continue;
                }
                // Faces less than 2 mm apart become one, and beside a tilted part
                // that happens: a square part's face then wins although the
                // other one lies in front of it. Still there is just one.
                let joined = |o: &&Solid| {
                    (0..6).any(|i| {
                        let way = o.axes[i / 2].map(|v| f64::from(v) * [-1., 1.][i % 2]);
                        let d = minus(p, o.middle.map(f64::from));
                        let off = f64::from(o.half[i / 2]) - dot(d, way);
                        let inside = std::array::from_fn(|k| p[k] + way[k] * (off - 0.0015));
                        dot(way, normal) > 0.999_99
                            && off.abs() < 0.002
                            && depth(o, inside) > 0.
                            && o.skins[i].map(|s| (s.look, o.floor)) == looks.first().copied()
                    })
                };
                if tilted && looks.len() == 1 && drawn.iter().any(|o| joined(&o)) {
                    found[1] += 1;
                    continue;
                }
                assert_eq!(
                    looks,
                    Vec::from_iter(first),
                    "part {n} side {side} at {p:?}"
                );
                found[1] += 1;
            }
        }
    }
    found
}

fn near_edge(t: &Tri, p: V3, by: f64) -> bool {
    (0..3).any(|i| {
        let (a, b) = (t.at[i], t.at[(i + 1) % 3]);
        let (way, d) = (minus(b, a), minus(p, a));
        let along = (dot(d, way) / dot(way, way)).clamp(0., 1.);
        let off: V3 = std::array::from_fn(|i| d[i] - way[i] * along);
        length(off) < by
    })
}

/// Area and volume of the square parts by a plain grid over all their edges.
fn by_cells(solids: &[Solid]) -> [f64; 2] {
    let drawn: Vec<[[f64; 3]; 2]> = solids
        .iter()
        .filter(|s| s.drawn)
        .map(|s| {
            [-1., 1.].map(|d| {
                std::array::from_fn(|i| {
                    let v = f64::from(s.middle[i]) + d * f64::from(s.half[i]);
                    (v * 1e3).round() / 1e3
                })
            })
        })
        .collect();
    let edges: [Vec<f64>; 3] = std::array::from_fn(|i| {
        let mut v: Vec<f64> = drawn.iter().flat_map(|s| [s[0][i], s[1][i]]).collect();
        v.sort_by(f64::total_cmp);
        v.dedup();
        v
    });
    let n: [usize; 3] = std::array::from_fn(|i| edges[i].len() + 1);
    // One empty cell more on every side.
    let ends = |i: usize, c: usize| (edges[i][c - 1], edges[i][c]);
    let mut full = vec![false; n[0] * n[1] * n[2]];
    let at = |c: [usize; 3]| (c[2] * n[1] + c[1]) * n[0] + c[0];
    let mut sums = [0.; 2];
    for pass in 0..2 {
        for z in 1..n[2] - 1 {
            for y in 1..n[1] - 1 {
                for x in 1..n[0] - 1 {
                    let c = [x, y, z];
                    let e = [ends(0, x), ends(1, y), ends(2, z)];
                    if pass == 0 {
                        let middle = e.map(|(a, b)| (a + b) / 2.);
                        full[at(c)] = drawn
                            .iter()
                            .any(|s| (0..3).all(|i| s[0][i] < middle[i] && middle[i] < s[1][i]));
                    } else if full[at(c)] {
                        let size = e.map(|(a, b)| b - a);
                        sums[1] += size[0] * size[1] * size[2];
                        for i in 0..3 {
                            for d in [-1isize, 1] {
                                let mut other = c;
                                other[i] = c[i].wrapping_add_signed(d);
                                if !full[at(other)] {
                                    sums[0] += size[(i + 1) % 3] * size[(i + 2) % 3];
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    sums
}

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() < by, "{a} instead of {b}");
}

/// The made-up house with every end of a wall in pale stone. By hand it is
/// that: at the corners the wall beside it is pale, and in the openings pale
/// comes before plaster.
fn all_named() -> Vec<Solid> {
    let mut out = made_up(false);
    for s in out.iter_mut().flat_map(|s| s.skins.iter_mut().flatten()) {
        if *s == Skin::BESIDE {
            *s = PALE;
        }
    }
    out
}

/// All faces of the made-up house, by hand in square metres.
///
/// Ground floor. The outside walls stand on a ring of 96 - 11.4 x 7.4 = 11.64.
/// - Base: sides 40 x 0.5 = 20; top 96 less the walls (11.64 less two doors,
///   0.36 and 0.90), the inside wall (1.48 less its door 0.20) and the stair
///   (1.2 x 4.75 = 5.70) = 78.64.
/// - Openings: 2 x 1.5, 1.2 x 2.2, 2.5 x 1.5, 3 x 2.4, 2 x 1.5, 2 x 1.5
///   = 22.59.
/// - Outside walls: outside 40 x 3.2 - 22.59 = 105.41. Inside 37.6 x 3.2
///   - 22.59, less both ends of the inside wall (1.28) and the side of the
///   stair up to 3.2 (0.25 x 0.175 x 190 - 0.03125 = 8.28125) = 88.16875. In
///   the openings 0.3 x (7 + 5.6 + 8 + 7.8 + 7 + 7) = 12.72.
/// - Inside wall: 2 x (7.4 x 3.2 - 2.1) + 0.2 x 5.2 = 44.20.
/// - Stair: treads 5.70; risers 19 x 0.21 = 3.99; back 1.2 x 3.325 less 0.15
///   at the deck = 3.84; the open side 8.3125 less 0.03125 at the deck
///   = 8.28125.
/// - Hand rail: 4 x 0.05 x 5 + 2 x 0.05 x 0.05 = 1.005.
const GROUND: f64 =
    20. + 78.64 + 105.41 + 88.16875 + 12.72 + 44.2 + 5.7 + 3.99 + 3.84 + 8.28125 + 1.005;
/// Upper floor.
/// - Deck: 96 - 4.8 = 91.2. Below less 11.64 and 1.48 = 78.08. Above less the
///   walls (11.64 less the tall window 0.90) and the inside wall (1.74 less
///   its door 0.20) = 78.92. Edge 40 x 0.3 = 12. In the hole 10.4 x 0.3 less
///   0.15 + 2 x 0.03125 at the last step = 2.9075.
/// - Openings: 3 x 2.6, 4 x 1.5, 8 x 1.5, 2 x 1.5 = 28.80.
/// - Outside walls: 128 - 28.8 = 99.20; inside 120.32 - 28.8 less one end of
///   the inside wall (0.64) = 90.88; in the openings 0.3 x (8.2 + 11 + 19 + 7)
///   = 13.56.
/// - Inside wall: 2 x (8.7 x 3.2 - 2.1) + 0.2 x 5.2 + 0.2 x 3.2 = 53.16.
/// - Roof: below 12.8 x 8.8 = 112.64 less 11.64 and 1.74 = 99.26; its side and
///   that of the edge on it 43.2 x 0.6 = 25.92; top of the edge 112.64
///   - 104.16 = 8.48; roof 104.16; edge inside 41.6 x 0.3 = 12.48.
const UPPER: f64 = 78.08
    + 78.92
    + 12.
    + 2.9075
    + 99.2
    + 90.88
    + 13.56
    + 53.16
    + 99.26
    + 25.92
    + 8.48
    + 104.16
    + 12.48;
/// By hand in cubic metres: base 48; ground floor walls 11.64 x 3.2 - 22.59
/// x 0.3 = 30.471; inside wall 1.48 x 3.2 - 0.42 = 4.316; stair 1.2 x 0.25
/// x 0.175 x 190 = 9.975; deck 27.36; upper walls 37.248 - 8.64 = 28.608;
/// inside wall 5.568 - 0.42 = 5.148; roof 33.792; its edge 2.544; rail 0.0125.
const VOLUME: f64 = 48. + 30.471 + 4.316 + 9.975 + 27.36 + 28.608 + 5.148 + 33.792 + 2.544 + 0.0125;

#[test]
fn the_made_up_house_has_the_faces_counted_by_hand() {
    let solids = made_up(false);
    let house = build(&solids, false).unwrap();
    sound_within(&house, GRID);
    let t = triangles_of(&house);
    let of = |floor| {
        area(
            &t.iter()
                .copied()
                .filter(|t| t.floor == floor)
                .collect::<Vec<_>>(),
        )
    };
    close(of(0), GROUND, 1e-3);
    close(of(1), UPPER, 1e-3);
    close(GROUND + UPPER, 1050.9625, 1e-9);
    // Seen from a point in the plane of the missing underside, that side adds
    // nothing to the volume.
    close(volume(&t, [3., 2., -0.5]), VOLUME, 1e-3);
    // The plain grid agrees with the numbers by hand. It has no rail and
    // counts the underside.
    let mut plain = solids.clone();
    plain.retain(|s| s.axes == SQUARE);
    let [a, v] = by_cells(&plain);
    close(a, GROUND + UPPER - 1.005 + 96., 1e-6);
    close(v, VOLUME - 0.0125, 1e-6);
    no_corner_in_an_edge(&t);
}

#[test]
fn every_edge_of_the_closed_house_is_used_there_and_back() {
    let mut solids = made_up(false);
    solids[0].skins[4] = Some(GREY);
    let t = triangles_of(&build(&solids, false).unwrap());
    let edges = edges_of(&t);
    let odd: Vec<_> = edges.iter().filter(|(_, n)| **n != [1, 1]).collect();
    assert!(odd.is_empty(), "{odd:?}");
    close(volume(&t, [0.; 3]), VOLUME, 1e-3);
    // Without the underside only its outline is open.
    let t = triangles_of(&build(&made_up(false), false).unwrap());
    for ([a, b], n) in edges_of(&t) {
        assert!(n == [1, 1] || a[2] == -5000 && b[2] == -5000 && n[0] + n[1] == 1);
    }
}

#[test]
fn no_hidden_face_is_drawn_and_no_visible_one_is_missing() {
    let solids = all_named();
    let t = triangles_of(&build(&solids, false).unwrap());
    let [hidden, seen] = only_the_visible(&solids, &t, &mut Random(7), 60);
    assert!(hidden > 3000 && seen > 9000, "{hidden} {seen}");
}

/// Whether a ray from `from` along `way` meets a box, and where.
fn stopped(s: &Storey, from: V3, way: V3) -> Option<f64> {
    s.obstacles
        .iter()
        .filter_map(|o| {
            let middle: V3 =
                std::array::from_fn(|i| f64::from(o.middle[i]) + f64::from(s.origin[i]));
            let d = minus(from, middle);
            let (mut a, mut b) = (0f64, 1f64);
            for j in 0..3 {
                let axis = o.axes[j].map(f64::from);
                let (p, v, h) = (dot(d, axis), dot(way, axis), f64::from(o.half[j]));
                if v.abs() < 1e-9 {
                    if p.abs() > h {
                        return None;
                    }
                    continue;
                }
                let (m, n) = ((-h - p) / v, (h - p) / v);
                (a, b) = (a.max(m.min(n)), b.min(m.max(n)));
            }
            (a <= b).then_some(a)
        })
        .reduce(f64::min)
}

/// Every opening of the made-up house: axis along the wall, where the wall
/// is, its thickness, and the opening.
fn openings() -> Vec<(usize, f64, f64, Opening)> {
    let mut out = Vec::new();
    for (along, at, deep, open) in [
        (0, 0., 0.3, &FRONT0[..]),
        (0, 7.7, 0.3, &GARDEN0),
        (1, 0., 0.3, &WEST0),
        (1, 4., 0.2, &INSIDE0),
        (0, 0., 0.3, &FRONT1),
        (0, 7.7, 0.3, &GARDEN1),
        (1, 11.7, 0.3, &EAST1),
        (0, 4., 0.2, &INSIDE1),
    ] {
        out.extend(open.iter().map(|&o| (along, at, deep, o)));
    }
    out
}

#[test]
fn a_ray_through_every_door_and_window_meets_nothing() {
    for slope in [false, true] {
        let house = build(&made_up(slope), false).unwrap();
        let t = triangles_of(&house);
        let all = openings();
        assert_eq!(all.len(), 12);
        for (along, at, deep, [a, b, low, high]) in all {
            let ray = |u: f64, z: f64, reach: f64| {
                let (mut from, mut way) = ([0., 0., z], [0.; 3]);
                (from[along], from[1 - along]) = (u, at - reach);
                way[1 - along] = deep + 2. * reach;
                (from, way)
            };
            let [a, b, low, high] = [a, b, low, high].map(f64::from);
            for i in 0..=40 {
                for j in 0..=20 {
                    let (i, j) = (f64::from(i) / 40., f64::from(j) / 20.);
                    // The faces: up to 0.1 mm from the edge of the opening.
                    let (from, way) = ray(
                        a + 1e-4 + (b - a - 2e-4) * i,
                        low + 1e-4 + (high - low - 2e-4) * j,
                        0.5,
                    );
                    let hit = t
                        .iter()
                        .filter_map(|t| t.hit(from, way))
                        .find(|t| (0. ..=1.).contains(t));
                    assert_eq!(hit, None, "a face at {from:?}");
                    // The boxes: also in the last 2 mm beside it.
                    let (from, way) = ray(
                        a - 0.0019 + (b - a + 0.0038) * i,
                        low + 1e-4 + (high - low - 2e-4) * j,
                        0.5,
                    );
                    for s in &house.storeys {
                        assert_eq!(stopped(s, from, way), None, "a box at {from:?}");
                    }
                }
            }
            // And 3 mm beside it both are there.
            for u in [a - 0.003, b + 0.003] {
                let (from, way) = ray(u, (low + high) / 2., 0.1);
                assert!(
                    house
                        .storeys
                        .iter()
                        .any(|s| stopped(s, from, way).is_some())
                );
                assert!(t.iter().filter_map(|t| t.hit(from, way)).any(|t| t < 1.));
            }
        }
    }
}

#[test]
fn a_ray_down_meets_the_floor_but_not_in_the_hole_over_the_stair() {
    let house = build(&made_up(false), false).unwrap();
    let t = triangles_of(&house);
    let mut random = Random(11);
    // The lines where parts meet are where a ray could slip through.
    let mut lines = [vec![], vec![]];
    for s in made_up(false) {
        for i in 0..2 {
            lines[i].extend([-1., 1.].map(|d| f64::from(s.middle[i]) + d * f64::from(s.half[i])));
        }
    }
    let mut count = [0; 3];
    for n in 0..30_000 {
        let mut p = [random.within(0.01, 11.99), random.within(0.01, 7.99)];
        for i in 0..2 {
            if n >> i & 1 == 1 {
                p[i] = lines[i][random.whole(lines[i].len())];
            }
        }
        if !(0.01..11.99).contains(&p[0]) || !(0.01..7.99).contains(&p[1]) {
            continue;
        }
        let [x0, y0, x1, y1] = WELL.map(f64::from);
        // How far a point is inside the hole, below 0 outside of it.
        let hole = (p[0] - x0).min(x1 - p[0]).min(p[1] - y0).min(y1 - p[1]);
        if hole.abs() < 0.0021 {
            continue;
        }
        // The deck without its walls: from right above it.
        let (from, way) = ([p[0], p[1], 3.51], [0., 0., -0.05]);
        let stop = stopped(&house.storeys[1], from, way);
        let wall = made_up(false)
            .iter()
            .any(|s| s.floor == 1 && depth(s, from) > -0.0021);
        if hole > 0. {
            assert_eq!(stop, None, "{p:?}");
            count[0] += 1;
        } else {
            let z = 3.51 - 0.05 * stop.unwrap_or_else(|| panic!("no floor at {p:?}"));
            if !wall {
                close(z, 3.5, 1e-5);
                // A ray exactly along an edge of a triangle may miss both.
                let q = [p[0] + 1e-5, p[1] + 1.3e-5, 3.51];
                let hit = t
                    .iter()
                    .filter_map(|t| t.hit(q, way))
                    .filter(|t| (0. ..=1.).contains(t));
                close(3.51 - 0.05 * hit.reduce(f64::min).unwrap_or(9.), 3.5, 1e-5);
                count[1] += 1;
            }
        }
        // The ground floor is closed, with the stair on it.
        let from = [p[0], p[1], 0.01];
        let stop = stopped(&house.storeys[0], from, way);
        let z = 0.01 - 0.05 * stop.unwrap_or_else(|| panic!("no ground at {p:?}"));
        if !made_up(false)
            .iter()
            .any(|s| s.floor == 0 && depth(s, from) > -0.0021)
        {
            close(z, 0., 1e-5);
            count[2] += 1;
        }
    }
    assert!(count.iter().all(|&c| c > 1000), "{count:?}");
}

/// What the boxes have to be, thrown at with points: inside the parts and
/// `FREE` behind their upright faces, and nothing of that missing. On the
/// joints between parts a box reaches half a centimetre to all sides.
///
/// `off` is how far a face may lie from that of its part. It is 0 for parts on
/// whole tenths of a millimetre with 2 mm between any two edges. For others it
/// is half a tenth, and 2 mm where two edges become one at the lower of them.
fn boxes_fill_the_parts(
    solids: &[Solid],
    house: &House,
    random: &mut Random,
    points: usize,
    off: f64,
) {
    for s in &house.storeys {
        let own: Vec<&Solid> = solids
            .iter()
            .filter(|p| p.floor == s.floor && p.stops && p.axes == SQUARE)
            .collect();
        let (lo, hi) = (s.min, s.max);
        for n in 0..points {
            let mut p: V3 = std::array::from_fn(|i| {
                random.within(f64::from(lo[i]), f64::from(hi[i])) + f64::from(s.origin[i])
            });
            // Most of them on a face of one of the parts.
            if n % 8 > 0 && !own.is_empty() {
                let part = own[random.whole(own.len())];
                p = std::array::from_fn(|i| {
                    let (m, h) = (f64::from(part.middle[i]), f64::from(part.half[i]));
                    if n >> i & 1 == 1 {
                        m + h * [-1., 1.][random.whole(2)]
                    } else {
                        random.within(m - h, m + h)
                    }
                });
            }
            let near: Vec<&&Solid> = own.iter().filter(|s| depth(s, p) > -0.013).collect();
            let in_parts = |by: f64, up: f64| {
                // The points lie closer to each other than the 5 mm which the
                // smallest gap in a random house has.
                (0..343).all(|k| {
                    let q: V3 = std::array::from_fn(|i| {
                        let step = [k % 7, k / 7 % 7, k / 49][i];
                        p[i] + (f64::from(step) - 3.) / 3. * [by, by, up][i]
                    });
                    near.iter().any(|s| depth(s, q) >= -1e-6)
                })
            };
            let how = s
                .obstacles
                .iter()
                .filter(|o| o.axes == SQUARE)
                .map(|o| {
                    (0..3)
                        .map(|i| {
                            let at = f64::from(o.middle[i]) + f64::from(s.origin[i]);
                            f64::from(o.half[i]) - (p[i] - at).abs()
                        })
                        .fold(f64::INFINITY, f64::min)
                })
                .fold(f64::NEG_INFINITY, f64::max);
            if how > 1e-5 + off {
                assert!(in_parts(0.00199 - off, 0.), "a box in the open at {p:?}");
            }
            if in_parts(0.012, 0.01) {
                assert!(how > 0.0049 - off, "no box deep enough at {p:?}: {how}");
            } else if in_parts(0.00201, 0.) {
                assert!(how > -1e-5 - off, "a hole at {p:?}: {how}");
            }
        }
    }
}

#[test]
fn the_boxes_fill_the_house_and_no_doorway() {
    for slope in [false, true] {
        let solids = made_up(slope);
        let house = build(&solids, false).unwrap();
        boxes_fill_the_parts(&solids, &house, &mut Random(3), 40_000, 0.);
        let count: Vec<usize> = house.storeys.iter().map(|s| s.obstacles.len()).collect();
        println!("boxes on each floor, slope {slope}: {count:?}");
        if std::env::var("SHOW_BOXES").is_ok() {
            for (n, o) in house
                .storeys
                .iter()
                .flat_map(|s| s.obstacles.iter().map(move |o| (s, o)))
            {
                let e = [-1., 1.].map(|d| -> [f32; 3] {
                    std::array::from_fn(|i| {
                        ((o.middle[i] + n.origin[i] + d * o.half[i]) * 1000.).round() / 1000.
                    })
                });
                println!("{} {:?} {:?}", n.floor, e[0], e[1]);
            }
        }
        let tilted: Vec<&Obstacle> = house.storeys[0]
            .obstacles
            .iter()
            .filter(|o| o.axes != SQUARE)
            .collect();
        assert_eq!(tilted.len(), usize::from(slope));
        for o in tilted {
            // The slope passes as it is.
            let s = solids.iter().find(|s| !s.drawn).unwrap();
            for i in 0..3 {
                close(
                    f64::from(o.middle[i] + house.storeys[0].origin[i]),
                    f64::from(s.middle[i]),
                    1e-5,
                );
                close(f64::from(o.half[i]), f64::from(s.half[i]), 1e-5);
            }
            assert_eq!(o.axes, s.axes);
        }
    }
}

/// The picture on every triangle: as large in the house as it should be, not
/// mirrored, upright, and the same across faces which lie in one plane. `by`
/// is how many metres it may be off.
fn pictures(house: &House, skins: &[Skin], by: f64) {
    let mut places: HashMap<([i64; 3], [i64; 3], Look), Vec<([f64; 2], f64)>> = HashMap::new();
    for s in &house.storeys {
        for (look, m) in &s.meshes {
            for t in m.indices.chunks(3) {
                let v = [0, 1, 2].map(|i| m.vertices[usize::from(t[i])]);
                let tangent: V3 = std::array::from_fn(|i| f64::from(v[0].tangent[i]));
                let normal = v[0].normal.map(f64::from);
                let ways = [tangent, cross(normal, tangent)];
                // The scale is not in the mesh. It has to be one of those in use.
                let good = skins.iter().find(|s| {
                    let size = [
                        f64::from(s.look.size()[0] * s.k),
                        f64::from(s.look.size()[1] * s.k),
                    ];
                    s.look == *look
                        && (0..3).all(|i| {
                            let d = minus(v[(i + 1) % 3].at.map(f64::from), v[i].at.map(f64::from));
                            (0..2).all(|n| {
                                let grown = f64::from(v[(i + 1) % 3].texture[n] - v[i].texture[n]);
                                (grown * size[n] - dot(d, ways[n])).abs() < by * size[n].max(1.)
                            })
                        })
                });
                let skin = good.unwrap_or_else(|| panic!("{look:?} at {v:?}"));
                // Upright on a wall, along Y on a floor. Turned a quarter less.
                let up = if normal[2].abs() > 0.99 { 1 } else { 2 };
                assert!(ways[usize::from(!skin.turned)][up] > 0.);
                for v in v {
                    let place: V3 =
                        std::array::from_fn(|i| f64::from(v.at[i]) + f64::from(s.origin[i]));
                    let place = place.map(|v| (v * 1e4).round() as i64);
                    places
                        .entry((place, normal.map(|v| (v * 1e3) as i64), *look))
                        .or_default()
                        .push((
                            v.texture.map(f64::from),
                            f64::from(skin.k) + f64::from(u8::from(skin.turned)) * 0.001,
                        ));
                }
            }
        }
    }
    let mut shared = 0;
    for all in places.values() {
        for (a, k) in all {
            for (b, l) in all {
                if k == l {
                    // Whole pictures apart, or not at all.
                    let off = [a[0] - b[0], a[1] - b[1]];
                    assert!(off.iter().all(|v| (v - v.round()).abs() < 2e-3), "{off:?}");
                    shared += 1;
                }
            }
        }
    }
    assert!(shared > 1000);
}

const SKINS: [Skin; 5] = [PALE, GREY, WALNUT, PLASTER, TIMBER];

#[test]
fn the_pictures_run_on_from_part_to_part() {
    pictures(&build(&made_up(false), false).unwrap(), &SKINS, 1.5e-4);
    // The same with every picture turned.
    let turned = |s: Skin| Skin { turned: true, ..s };
    let mut solids = all_named();
    for s in &mut solids {
        s.skins = s.skins.map(|s| s.map(turned));
    }
    let house = build(&solids, false).unwrap();
    sound_within(&house, GRID);
    pictures(&house, &SKINS.map(turned), 1.5e-4);
    // Small numbers: no more than half the pictures along the longest wall.
    for (look, m) in house.storeys.iter().flat_map(|s| &s.meshes) {
        let most = m
            .vertices
            .iter()
            .flat_map(|v| v.texture)
            .fold(0f32, |a, b| a.max(b.abs()));
        assert!(
            most < 12.8 / 2. / look.size()[0].min(look.size()[1]) + 1.,
            "{look:?} {most}"
        );
    }
}

#[test]
fn with_sheets_no_face_goes_over_the_end_of_a_picture() {
    let solids = all_named();
    let house = build(&solids, true).unwrap();
    sound_within(&house, GRID);
    let t = triangles_of(&house);
    close(area(&t), GROUND + UPPER, 1e-3);
    no_corner_in_an_edge(&t);
    // The end of a picture moves by up to 2 mm onto an edge which is there.
    pictures(&house, &SKINS, 2.2e-3);
    for m in house.storeys.iter().flat_map(|s| &s.meshes) {
        let all = m.1.vertices.iter().flat_map(|v| v.texture);
        assert!(all.clone().all(|v| (0. ..=1.).contains(&v)));
        // Some reach both ends.
        assert!(
            all.clone().any(|v| v == 0.) && all.clone().any(|v| v == 1.),
            "{:?}",
            m.0
        );
    }
    only_the_visible(&solids, &t, &mut Random(5), 20);
    let mut turned = solids.clone();
    for s in turned.iter_mut().flat_map(|s| s.skins.iter_mut().flatten()) {
        s.turned = true;
    }
    let turned = build(&turned, true).unwrap();
    sound_within(&turned, GRID);
    pictures(&turned, &SKINS.map(|s| Skin { turned: true, ..s }), 2.2e-3);
    close(area(&triangles_of(&turned)), GROUND + UPPER, 1e-3);
    let plain = build(&solids, false).unwrap();
    assert!(plain.key != house.key && plain.storeys[0].obstacles == house.storeys[0].obstacles);
}

#[test]
fn a_mesh_with_too_many_corners_is_split() {
    let solids = made_up(false);
    let house = shaped(&solids, &[], true, 200).unwrap();
    sound_within(&house, GRID);
    let one = build(&solids, true).unwrap();
    let count = |h: &House| h.storeys.iter().map(|s| s.meshes.len()).sum::<usize>();
    assert!(count(&house) > count(&one));
    assert!(
        house
            .storeys
            .iter()
            .flat_map(|s| &s.meshes)
            .all(|m| m.1.vertices.len() <= 200)
    );
    close(area(&triangles_of(&house)), GROUND + UPPER, 1e-3);
    assert_eq!(triangles_of(&house).len(), triangles_of(&one).len());
}

/// The bits of everything that is given out.
fn bits(house: &House) -> Vec<u32> {
    let mut out = vec![house.key as u32, (house.key >> 32) as u32];
    for s in &house.storeys {
        out.extend(
            [s.origin, s.min, s.max]
                .as_flattened()
                .iter()
                .map(|v| v.to_bits()),
        );
        for (look, m) in &s.meshes {
            out.push(*look as u32);
            out.extend(m.indices.iter().map(|&i| u32::from(i)));
            for v in &m.vertices {
                let all =
                    v.at.iter()
                        .chain(&v.normal)
                        .chain(&v.tangent)
                        .chain(&v.texture);
                out.extend(all.map(|v| v.to_bits()));
            }
        }
        for o in &s.obstacles {
            let all = o.middle.iter().chain(&o.half).chain(o.axes.as_flattened());
            out.extend(all.map(|v| v.to_bits()));
        }
    }
    out
}

#[test]
fn the_same_house_gives_the_same_bytes_and_any_change_another_key() {
    let solids = made_up(true);
    let first = build(&solids, false).unwrap();
    for _ in 0..5 {
        assert_eq!(bits(&first), bits(&build(&solids, false).unwrap()));
    }
    let mut keys = vec![first.key, build(&solids, true).unwrap().key];
    let changes: [fn(&mut Solid); 9] = [
        |s| s.middle[1] += 0.01,
        |s| s.half[2] += 0.01,
        |s| s.axes = [[0., 1., 0.], [-1., 0., 0.], [0., 0., 1.]],
        |s| s.skins[3] = None,
        |s| s.skins[2].as_mut().unwrap().look = Look::White,
        |s| s.skins[2].as_mut().unwrap().k = 1.25,
        |s| s.skins[2].as_mut().unwrap().turned = true,
        |s| s.stops = false,
        |s| s.floor = 1,
    ];
    for change in changes {
        let mut other = solids.clone();
        change(&mut other[4]);
        keys.push(build(&other, false).unwrap().key);
    }
    let count = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), count);
}

#[test]
fn a_part_turned_by_a_quarter_is_the_same_as_one_that_is_not() {
    let plain = Solid::between(
        0,
        [1., 2., 0.],
        [2., 5., 0.5],
        [
            Some(PALE),
            Some(GREY),
            Some(WALNUT),
            Some(PLASTER),
            None,
            Some(TIMBER),
        ],
    );
    // Its own X points along the house's Y, its own Y against X.
    let mut turned = plain;
    turned.half = [1.5, 0.5, 0.25];
    turned.axes = [[0., 1., 0.], [-1., 0., 0.], [0., 0., 1.]];
    turned.skins = [
        Some(WALNUT),
        Some(PLASTER),
        Some(GREY),
        Some(PALE),
        None,
        Some(TIMBER),
    ];
    let [a, b] = [plain, turned].map(|s| build(&[s], false).unwrap());
    assert_eq!(a.storeys, b.storeys);
    assert_ne!(a.key, b.key);
    // Five sides, each of two triangles, in five meshes.
    assert_eq!(a.storeys[0].meshes.len(), 5);
    assert_eq!(triangles_of(&a).len(), 10);
    close(area(&triangles_of(&a)), 2. * 1.5 + 2. * 0.5 + 3., 1e-6);
}

#[test]
fn parts_that_make_no_sense_are_refused_with_their_number() {
    let good = Solid::between(0, [0.; 3], [1.; 3], [Some(PALE); 6]);
    let bad = |change: fn(&mut Solid)| {
        let mut s = good;
        change(&mut s);
        build(&[good, s], false).unwrap_err()
    };
    assert!(bad(|s| s.middle[0] = f32::NAN).contains("part 1: a number is missing"));
    assert!(bad(|s| s.half[1] = f32::INFINITY).contains("a number is missing"));
    assert!(bad(|s| s.half[1] = 0.).contains("no size"));
    assert!(bad(|s| s.half[1] = -1.).contains("no size"));
    assert!(bad(|s| s.half[2] = 0.0009).contains("thinner than 2 mm along Z"));
    assert!(bad(|s| s.half[0] = 0.0025).contains("too thin to stop"));
    assert!(bad(|s| s.axes[0] = [0., 1., 0.]).contains("axes"));
    assert!(bad(|s| s.axes[2] = [0., 0., -1.]).contains("axes"));
    assert!(bad(|s| s.axes[2] = [0., 0., 2.]).contains("axes"));
    assert!(bad(|s| s.middle[2] = 300.).contains("too far"));
    assert!(bad(|s| s.skins[0].as_mut().unwrap().k = 0.).contains("scale"));
    assert!(bad(|s| s.skins[0].as_mut().unwrap().k = f32::NAN).contains("scale"));
    assert_eq!(build(&[], false).unwrap().storeys, vec![]);
    // Neither seen nor felt: not there.
    let mut none = good;
    (none.drawn, none.stops) = (false, false);
    assert_eq!(build(&[none], false).unwrap().storeys, vec![]);
}

/// A house of random walls, openings, decks, stairs and loose parts, which
/// touch, overlap and stand in each other. All numbers are whole steps of
/// `step`. `rails` tilted parts lie anywhere across it.
fn random_house(r: &mut Random, step: f64, rails: usize) -> Vec<Solid> {
    let on = |v: f64| ((v / step).round() * step) as f32;
    let looks = Look::ALL;
    let skins = |r: &mut Random| -> [Option<Skin>; 6] {
        std::array::from_fn(|_| {
            Some(Skin {
                look: looks[r.whole(8)],
                k: [0.5, 1., 2.5, 7.3][r.whole(4)],
                turned: r.next() < 0.3,
            })
        })
    };
    let (wide, deep) = (on(r.within(6., 30.)), on(r.within(6., 24.)));
    let mut out = vec![Solid::between(
        0,
        [0., 0., -0.5],
        [wide, deep, 0.],
        skins(r),
    )];
    let floors = 1 + r.whole(3);
    for floor in 0..floors {
        let z = on(3.5 * floor as f64);
        let top = on(f64::from(z) + 3.2);
        let openings = |r: &mut Random, lo: f32, hi: f32| {
            let mut out = Vec::new();
            let mut at = f64::from(lo) + r.within(0.2, 2.);
            while at + 1.2 < f64::from(hi) {
                let end = (at + r.within(0.7, 4.)).min(f64::from(hi) - 0.2);
                let low = if r.next() < 0.4 {
                    0.
                } else {
                    r.within(0.3, 1.)
                };
                let high = r.within(2., 3.);
                let of = [on(at), on(end), z + on(low), z + on(high)];
                if of[1] > of[0] {
                    out.push(of);
                }
                at = end + r.within(0.2, 3.);
            }
            out
        };
        let thick = on(r.within(0.1, 0.4));
        let mut all = Vec::new();
        for along in 0..2 {
            let long = [wide, deep][along];
            let across = [deep, wide][along];
            let inner = r.whole(4);
            for n in 0..2 + inner {
                let (at, from, to) = match n {
                    0 => (0., 0., long),
                    1 => (across - thick, 0., long),
                    _ => {
                        let from = on(r.within(0., f64::from(long) / 2.));
                        let to = on(r.within(f64::from(from) + 1., f64::from(long)));
                        (on(r.within(0.5, f64::from(across) - 0.9)), from, to)
                    }
                };
                let (mut lo, mut hi) = ([0., 0., z], [0., 0., top]);
                (lo[along], hi[along]) = (from, to);
                (lo[1 - along], hi[1 - along]) = (at, at + thick);
                let own = openings(r, from, to);
                all.extend(wall(floor, along, lo, hi, &own, [PALE, PLASTER]));
            }
        }
        for s in &mut all {
            s.skins = skins(r);
        }
        out.extend(all);
        let (x, y) = (
            on(r.within(0.5, f64::from(wide) - 2.)),
            on(r.within(0.5, f64::from(deep) - 4.)),
        );
        let hole = [x, y, x + 1.2, y + 3.];
        let deck = skins(r);
        out.extend(ring(
            floor + 1,
            [0., 0., top],
            [wide, deep, on(f64::from(z) + 3.5)],
            hole,
            deck,
        ));
        if r.next() < 0.7 {
            for n in 0..12 {
                let y = y + on(0.25 * f64::from(n));
                let mut s = Solid::between(
                    floor,
                    [x, y, z],
                    [x + 1.2, y + on(0.25), z + on(0.28 * f64::from(n + 1))],
                    skins(r),
                );
                s.stops = r.next() < 0.5;
                out.push(s);
            }
        }
    }
    let high = 3.5 * floors as f64 + 0.5;
    for _ in 0..r.whole(12) {
        let lo = [
            r.within(-1., f64::from(wide)),
            r.within(-1., f64::from(deep)),
            r.within(-0.4, high),
        ];
        let mut hi = [0.; 3];
        for i in 0..3 {
            hi[i] = on(lo[i]) + on(r.within(0.05, 3.));
        }
        let mut s = Solid::between(r.whole(floors), lo.map(on), hi, skins(r));
        s.stops = r.next() < 0.7;
        s.drawn = !s.stops || r.next() < 0.8;
        out.push(s);
    }
    for n in 0..rails {
        // Around X, or around X and Z.
        let climb = climbing(r.within(0.2, 1.) as f32);
        let axes = if n % 2 == 0 {
            climb
        } else {
            let (s, c) = (r.within(-3., 3.) as f32).sin_cos();
            climb.map(|[x, y, z]| [c * x - s * y, s * x + c * y, z])
        };
        let mut s = out[0];
        s.middle = [
            r.within(1., f64::from(wide)),
            r.within(1., f64::from(deep)),
            r.within(0.5, high),
        ]
        .map(|v| v as f32);
        s.half = [r.within(0.02, 0.1), r.within(0.5, 3.), r.within(0.02, 0.1)].map(|v| v as f32);
        s.axes = axes;
        s.floor = r.whole(floors);
        s.stops = r.next() < 0.3;
        s.skins = skins(r);
        out.push(s);
    }
    out
}

/// Every edge is used as often there as back: no gap and no loose end.
fn closed(t: &[Tri]) {
    for (edge, [there, back]) in edges_of(t) {
        assert_eq!(there, back, "an open edge {edge:?}");
    }
}

/// Two hundred houses from a fixed seed, each from its own part of it, on four
/// threads.
fn for_random_houses(seed: u64, check: impl Fn(usize, &mut Random) + Sync) {
    std::thread::scope(|s| {
        for first in 0..4 {
            let check = &check;
            s.spawn(move || {
                for n in (first..200).step_by(4) {
                    let own = seed ^ (n as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                    check(n, &mut Random(own));
                }
            });
        }
    });
}

#[test]
fn two_hundred_random_houses() {
    let most = std::sync::Mutex::new([0; 3]);
    for_random_houses(20_261_222, |n, r| {
        let solids = random_house(r, 0.005, 0);
        let sheets = n / 4 % 4 == 3;
        let house = build(&solids, sheets).unwrap_or_else(|e| panic!("house {n}: {e}"));
        sound(&house);
        let t = triangles_of(&house);
        closed(&t);
        let [a, v] = by_cells(&solids);
        close(area(&t), a, 2e-6 * a);
        close(volume(&t, [5., 5., 3.]), v, 1e-5 * v);
        no_corner_in_an_edge(&t);
        only_the_visible(&solids, &t, r, 2);
        boxes_fill_the_parts(&solids, &house, r, 3000, 0.);
        let mut boxes = 0;
        for s in &house.storeys {
            let own = solids.iter().filter(|p| p.stops && p.floor == s.floor);
            let (own, all) = (own.count(), s.obstacles.len());
            assert!(all <= own + own / 2 + 2, "{all} of {own}");
            boxes = boxes.max(all);
        }
        let mut most = most.lock().unwrap();
        for (m, new) in most.iter_mut().zip([boxes, t.len(), solids.len()]) {
            *m = new.max(*m);
        }
    });
    let [boxes, triangles, parts] = *most.lock().unwrap();
    println!("at most {boxes} boxes on a floor, {triangles} triangles, {parts} parts");
}

#[test]
fn random_houses_with_rails_through_everything() {
    for_random_houses(77, |n, r| {
        let solids = random_house(r, 0.005, 1 + n % 5);
        let house = build(&solids, n / 4 % 4 == 1).unwrap_or_else(|e| panic!("house {n}: {e}"));
        sound_within(&house, 0.0021);
        let t = triangles_of(&house);
        closed(&t);
        no_corner_in_an_edge(&t);
        only_the_visible(&solids, &t, r, 2);
    });
}

/// A board which climbs 3 m on 4 m. By hand: its long axis is (0, 0.8, 0.6),
/// and square to that and to X lies (0, -0.6, 0.8). Walnut is 1.25 m wide and
/// 2.9502 m high.
#[test]
fn the_picture_follows_a_tilted_board() {
    let (x, along, off) = ([1., 0., 0.], [0., 0.8, 0.6], [0., -0.6, 0.8]);
    for turned in [false, true] {
        let mut s = Solid::between(0, [0.9, 1., 1.7], [1.1, 5., 2.3], [None; 6]);
        s.axes = climbing(0.75f32.atan());
        s.skins = [Some(Skin { turned, ..WALNUT }); 6];
        let house = build(&[s], false).unwrap();
        // Normal, height and width of the picture on the sides and on top.
        let ways = if turned {
            [(x, along, off), (off, x, along)]
        } else {
            [(x, off, along), (off, along, x)]
        };
        let mut seen = [0; 2];
        for (_, m) in &house.storeys[0].meshes {
            for t in m.indices.chunks(3) {
                let v = [t[0], t[1], t[2]].map(|i| &m.vertices[usize::from(i)]);
                let normal = v[0].normal.map(f64::from);
                let side = ways.iter().position(|w| dot(w.0, normal).abs() > 0.999);
                let Some(side) = side else { continue };
                seen[side] += 1;
                let (_, high, wide) = ways[side];
                for [a, b] in [[v[0], v[1]], [v[1], v[2]]] {
                    let by = minus(a.at.map(f64::from), b.at.map(f64::from));
                    let [u, v] = [0, 1].map(|i| f64::from(a.texture[i] - b.texture[i]).abs());
                    close(u, dot(by, wide).abs() / 1.25, 2e-4);
                    close(v, dot(by, high).abs() / 2.9502, 2e-4);
                }
            }
        }
        assert_eq!(seen, [4, 4]);
    }
}

/// The places of the joints of a look on one plane, in steps of 0.1 mm along
/// the axis `along`: the corners where a picture begins or ends. For a house
/// with sheets.
fn met(s: &Storey, look: Look, side: usize, at: f32, along: usize) -> Vec<i64> {
    let mut out = Vec::new();
    let own = s.meshes.iter().filter(|m| m.0 == look);
    for v in own.flat_map(|m| &m.1.vertices) {
        let place: V3 = std::array::from_fn(|i| f64::from(v.at[i]) + f64::from(s.origin[i]));
        let sign = if side % 2 == 1 { 1. } else { -1. };
        if v.normal[side / 2] != sign || (place[side / 2] - f64::from(at)).abs() > 1e-5 {
            continue;
        }
        // u or v, whichever runs along the axis.
        let picture = usize::from(v.tangent[along].abs() < 0.5);
        if [0., 1.].contains(&v.texture[picture]) {
            out.push((place[along] * 1e4).round() as i64);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// By hand. Pale stone is 2 x 1.1855 = 2.371 m wide here and 5.8994 m high,
/// plaster 3 x 1.2216 = 3.6648 m and 7.3212 m.
/// - The front from outside, 12 m: a joint in the middle leaves 6 - 2 x 2.371
///   = 1.258 at both ends, a picture in the middle 0.0725. So a joint at 6.
/// - The west side from outside, 8 m: 4 - 2.371 = 1.629 or 0.4435. At 4.
/// - The front from the left room, 0.3 to 4: 1.85 or 0.0176. At 2.15.
/// - The front from the right room, 4.2 to 11.7: 3.75 - 3.6648 = 0.0852 or
///   1.9176. So a picture in the middle, 7.95 - 1.8324 to 7.95 + 1.8324.
/// - Upwards the lower front (0 to 3.2) shows one picture from 0 on. On the
///   upper one (3.5 to 6.7) a joint would lie at 5.8994. It goes to 6.7.
#[test]
fn the_joints_are_the_same_from_both_ends_of_a_wall() {
    let house = build(&sample(), true).unwrap();
    let front = [12_580, 36_290, 60_000, 83_710, 107_420];
    assert_eq!(met(&house.storeys[0], Look::Pale, 2, 0., 0), front);
    assert_eq!(met(&house.storeys[1], Look::Pale, 2, 0., 0), front);
    assert_eq!(
        met(&house.storeys[0], Look::Pale, 0, 0., 1),
        [16_290, 40_000, 63_710]
    );
    assert_eq!(
        met(&house.storeys[0], Look::Plaster, 3, 0.3, 0),
        [21_500, 61_176, 97_824]
    );
    assert_eq!(met(&house.storeys[0], Look::Pale, 2, 0., 2), [0]);
    assert_eq!(met(&house.storeys[1], Look::Pale, 2, 0., 2), [67_000]);
}

/// The left side of the front door is at 5. From there the joints lie 2.371 m
/// apart: 0.258, 2.629, 5, 7.371 and 9.742.
#[test]
fn a_joint_lies_where_one_wants_it() {
    let at = |at, axis| Joint { at, axis };
    let door = at([5., 0.01, 1.5], 0);
    let house = build_with(&sample(), &[door], true).unwrap();
    let plain = build(&sample(), true).unwrap();
    sound_within(&house, GRID);
    pictures(&house, &SKINS, 2.2e-3);
    let front = [2_580, 26_290, 50_000, 73_710, 97_420];
    assert_eq!(met(&house.storeys[0], Look::Pale, 2, 0., 0), front);
    // The floor above and the other side stay as they were.
    assert_eq!(
        met(&house.storeys[1], Look::Pale, 2, 0., 0),
        met(&plain.storeys[1], Look::Pale, 2, 0., 0)
    );
    assert_eq!(
        met(&house.storeys[0], Look::Plaster, 3, 0.3, 0),
        met(&plain.storeys[0], Look::Plaster, 3, 0.3, 0)
    );
    assert!(house.lost.is_empty() && house.key != plain.key);
    // One in the middle of a room, then one for the height of the front.
    let level = at([1., 0., 1.], 2);
    let house = build_with(&sample(), &[at([5., 1., 1.5], 0), level], true).unwrap();
    assert_eq!(house.lost, [0]);
    assert_eq!(met(&house.storeys[0], Look::Pale, 2, 0., 2), [10_000]);
    for bad in [at([5., 0., f32::NAN], 0), at([5., 0., 1.5], 3)] {
        let e = build_with(&sample(), &[door, bad], true).unwrap_err();
        assert!(e.starts_with("joint 1"), "{e}");
    }
}

/// A wall of 10 x 8 m from 0.7 up in walnut, 1.25 m wide and 2.9502 m high.
/// Eight pictures fit side by side. Upwards they begin at the lower edge: at
/// 0.7, 3.6502 and 6.6004. In front of a tread of 1.2 m no joint lies.
#[test]
fn a_high_wall_begins_at_its_lower_edge() {
    let skins = [Some(WALNUT); 6];
    let house = build(
        &[Solid::between(0, [1., 2., 0.7], [11., 2.3, 8.7], skins)],
        true,
    )
    .unwrap();
    let along: Vec<i64> = (0..9).map(|n| 10_000 + 12_500 * n).collect();
    assert_eq!(met(&house.storeys[0], Look::Walnut, 2, 2., 0), along);
    assert_eq!(
        met(&house.storeys[0], Look::Walnut, 2, 2., 2),
        [7_000, 36_502, 66_004]
    );
    // From 0 of the house a joint would lie at 6.25. It goes to 6.1.
    let tread = Solid::between(0, [6.1, 1., 0.], [7.3, 1.3, 0.2], skins);
    let house = build(&[tread], true).unwrap();
    assert_eq!(met(&house.storeys[0], Look::Walnut, 5, 0.2, 0), [61_000]);
}

/// Goes through the triangles alone: those which share an edge in one plane
/// and show the same picture at the same scale are one wall. On each of them
/// the joints have to lie as `Joint` says. Returns the walls, and how many
/// are longer than a picture.
fn laid_well(house: &House, skins: &[Skin]) -> [usize; 2] {
    let mut count = [0; 2];
    for s in &house.storeys {
        // By look, plane and scale: the corners and where picture 0 begins.
        type Flat = ([V3; 3], [f64; 3]);
        let mut planes: BTreeMap<(Look, usize, i64, usize), Vec<Flat>> = BTreeMap::new();
        for (look, m) in &s.meshes {
            for t in m.indices.chunks(3) {
                let v = [0, 1, 2].map(|i| m.vertices[usize::from(t[i])]);
                let at = v.map(|v| -> V3 {
                    std::array::from_fn(|i| f64::from(v.at[i]) + f64::from(s.origin[i]))
                });
                let tangent: V3 = std::array::from_fn(|i| f64::from(v[0].tangent[i]));
                let sign = |n: usize| if n % 2 == 1 { 1. } else { -1. };
                let side = (0..6).find(|&n| v[0].normal[n / 2] == sign(n));
                // Not on a tilted part.
                let Some(side) = side.filter(|_| tangent.iter().any(|v| v.abs() == 1.)) else {
                    continue;
                };
                let ways = [tangent, cross(v[0].normal.map(f64::from), tangent)];
                let fits = |s: &Skin| {
                    let size = s.look.size().map(|v| f64::from(v * s.k));
                    let up = if side / 2 == 2 { 1 } else { 2 };
                    s.look == *look
                        && ways[usize::from(!s.turned)][up] > 0.5
                        && (0..3).all(|i| {
                            (0..2).all(|n| {
                                let [a, b] = [i, (i + 1) % 3];
                                let grown = f64::from(v[b].texture[n] - v[a].texture[n]);
                                let far = dot(minus(at[b], at[a]), ways[n]);
                                (grown * size[n] - far).abs() < 2e-5 * size[n].max(1.)
                            })
                        })
                };
                let skin = skins.iter().position(fits);
                let skin = skin.unwrap_or_else(|| panic!("{look:?} at {at:?}: {v:?}"));
                let mut start = [0.; 3];
                for n in 0..2 {
                    let axis = (0..3).find(|&i| ways[n][i].abs() > 0.5).unwrap();
                    let size = f64::from(skins[skin].look.size()[n] * skins[skin].k);
                    start[axis] = at[0][axis] - ways[n][axis] * f64::from(v[0].texture[n]) * size;
                }
                let place = (at[0][side / 2] * 1e4).round() as i64;
                planes
                    .entry((*look, side, place, skin))
                    .or_default()
                    .push((at, start));
            }
        }
        for ((_, side, _, skin), all) in planes {
            // Which triangle each one hangs together with, by its edges.
            let mut to: Vec<usize> = (0..all.len()).collect();
            fn root(to: &[usize], mut n: usize) -> usize {
                while to[n] != n {
                    n = to[n];
                }
                n
            }
            let mut edges: HashMap<[[i64; 3]; 2], usize> = HashMap::new();
            for (n, (at, _)) in all.iter().enumerate() {
                let p = at.map(|p| p.map(|v| (v * 1e4).round() as i64));
                for i in 0..3 {
                    let (a, b) = (p[i], p[(i + 1) % 3]);
                    if let Some(m) = edges.insert([a.min(b), a.max(b)], n) {
                        let (a, b) = (root(&to, n), root(&to, m));
                        to[a.max(b)] = a.min(b);
                    }
                }
            }
            let mut walls: BTreeMap<usize, Vec<&Flat>> = BTreeMap::new();
            for (n, t) in all.iter().enumerate() {
                walls.entry(root(&to, n)).or_default().push(t);
            }
            let Skin { look, k, turned } = skins[skin];
            for wall in walls.values() {
                let up = if side / 2 == 2 { 1 } else { 2 };
                for axis in (0..3).filter(|&i| i != side / 2) {
                    let size = f64::from(look.size()[usize::from((axis == up) != turned)] * k);
                    let ends = |pick: fn(f64, f64) -> f64| {
                        let all = wall.iter().flat_map(|t| t.0.map(|p| p[axis]));
                        all.reduce(pick).unwrap()
                    };
                    let (lo, hi, joint) = (ends(f64::min), ends(f64::max), wall[0].1[axis]);
                    // How far a number is from a whole one, in metres.
                    let off = |v: f64| (v - v.round()).abs() * size;
                    for t in wall {
                        assert!(off((t.1[axis] - joint) / size) < 1e-3, "two starts");
                    }
                    let after = (joint - lo).rem_euclid(size);
                    count[0] += 1;
                    if hi - lo < size + 0.002 {
                        let inside = after > 0.0021 && lo + after < hi - 0.0021;
                        assert!(!inside, "a joint in {lo} to {hi}, {after} from its end");
                    } else if axis == 2 {
                        assert!(off(after / size) < 1e-3, "{after} above the lower edge");
                        count[1] += 1;
                    } else {
                        let before = (hi - joint).rem_euclid(size);
                        let same = (after - before).abs();
                        assert!(same.min(size - same) < 2e-3, "{after} and {before}");
                        assert!(after < 0.003 || after > size / 2. - 2e-3, "{after}");
                        count[1] += 1;
                    }
                }
            }
        }
    }
    count
}

#[test]
fn the_joints_are_laid_well_in_every_house() {
    println!("{:?}", laid_well(&build(&sample(), false).unwrap(), &SKINS));
    let all: Vec<Skin> = Look::ALL
        .into_iter()
        .flat_map(|look| [0.5, 1., 2.5, 7.3].map(|k| skin(look, k)))
        .flat_map(|s| [s, Skin { turned: true, ..s }])
        .collect();
    let sum = std::sync::Mutex::new([0; 2]);
    for_random_houses(4711, |n, r| {
        let mut solids = random_house(r, 0.005, 0);
        // In every second house all parts look the same, so the walls hang
        // together around their openings.
        if n / 4 % 2 == 0 {
            let one = std::array::from_fn(|i| solids[0].skins[i / 2 * 2]);
            solids.iter_mut().for_each(|s| s.skins = one);
        }
        let count = laid_well(&build(&solids, false).unwrap(), &all);
        let mut sum = sum.lock().unwrap();
        (0..2).for_each(|i| sum[i] += count[i]);
    });
    let [walls, long] = *sum.lock().unwrap();
    println!("{walls} lengths of walls, {long} longer than a picture");
    assert!(walls > 20_000 && long > 2_000);
}

/// Square metres of each look on one plane.
fn seen(house: &House, side: usize, at: f64) -> Vec<(Look, f64)> {
    let mut out: BTreeMap<Look, f64> = BTreeMap::new();
    for t in triangles_of(house) {
        let sign = if side % 2 == 1 { 1. } else { -1. };
        if t.normal[side / 2] == sign && (t.at[0][side / 2] - at).abs() < 1e-6 {
            *out.entry(t.look).or_default() += t.area();
        }
    }
    out.into_iter()
        .map(|(l, a)| (l, (a * 1e4).round() / 1e4))
        .collect()
}

/// A ring of four walls, 6 x 4 x 3 m and 0.3 thick, each with another stone
/// outside. By hand: no end shows at a corner, whether the walls cross there
/// or one stands between the others. On top each has the first of its own two
/// looks: 6 x 0.3 = 1.8 and 3.4 x 0.3 = 1.02 square metres.
#[test]
fn the_end_of_a_wall_looks_like_the_wall_beside_it() {
    let walnut = Skin { k: 2., ..WALNUT };
    for inset in [0., 0.3] {
        let part = |lo: [f32; 2], hi: [f32; 2], side: usize, outside: Skin| {
            let mut skins = [Some(Skin::BESIDE); 6];
            (skins[side], skins[side ^ 1]) = (Some(outside), Some(PLASTER));
            Solid::between(0, [lo[0], lo[1], 0.], [hi[0], hi[1], 3.], skins)
        };
        let all = [
            part([0., 0.], [6., 0.3], 2, PALE),
            part([0., 3.7], [6., 4.], 3, GREY),
            part([0., inset], [0.3, 4. - inset], 0, walnut),
            part([5.7, inset], [6., 4. - inset], 1, TIMBER),
        ];
        let house = build(&all, false).unwrap();
        assert_eq!(seen(&house, 2, 0.), [(Look::Pale, 18.)]);
        assert_eq!(seen(&house, 3, 4.), [(Look::Grey, 18.)]);
        assert_eq!(seen(&house, 0, 0.), [(Look::Walnut, 12.)]);
        assert_eq!(seen(&house, 1, 6.), [(Look::Timber, 12.)]);
        let top = [
            (Look::Pale, 1.8),
            (Look::Grey, 1.8),
            (Look::Walnut, 1.02),
            (Look::Timber, 1.02),
        ];
        assert_eq!(seen(&house, 5, 3.), top);
        // A name counts.
        let mut named = all;
        named[0].skins[0] = Some(TIMBER);
        let house = build(&named, false).unwrap();
        assert!(seen(&house, 0, 0.).contains(&(Look::Timber, 0.9)));
    }
}

#[test]
fn the_ends_of_all_walls_of_the_sample_are_pale() {
    let (all, named) = (sample(), all_named());
    let sides = |s: &[Solid]| -> Vec<_> { s.iter().flat_map(|s| s.skins).collect() };
    let (a, b) = (sides(&all), sides(&named));
    assert!(a.iter().zip(&b).filter(|(a, b)| a != b).count() > 100);
    for sheets in [false, true] {
        let (a, b) = (build(&all, sheets).unwrap(), build(&named, sheets).unwrap());
        assert!(a.storeys == b.storeys && a.key != b.key);
    }
    // The other way round on a mirror image.
    let one = |low, high| {
        let mut skins = [Some(Skin::BESIDE); 6];
        (skins[2], skins[3]) = (Some(low), Some(high));
        build(&[Solid::between(0, [0.; 3], [4., 0.3, 3.], skins)], false).unwrap()
    };
    for house in [one(PALE, PLASTER), one(PLASTER, PALE)] {
        assert_eq!(seen(&house, 0, 0.), [(Look::Pale, 0.9)]);
        assert_eq!(seen(&house, 5, 3.), [(Look::Pale, 1.2)]);
    }
    let mut lone = Solid::between(3, [0.; 3], [1.; 3], [Some(Skin::BESIDE); 6]);
    let e = build(&[all[0], lone], false).unwrap_err();
    assert!(e.starts_with("part 1:"), "{e}");
    lone.axes = climbing(0.5);
    let e = build(&[all[0], lone], false).unwrap_err();
    assert!(e.starts_with("part 1:"), "{e}");
    lone.skins[2] = Some(TIMBER);
    let house = build(&[lone], false).unwrap();
    assert!(triangles_of(&house).iter().all(|t| t.look == Look::Timber));
}

/// The title draws triangles in groups of 128. Such a group has to be small,
/// so the order goes by place. One that goes by direction is the measure.
#[test]
fn triangles_close_to_each_other_are_close_in_the_list() {
    let reach = |t: &[[V3; 3]]| -> f64 {
        let groups = t.chunks(128).map(|g| {
            let of = |i: usize, pick: fn(f64, f64) -> f64| {
                g.iter().flatten().map(|p| p[i]).reduce(pick).unwrap()
            };
            length(std::array::from_fn(|i| of(i, f64::max) - of(i, f64::min)))
        });
        groups.sum()
    };
    let house = build(&made_up(false), true).unwrap();
    let mut sums = [0.; 2];
    for (_, m) in house.storeys.iter().flat_map(|s| &s.meshes) {
        let mut own: Vec<([i32; 3], [V3; 3])> = Vec::new();
        for t in m.indices.chunks(3) {
            let v = [t[0], t[1], t[2]].map(|i| &m.vertices[usize::from(i)]);
            let way = v[0].normal.map(|n| (n * 100.) as i32);
            own.push((way, v.map(|v| v.at.map(f64::from))));
        }
        let at = |o: &[([i32; 3], [V3; 3])]| reach(&o.iter().map(|o| o.1).collect::<Vec<_>>());
        sums[0] += at(&own);
        own.sort_by_key(|o| o.0);
        sums[1] += at(&own);
    }
    println!(
        "groups reach {:.0} m, by direction {:.0} m",
        sums[0], sums[1]
    );
    assert!(sums[0] < sums[1]);
}

#[test]
fn a_house_takes_less_than_fifty_milliseconds() {
    for (name, solids) in [
        ("made up", made_up(false)),
        ("random", random_house(&mut Random(4), 0.005, 2)),
    ] {
        let mut times: Vec<f64> = (0..15)
            .map(|_| {
                let start = std::time::Instant::now();
                let house = build(&solids, false).unwrap();
                assert!(!house.storeys.is_empty());
                start.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let house = build(&solids, false).unwrap();
        for s in &house.storeys {
            let count = |f: fn(&Model) -> usize| s.meshes.iter().map(|m| f(&m.1)).sum::<usize>();
            println!(
                "{name}, floor {}: {} meshes, {} triangles, {} corners, {} boxes",
                s.floor,
                s.meshes.len(),
                count(|m| m.indices.len() / 3),
                count(|m| m.vertices.len()),
                s.obstacles.len()
            );
        }
        println!(
            "{name}: {} parts, {:.2} ms at best, {:.2} ms in the middle",
            solids.len(),
            times[0],
            times[7]
        );
        // Other work on the PC only makes a run slower, so the fastest one says
        // how long the house takes.
        assert!(times[0] < 50.);
    }
}

/// Writes the made-up house as an .obj file for a picture, if asked to.
#[test]
fn the_made_up_house_as_a_file() {
    let Ok(to) = std::env::var("SHELLMESH_OUT") else {
        return;
    };
    let mut out = String::from("# made-up house of shopmodelmesh_tests.rs\n");
    let mut n = 1;
    for s in &build(&made_up(false), false).unwrap().storeys {
        for (look, m) in &s.meshes {
            out += &format!("g floor{}_{look:?}\nusemtl {look:?}\n", s.floor);
            for v in &m.vertices {
                let at: V3 = std::array::from_fn(|i| f64::from(v.at[i]) + f64::from(s.origin[i]));
                out += &format!(
                    "v {:.4} {:.4} {:.4}\nvt {:.5} {:.5}\n",
                    at[0], at[1], at[2], v.texture[0], v.texture[1]
                );
                out += &format!("vn {} {} {}\n", v.normal[0], v.normal[1], v.normal[2]);
            }
            for t in m.indices.chunks(3) {
                let c = [0, 1, 2].map(|i| n + usize::from(t[i]));
                out += &format!("f {0}/{0}/{0} {1}/{1}/{1} {2}/{2}/{2}\n", c[0], c[1], c[2]);
            }
            n += m.vertices.len();
        }
    }
    std::fs::write(format!("{to}/made-up-house.obj"), out).unwrap();
}

#[test]
#[ignore]
fn where_the_time_goes() {
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1e3;
    for (name, solids) in [
        ("made up", made_up(false)),
        ("random", random_house(&mut Random(4), 0.005, 0)),
        ("rails", random_house(&mut Random(4), 0.005, 2)),
    ] {
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let (parts, slopes, edges) = measure(&solids).unwrap();
            let a = ms(t);
            let mut planes = Vec::new();
            let walls = walls(&parts, &mut planes);
            let mut pieces = faces(&walls, &planes, &edges, false);
            let b = ms(t);
            let mut loose = Vec::new();
            if slopes.iter().any(|s| s.drawn) {
                (pieces, loose) = tilt(&parts, &slopes, false, &mut planes, pieces);
            }
            let c = ms(t);
            let n = pieces.len();
            let f = settle(&planes, pieces, loose);
            let d = ms(t);
            for floor in 0..4 {
                let stops: Vec<&Part> = parts
                    .iter()
                    .filter(|p| p.stops && p.floor == floor)
                    .collect();
                boxes(&stops);
            }
            let e = ms(t);
            println!(
                "{name}: measure {a:.2} faces {:.2} tilt {:.2} settle {:.2} boxes {:.2}; {n} pieces, {} faces",
                b - a,
                c - b,
                d - c,
                e - d,
                f.len()
            );
        }
    }
}

/// What a part of a floor has to be when it comes back out of its file.
#[derive(Clone, Debug, PartialEq)]
struct Wanted {
    triangles: usize,
    corners: usize,
    /// Signed volume below its triangles, seen from the origin of the floor.
    /// The parts of a floor are open, so it means something only in a sum.
    volume: f64,
    /// By how much that may change if every corner moves by half a step of the
    /// packed numbers.
    off: f64,
    /// How many edges are open.
    open: usize,
}

type Shape = Vec<[V3; 3]>;

fn shape(points: &[V3], triangles: impl Iterator<Item = [usize; 3]>) -> Shape {
    triangles.map(|t| t.map(|i| points[i])).collect()
}

/// Edges which are not used as often there as back.
fn open_edges(t: &Shape) -> Vec<[V3; 2]> {
    let mut all: BTreeMap<[[u64; 3]; 2], i32> = BTreeMap::new();
    for t in t {
        // The very same numbers, but for the sign of a 0.
        let p = t.map(|p| p.map(|v| (v + 0.).to_bits()));
        for i in 0..3 {
            let (a, b) = (p[i], p[(i + 1) % 3]);
            *all.entry([a.min(b), a.max(b)]).or_default() += if a < b { 1 } else { -1 };
        }
    }
    let edge = |(e, n): (&[[u64; 3]; 2], &i32)| {
        std::iter::repeat_n(e.map(|p| p.map(f64::from_bits)), n.unsigned_abs() as usize)
    };
    all.iter().flat_map(edge).collect()
}

fn volume_of(t: &Shape, from: V3) -> f64 {
    let one = |t: &[V3; 3]| {
        let [a, b, c] = t.map(|p| std::array::from_fn(|i| p[i] + from[i]));
        dot(a, cross(b, c)) / 6.
    };
    t.iter().map(one).sum()
}

/// How much `volume_of` changes at most if each number is off by this.
fn unsure(t: &Shape, from: V3, by: V3) -> f64 {
    let one = |t: &[V3; 3]| -> f64 {
        let [a, b, c] = t.map(|p| std::array::from_fn(|i| p[i] + from[i]));
        let sides = [cross(b, c), cross(c, a), cross(a, b)];
        let all = sides
            .iter()
            .map(|s| (0..3).map(|i| s[i].abs() * by[i]).sum::<f64>());
        all.sum::<f64>() / 6.
    };
    t.iter().map(one).sum()
}

/// Half a step of the packed numbers: 24 bits across, 16 upwards. And what is
/// lost by an f32 as offset and step.
fn half_step(s: &Storey) -> V3 {
    std::array::from_fn(|i| {
        let long = f64::from(s.max[i]) - f64::from(s.min[i]);
        let top = if i == 2 { 65_535. } else { 16_777_215. };
        long / top / 2. + 3e-7 * long
    })
}

fn mesh_of(m: &Model) -> Shape {
    let points: Vec<V3> = m.vertices.iter().map(|v| v.at.map(f64::from)).collect();
    shape(
        &points,
        m.indices
            .chunks(3)
            .map(|t| [0, 1, 2].map(|i| usize::from(t[i]))),
    )
}

fn wanted(s: &Storey) -> Vec<Wanted> {
    let part = |(_, m): &(Look, Model)| {
        let t = mesh_of(m);
        Wanted {
            triangles: t.len(),
            corners: m.vertices.len(),
            volume: volume_of(&t, [0.; 3]),
            off: unsure(&t, [0.; 3], half_step(s)),
            open: open_edges(&t).len(),
        }
    };
    s.meshes.iter().map(part).collect()
}

/// Not the stock materials, but laid out as measured.
fn materials() -> Vec<(Look, super::Material)> {
    let one = super::super::draw::tests::material(true);
    Look::ALL.map(|l| (l, one.clone())).into()
}

/// A floor through the writer and the check of the file format. Every part has
/// to come back as it went in. Returns the file, the groups of each part, and
/// what the reader found, as one shape.
fn packed(s: &Storey) -> (Vec<u8>, Vec<usize>, Shape) {
    let before = wanted(s);
    let whole = s.whole(&materials()).unwrap();
    let (bytes, drawn) = super::super::draw::checked(&whole).unwrap();
    assert_eq!(drawn.solids.len(), s.obstacles.len());
    assert!(before.len() <= 32 && drawn.parts.len() == before.len());
    let mut all = Vec::new();
    for ((w, p), m) in before.iter().zip(&drawn.parts).zip(&s.meshes) {
        let own = p.triangles.iter().map(|t| t.map(usize::from));
        let t = shape(&p.points, own);
        assert_eq!((t.len(), p.points.len()), (w.triangles, w.corners));
        let by = (volume_of(&t, [0.; 3]) - w.volume).abs();
        assert!(by <= w.off, "{by} of {}", w.off);
        assert_eq!(open_edges(&t).len(), w.open);
        // All corners lie on tenths of a millimetre. Up to 6.5 m of height a
        // step is shorter, so there each one comes back on its own place.
        if s.max[2] - s.min[2] < 6.5 {
            let tenths = |p: V3| p.map(|v| (v * 1e4).round() as i64);
            for (p, v) in p.points.iter().zip(&m.1.vertices) {
                assert_eq!(tenths(*p), tenths(v.at.map(f64::from)));
            }
        }
        assert!(p.groups <= 2047 && w.corners <= 65_535);
        all.extend(t);
    }
    (bytes, drawn.parts.iter().map(|p| p.groups).collect(), all)
}

/// Sixty random houses with two floors and a roof. Every second one has rails,
/// which stop nobody: the file has no place for a tilted box.
fn two_floors() -> Vec<Vec<Solid>> {
    let mut out = Vec::new();
    for n in 0u64.. {
        let mut r = Random(n.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 6_060);
        let mut solids = random_house(&mut r, 0.005, 2 * (out.len() % 2));
        if solids.iter().map(|s| s.floor).max() == Some(2) {
            let tilted = solids.iter_mut().filter(|s| s.axes != SQUARE);
            tilted.for_each(|s| s.stops = false);
            out.push(solids);
        }
        if out.len() == 60 {
            break;
        }
    }
    out
}

/// By hand: the edges which are open on one floor are those where the other
/// floor goes on. So both have the same number, and together none is left but
/// the outline of the underside, which is not drawn. All floors together have
/// the volume of the plain grid.
#[test]
fn every_floor_goes_through_the_writer_of_the_file() {
    let mut most = [0; 5];
    for (n, solids) in [sample()].into_iter().chain(two_floors()).enumerate() {
        let house = build(&solids, n % 4 == 3).unwrap();
        let (mut sum, mut off, mut both) = (0., 0., Vec::new());
        for s in &house.storeys {
            let (bytes, groups, t) = packed(s);
            let from = s.origin.map(f64::from);
            let tenth =
                |p: V3| -> V3 { std::array::from_fn(|i| ((p[i] + from[i]) * 1e4).round() * 1e-4) };
            both.extend(t.iter().map(|t| t.map(tenth)));
            sum += volume_of(&t, from);
            off += unsure(&t, from, half_step(s));
            let corners = s.meshes.iter().map(|m| m.1.vertices.len()).max();
            let new = [
                bytes.len(),
                groups.len(),
                groups.into_iter().max().unwrap_or(0),
                corners.unwrap_or(0),
                s.obstacles.len(),
            ];
            most = std::array::from_fn(|i| most[i].max(new[i]));
        }
        let rails = solids.iter().any(|s| s.axes != SQUARE);
        if n == 0 {
            // The files of both floors fit together: only the outline of the
            // underside is open.
            let open = open_edges(&both);
            let low = |e: &[V3; 2]| e.iter().all(|p| (p[2] + 0.5).abs() < 1e-6);
            assert!(!open.is_empty() && open.iter().all(low), "{open:?}");
            // The underside at -0.5 adds 96 x 0.5 / 3 below it.
            assert!((sum + 96. * 0.5 / 3. - VOLUME).abs() < off + 1e-6, "{sum}");
        } else if !rails {
            let [_, v] = by_cells(&solids);
            assert!(
                (sum - v).abs() < off + 1e-6 * v,
                "house {n}: {sum} for {v}, {off}"
            );
        }
    }
    println!(
        "at most {} bytes, {} parts, {} groups and {} corners in one, {} boxes",
        most[0], most[1], most[2], most[3], most[4]
    );
}

#[test]
fn a_tilted_box_is_refused_with_its_number() {
    let house = build(&made_up(true), false).unwrap();
    let s = &house.storeys[0];
    let n = s.obstacles.iter().position(|o| o.axes != SQUARE).unwrap();
    let e = s.whole(&materials()).unwrap_err();
    assert!(e.starts_with(&format!("floor 0: box {n} at")), "{e}");
    assert!(house.storeys[1].whole(&materials()).is_ok());
    let few = &materials()[1..];
    let e = s.whole(few).unwrap_err();
    assert!(e.contains("no material for Pale"), "{e}");
}

/// Writes floors as files into a folder, if asked to, and before each one a
/// line for every part with what has to be in it. `box.py` reads them back
/// with the rules of the ray tracing.
fn as_files(to: &str, name: &str, solids: &[Solid], sheets: bool) {
    use std::io::Write;
    let list = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(format!("{to}/wanted.tsv"));
    let mut list = list.unwrap();
    let start = std::time::Instant::now();
    let house = build(solids, sheets).unwrap_or_else(|e| panic!("{name}: {e}"));
    let built = start.elapsed().as_secs_f64() * 1e3;
    for s in &house.storeys {
        let file = format!("{name}-floor{}.zdr", s.floor);
        for (n, (w, (look, _))) in wanted(s).iter().zip(&s.meshes).enumerate() {
            writeln!(
                list,
                "{file}\t{n}\t{look:?}\t{}\t{}\t{:.9}\t{:.9}\t{}",
                w.triangles, w.corners, w.volume, w.off, w.open
            )
            .unwrap();
        }
        list.flush().unwrap();
        let start = std::time::Instant::now();
        let whole = s.whole(&materials());
        let whole = whole.unwrap_or_else(|e| panic!("{name}: {e}"));
        let (bytes, drawn) = super::super::draw::checked(&whole)
            .unwrap_or_else(|e| panic!("{name}, floor {}: {e}", s.floor));
        let took = start.elapsed().as_secs_f64() * 1e3;
        let groups: Vec<_> = drawn.parts.iter().map(|p| p.groups).collect();
        println!(
            "FILE {file}: {} bytes, {} parts, groups {groups:?}, {} corners, {} triangles, {} boxes, house {built:.1} ms, file {took:.1} ms",
            bytes.len(),
            groups.len(),
            drawn.parts.iter().map(|p| p.points.len()).sum::<usize>(),
            drawn.parts.iter().map(|p| p.triangles.len()).sum::<usize>(),
            s.obstacles.len()
        );
        std::fs::write(format!("{to}/{file}"), bytes).unwrap();
    }
}

#[test]
fn floors_as_files() {
    let Ok(to) = std::env::var("SHELLMESH_FILES") else {
        return;
    };
    as_files(&to, "sample", &sample(), false);
    as_files(&to, "sample-sheets", &sample(), true);
    for (n, solids) in two_floors().iter().enumerate() {
        as_files(&to, &format!("random{n:02}"), solids, n % 4 == 3);
    }
    // Building, packing and checking a house, the fastest of fifteen.
    for sheets in [false, true] {
        let all = (0..15).map(|_| {
            let start = std::time::Instant::now();
            let house = build(&sample(), sheets).unwrap();
            let built = start.elapsed().as_secs_f64() * 1e3;
            for s in &house.storeys {
                super::super::draw::checked(&s.whole(&materials()).unwrap()).unwrap();
            }
            [built, start.elapsed().as_secs_f64() * 1e3]
        });
        let best = all.min_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
        println!(
            "TIME sample, sheets {sheets}: built {:.2} ms, with both files {:.2} ms",
            best[0], best[1]
        );
    }
}
