//! How the title packs a mesh for its mesh shaders, both ways. Read in the
//! shaders which our own translator had kept (01135efc26a7d6 for the points
//! and directions, 00a88c38156ffb for the groups), and in the title's own
//! reader of the groups (0x56DA270). shopmodelstock.rs tries every function
//! here on a mesh of the title before one of ours is made.
//!
//! The vertex data starts with a head of 0x80 bytes. Its first words say where
//! each element of a vertex lies, its last ones hold the frame of the points.
//! Then comes one run for each element. A point is two numbers of 24 bits and
//! one of 16, counted in steps from the lowest corner of the model.
//!
//! The groups are what a mesh shader draws at a time: at most 128 vertices and
//! 128 triangles, each with a ball around it.

/// Size of the head in front of the vertices.
pub(super) const HEAD: usize = 0x80;
/// Where the head has offset, order and scale of the points, and the scale of
/// texture places which are kept as whole numbers.
pub(super) const OFFSET: usize = 0x60;
pub(super) const ORDER: usize = 0x6C;
pub(super) const SCALE: usize = 0x70;
pub(super) const REPEAT: usize = 0x7C;
/// The element which each of the first words of the head stands for: point,
/// colour, directions, and two places in the textures.
pub(super) const HEAD_OF: [usize; 5] = [0, 24, 4, 28, 29];
/// Most vertices, and most triangles, in a group.
pub(super) const MOST: usize = 128;
/// In front of the groups, and one of them.
pub(super) const LIST: usize = 12;
pub(super) const GROUP: usize = 16;
/// The triangles have 11 bits for the number of their group.
const MOST_GROUPS: usize = 2047;

/// Which of the three packed numbers x, y and z are, for each order.
const ORDERS: [[usize; 3]; 3] = [[2, 1, 0], [1, 2, 0], [0, 1, 2]];
/// The largest value of each packed number.
const TOPS: [u32; 3] = [0xFF_FFFF, 0xFF_FFFF, 0xFFFF];

type Three = [f64; 3];

/// A place in the pictures in the shorter form: how many steps of 32767 to the
/// largest place of the part. And the place that these steps give.
pub(super) fn steps(place: f32, repeat: f32) -> i16 {
    (place / repeat * 32767.).round() as i16
}

pub(super) fn place(steps: i16, repeat: f32) -> f32 {
    f32::from(steps) / 32767. * repeat
}

/// How the points of one model are counted. The same for all its parts, so
/// that a corner which two materials share gets the same numbers in both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub offset: [f32; 3],
    pub order: u32,
    pub scale: [f32; 3],
}

impl Frame {
    /// For all points of a box. The 16 bits are for the height.
    pub(super) fn of(min: [f32; 3], max: [f32; 3]) -> Self {
        Self {
            offset: min,
            order: 2,
            scale: std::array::from_fn(|i| {
                ((f64::from(max[i]) - f64::from(min[i])) / f64::from(TOPS[i])) as f32
            }),
        }
    }

    pub(super) fn good(&self) -> bool {
        self.order < 3
            && self.offset.iter().all(|v| v.is_finite())
            && self.scale.iter().all(|v| v.is_finite() && *v > 0.)
    }

    pub(super) fn point(&self, [a, b]: [u32; 2]) -> Three {
        let packed = [a >> 8, a & 0xFF | (b & 0xFFFF) << 8, b >> 16];
        let v: Three = std::array::from_fn(|i| {
            f64::from(packed[i]) * f64::from(self.scale[i]) + f64::from(self.offset[i])
        });
        ORDERS[self.order as usize % 3].map(|i| v[i])
    }

    /// None if the point lies more than a step outside.
    pub(super) fn packed(&self, at: Three) -> Option<[u32; 2]> {
        let mut out = [0; 3];
        for (axis, i) in ORDERS[self.order as usize % 3].into_iter().enumerate() {
            let steps = (at[axis] - f64::from(self.offset[i])) / f64::from(self.scale[i]);
            let top = f64::from(TOPS[i]);
            if !(-1. ..=top + 1.).contains(&steps) {
                return None;
            }
            out[i] = steps.round().clamp(0., top) as u32;
        }
        let [a, b, c] = out;
        Some([a << 8 | b & 0xFF, b >> 8 | c << 16])
    }
}

fn dot(a: Three, b: Three) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross(a: Three, b: Three) -> Three {
    std::array::from_fn(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        a[j] * b[k] - a[k] * b[j]
    })
}

pub(super) fn unit(v: Three) -> Option<Three> {
    let len = dot(v, v).sqrt();
    (len.is_finite() && len > 1e-9).then(|| v.map(|v| v / len))
}

/// A corner of a triangle, and its place in the picture.
pub(super) type Corner = (Three, [f64; 2]);

/// How many square metres one picture covers on these triangles. None if they
/// show none of it.
pub(super) fn covers(triangles: impl Iterator<Item = [Corner; 3]>) -> Option<f64> {
    let (real, shown) = triangles
        .map(areas)
        .fold((0., 0.), |sum, [real, shown]| (sum.0 + real, sum.1 + shown));
    share(real, shown)
}

/// Twice the size of a triangle: in square metres, and in pictures.
fn areas([a, b, c]: [Corner; 3]) -> [f64; 2] {
    let [p, q] = [b, c].map(|x| std::array::from_fn(|i| x.0[i] - a.0[i]));
    let [s, t] = [b, c].map(|x| [x.1[0] - a.1[0], x.1[1] - a.1[1]]);
    let way = cross(p, q);
    [dot(way, way).sqrt(), (s[0] * t[1] - s[1] * t[0]).abs()]
}

fn share(real: f64, shown: f64) -> Option<f64> {
    let out = real / shown;
    (out.is_finite() && out > 0.).then_some(out)
}

/// A triangle that is lower than this in the picture does not count for
/// [`largest`]: the places are rounded in the file, and its size there could
/// be off by a tenth. A slab has a wide side with the same picture.
pub(super) const SLIM: f64 = 0.02;

/// How many square metres one picture covers where it is stretched the most,
/// but never less than on average.
///
/// All faces of a material on a floor are one part, and the title knows one
/// number for it. By the average, a slab of 11.6 times the size beside many
/// small ones got pictures that were up to 1.5 levels too coarse, on
/// 23 December 2026. By the largest the small ones get finer pictures than
/// they need. These are the same pictures, only kept fine from farther away.
pub(super) fn largest(
    triangles: impl Iterator<Item = [Corner; 3]> + Clone,
    slim: f64,
) -> Option<f64> {
    let wide = triangles.clone().filter(|t| {
        let [a, b, c] = t.map(|corner| corner.1);
        let long = [(a, b), (b, c), (c, a)].map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]));
        areas(*t)[1] >= slim * long.into_iter().fold(0., f64::max)
    });
    let most = wide.filter_map(|t| {
        let [real, shown] = areas(t);
        share(real, shown)
    });
    let average = covers(triangles)?;
    Some(most.fold(average, f64::max))
}

/// Which way a vertex faces, and how its texture lies there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Facing {
    pub normal: Three,
    pub tangent: Three,
    /// The mark at bit 30.
    pub mark: bool,
}

/// Two directions in the plane of `n` to count the tangent's angle from.
fn plane(n: Three) -> (Three, Three) {
    let s = if n[2] >= 0. { 1. } else { -1. };
    let a = 1. / (s + n[2]);
    (
        [s * n[0] * n[0] * a - 1., s * n[0] * n[1] * a, s * n[0]],
        [n[0] * n[1] * a, n[1] * n[1] * a - s, n[1]],
    )
}

/// A direction from its place on the unfolded eight-sided body.
fn unfold(mut x: f64, mut y: f64) -> Three {
    let z = 1. - x.abs() - y.abs();
    let t = (-z).clamp(0., 1.);
    x += if x >= 0. { -t } else { t };
    y += if y >= 0. { -t } else { t };
    unit([x, y, z]).unwrap_or([0., 0., 1.])
}

impl Facing {
    /// Also says whether the word has the form that `packed` makes (bit 31).
    pub(super) fn of(word: u32) -> (Self, bool) {
        let part = |from: u32, bits: u32, top: f64| {
            f64::from(word >> from & ((1 << bits) - 1)) * 2. / top - 1.
        };
        let mark = word >> 30 & 1 == 1;
        if word >> 31 == 0 {
            let facing = Self {
                normal: unfold(part(0, 8, 255.), part(8, 8, 255.)),
                tangent: unfold(part(16, 7, 127.), part(23, 7, 127.)),
                mark,
            };
            return (facing, false);
        }
        let normal = unfold(part(0, 10, 1023.), part(10, 10, 1023.));
        let (u, v) = plane(normal);
        let (sin, cos) = (part(20, 10, 1023.) * std::f64::consts::PI).sin_cos();
        let facing = Self {
            normal,
            tangent: std::array::from_fn(|i| cos * u[i] - sin * v[i]),
            mark,
        };
        (facing, true)
    }

    /// None if a direction has no length, or both are the same.
    pub(super) fn packed(&self) -> Option<u32> {
        let n = unit(self.normal)?;
        let sum = n[0].abs() + n[1].abs() + n[2].abs();
        let [mut x, mut y] = [n[0] / sum, n[1] / sum];
        if n[2] < 0. {
            let side = |v: f64| if v >= 0. { 1. } else { -1. };
            (x, y) = ((1. - y.abs()) * side(x), (1. - x.abs()) * side(y));
        }
        let ten = |v: f64| ((v + 1.) * 1023. / 2.).round().clamp(0., 1023.) as u32;
        let word = ten(x) | ten(y) << 10;
        // The angle counts from the normal that the shader gets back.
        let (u, v) = plane(Self::of(word | 1 << 31).0.normal);
        let t = unit(self.tangent)?;
        let (along, across) = (dot(t, u), -dot(t, v));
        if along.hypot(across) < 0.1 {
            return None;
        }
        let angle = ten(across.atan2(along) / std::f64::consts::PI);
        Some(word | angle << 20 | u32::from(self.mark) << 30 | 1 << 31)
    }

    /// Whether both words mean the same to the eye: at most two steps apart.
    pub(super) fn close(&self, other: &Self) -> bool {
        let near = |a: Three, b: Three| dot(a, b) > 1. - 1e-4;
        near(self.normal, other.normal)
            && near(self.tangent, other.tangent)
            && self.mark == other.mark
    }
}

/// Half precision, rounded to the nearest. Beyond its range: an error.
pub(super) fn half(v: f32) -> Result<u16, String> {
    let sign = (v.to_bits() >> 16 & 0x8000) as u16;
    let a = v.abs();
    if !(a < 65520.) {
        return Err(format!("{v} does not fit into half precision"));
    }
    if a < 2f32.powi(-14) {
        // Steps of 2^-24. The step above the last is the first normal one.
        return Ok(sign | (a * 2f32.powi(24)).round_ties_even() as u16);
    }
    let bits = a.to_bits() - (112 << 23);
    let (whole, rest) = (bits >> 13, bits & 0x1FFF);
    let up = rest > 0x1000 || rest == 0x1000 && whole & 1 == 1;
    Ok(sign | (whole + u32::from(up)) as u16)
}

pub(super) fn from_half(v: u16) -> f32 {
    let (e, m) = (i32::from(v >> 10 & 31), f32::from(v & 0x3FF));
    let a = match e {
        0 => m * 2f32.powi(-24),
        e => (1. + m / 1024.) * 2f32.powi(e - 15),
    };
    if v & 0x8000 == 0 { a } else { -a }
}

/// The ball around a group: three numbers of 12 bits over a range of
/// `2^(7+wide)` m to both sides, and the radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ball {
    pub centre: [u16; 3],
    pub wide: u8,
    pub radius: u16,
}

impl Ball {
    fn range(wide: u8) -> f64 {
        f64::from(128 << wide)
    }

    pub(super) fn middle(&self) -> Three {
        let range = Self::range(self.wide);
        self.centre
            .map(|v| f64::from(v) * (2. * range / 4095.) - range)
    }

    fn at(middle: Three, wide: u8) -> [u16; 3] {
        let range = Self::range(wide);
        middle.map(|v| {
            ((v + range) * 4095. / (2. * range))
                .round()
                .clamp(0., 4095.) as u16
        })
    }

    /// How far the farthest point lies outside.
    pub(super) fn outside(&self, points: impl Iterator<Item = Three>) -> f64 {
        let (m, r) = (self.middle(), f64::from(from_half(self.radius)));
        points
            .map(|p| {
                let d: Three = std::array::from_fn(|i| p[i] - m[i]);
                dot(d, d).sqrt() - r
            })
            .fold(f64::NEG_INFINITY, f64::max)
    }

    fn around(points: &[Three]) -> Result<Self, String> {
        let end = |i: usize, up: f64| {
            points
                .iter()
                .fold(f64::NEG_INFINITY, |m, p| m.max(up * p[i]))
        };
        let middle: Three = std::array::from_fn(|i| (end(i, 1.) - end(i, -1.)) / 2.);
        let far = middle.iter().fold(0., |m: f64, v| m.max(v.abs()));
        let wide = (0..16)
            .find(|&w| far <= Self::range(w))
            .ok_or("a group too far from the model's origin")?;
        let mut ball = Self {
            centre: Self::at(middle, wide),
            wide,
            radius: 0,
        };
        // A little more, so that rounding never cuts a corner off.
        let radius = ball.outside(points.iter().copied()) * 1.001 + 1e-3;
        ball.radius = half(radius as f32)? + 1;
        Ok(ball)
    }
}

/// One group: where its vertices and triangles lie in the lists, and its ball.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Group {
    pub vertices: (usize, usize),
    pub triangles: (usize, usize),
    pub ball: Ball,
    /// 0: the shader does not leave the group out for facing away.
    pub cone: u32,
}

impl Group {
    pub(super) fn of(w: [u32; 4]) -> Self {
        Self {
            vertices: (
                (w[1] & 0xFFFF | (w[0] >> 14 & 1) << 16) as usize,
                (w[0] & 0x7F) as usize + 1,
            ),
            triangles: (
                (w[1] >> 16 | (w[0] >> 15 & 1) << 16) as usize,
                (w[0] >> 7 & 0x7F) as usize + 1,
            ),
            ball: Ball {
                centre: [w[2] & 0xFFF, w[2] >> 12 & 0xFFF, w[3] & 0xFFF].map(|v| v as u16),
                wide: (w[2] >> 28) as u8,
                radius: (w[0] >> 16) as u16,
            },
            cone: w[3] >> 14,
        }
    }

    pub(super) fn words(&self) -> [u32; 4] {
        let [v, n] = [self.vertices.0 as u32, self.vertices.1 as u32 - 1];
        let [t, m] = [self.triangles.0 as u32, self.triangles.1 as u32 - 1];
        let c = self.ball.centre.map(u32::from);
        [
            n | m << 7 | (v >> 16) << 14 | (t >> 16) << 15 | u32::from(self.ball.radius) << 16,
            v & 0xFFFF | (t & 0xFFFF) << 16,
            c[0] | c[1] << 12 | u32::from(self.ball.wide) << 28,
            c[2] | self.cone << 14,
        ]
    }
}

/// All triangles of one part of a mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct List {
    pub groups: Vec<Group>,
    /// Three places in the vertices of the triangle's own group.
    pub triangles: Vec<[u8; 3]>,
    /// The vertices of all groups, one group after the other.
    pub vertices: Vec<u16>,
}

fn triangle(t: [u8; 3], group: usize) -> u32 {
    u32::from(t[0]) | u32::from(t[1]) << 7 | u32::from(t[2]) << 14 | (group as u32) << 21
}

impl List {
    /// `indices` has three for each triangle.
    pub(super) fn of(points: &[Three], indices: &[u16]) -> Result<Self, String> {
        let mut out = Self::default();
        let mut own: Vec<u16> = Vec::new();
        let mut first = 0;
        for t in indices.chunks_exact(3) {
            let new = (0..3)
                .filter(|&i| !own.contains(&t[i]) && !t[..i].contains(&t[i]))
                .count();
            if own.len() + new > MOST || out.triangles.len() - first == MOST {
                out.close(points, &mut own, first)?;
                first = out.triangles.len();
            }
            out.triangles.push(std::array::from_fn(|i| {
                let at = own.iter().position(|v| *v == t[i]).unwrap_or(own.len());
                if at == own.len() {
                    own.push(t[i]);
                }
                at as u8
            }));
        }
        out.close(points, &mut own, first)?;
        if out.groups.is_empty() || out.groups.len() > MOST_GROUPS {
            return Err(format!("{} groups", out.groups.len()));
        }
        if out.triangles.len() >= 1 << 17 || out.vertices.len() >= 1 << 17 {
            return Err("too many triangles for one part".into());
        }
        Ok(out)
    }

    fn close(&mut self, points: &[Three], own: &mut Vec<u16>, first: usize) -> Result<(), String> {
        if own.is_empty() {
            return Ok(());
        }
        let around = own
            .iter()
            .map(|&v| points.get(usize::from(v)).copied())
            .collect::<Option<Vec<_>>>()
            .ok_or("an index without a vertex")?;
        self.groups.push(Group {
            vertices: (self.vertices.len(), own.len()),
            triangles: (first, self.triangles.len() - first),
            ball: Ball::around(&around)?,
            cone: 0,
        });
        self.vertices.append(own);
        Ok(())
    }

    /// The counts beside the pointer to the list. `flag` is bit 39, whose
    /// meaning is not known.
    pub(super) fn counts(&self, flag: bool) -> u64 {
        self.groups.len() as u64
            | (self.triangles.len() as u64) << 16
            | u64::from(flag) << 39
            | (self.vertices.len() as u64) << 40
    }

    /// The head has the lengths of the three lists behind it. The third one was
    /// 151 in the stock rug, with 151 vertices in its groups.
    pub(super) fn bytes(&self) -> Vec<u8> {
        let lengths = [self.groups.len(), self.triangles.len(), self.vertices.len()];
        let mut words: Vec<u32> = lengths.map(|n| n as u32).into();
        words.extend(self.groups.iter().flat_map(Group::words));
        for (n, g) in self.groups.iter().enumerate() {
            let own = &self.triangles[g.triangles.0..g.triangles.0 + g.triangles.1];
            words.extend(own.iter().map(|t| triangle(*t, n)));
        }
        let mut out: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        out.extend(self.vertices.iter().flat_map(|v| v.to_le_bytes()));
        out
    }

    /// Every number that a mesh shader uses as an address or as a count is
    /// looked at: one out of range, and there is no list. `count`: how many
    /// vertices there are.
    pub(super) fn read(data: &[u8], counts: u64, count: usize) -> Result<Self, String> {
        let word = |at: usize| {
            data.get(at..at + 4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .ok_or_else(|| format!("the list of groups ends at {:X}", data.len()))
        };
        let [groups, triangles] = [word(0)? as usize & 0x1_FFFF, word(4)? as usize];
        let third = word(8)? as usize;
        let beside = [0x7FFF, 0x7F_FFFF, 0x7F_FFFF];
        let [g, t, v]: [usize; 3] =
            std::array::from_fn(|i| (counts >> [0, 16, 40][i] & beside[i]) as usize);
        if groups != g || triangles != t || groups == 0 || groups > MOST_GROUPS {
            return Err(format!(
                "{groups} groups and {triangles} triangles, but {g} and {t} beside the pointer"
            ));
        }
        let mut out = Self::default();
        let first = LIST + GROUP * groups;
        for n in 0..groups {
            let at = LIST + GROUP * n;
            let w = [word(at)?, word(at + 4)?, word(at + 8)?, word(at + 12)?];
            let group = Group::of(w);
            // 0x7F + 1 is the most that the bits can say, so 128 always holds.
            let next = (out.vertices.len(), out.triangles.len());
            if (group.vertices.0, group.triangles.0) != next {
                return Err(format!("group {n} does not start where the last one ends"));
            }
            for i in 0..group.triangles.1 {
                let w = word(first + 4 * (group.triangles.0 + i))?;
                let own = [w & 0x7F, w >> 7 & 0x7F, w >> 14 & 0x7F].map(|v| v as u8);
                if w as usize >> 21 != n {
                    return Err(format!("a triangle of group {n} says {}", w >> 21));
                }
                if own.iter().any(|&v| usize::from(v) >= group.vertices.1) {
                    return Err(format!("a triangle of group {n} has a vertex too many"));
                }
                out.triangles.push(own);
            }
            for i in 0..group.vertices.1 {
                let at = first + 4 * triangles + 2 * (group.vertices.0 + i);
                let v = data
                    .get(at..at + 2)
                    .ok_or("the list of vertices ends early")?;
                let v = u16::from_le_bytes([v[0], v[1]]);
                if usize::from(v) >= count {
                    return Err(format!("group {n} has vertex {v} of {count}"));
                }
                out.vertices.push(v);
            }
            out.groups.push(group);
        }
        if out.vertices.len() != third {
            return Err(format!(
                "the groups have {} vertices, the third word says {third}",
                out.vertices.len()
            ));
        }
        if (out.triangles.len(), out.vertices.len()) != (t, v) {
            return Err(format!(
                "the groups have {} triangles and {} vertices, the head says {t} and {v}",
                out.triangles.len(),
                out.vertices.len()
            ));
        }
        Ok(out)
    }

    /// Bytes that a list with these numbers needs.
    pub(super) fn size(&self) -> usize {
        LIST + GROUP * self.groups.len() + 4 * self.triangles.len() + 2 * self.vertices.len()
    }

    /// The triangles as indices of the vertices.
    pub(super) fn indices(&self) -> Vec<[u16; 3]> {
        let mut out = Vec::with_capacity(self.triangles.len());
        for g in &self.groups {
            for t in &self.triangles[g.triangles.0..g.triangles.0 + g.triangles.1] {
                out.push(t.map(|v| self.vertices[g.vertices.0 + usize::from(v)]));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Always the same numbers, spread over 32 bits.
    fn numbers() -> impl Iterator<Item = u32> {
        let mut state = 0x1234_5678_9ABC_DEF1_u64;
        std::iter::repeat_with(move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 16) as u32
        })
    }

    #[test]
    fn every_word_of_a_point_comes_back() {
        let mut n = numbers();
        for order in 0..3 {
            let f = Frame {
                offset: [-12.345, 7.5, -0.02],
                order,
                scale: [1.7e-6, 1.3e-6, 6.1e-5],
            };
            for _ in 0..20_000 {
                let w = [n.next().unwrap(), n.next().unwrap()];
                assert_eq!(f.packed(f.point(w)), Some(w));
            }
        }
    }

    /// Two triangles of a flat rectangle, one picture for each `side` metres.
    fn flat(wide: f64, high: f64, side: f64) -> [[Corner; 3]; 2] {
        let at = |x: f64, y: f64| ([x, y, 0.], [x / side, y / side]);
        let [a, b, c, d] = [at(0., 0.), at(wide, 0.), at(wide, high), at(0., high)];
        [[a, b, c], [a, c, d]]
    }

    #[test]
    fn the_most_stretched_face_counts_and_not_the_average() {
        let near = |found: Option<f64>, wanted: f64| {
            let found = found.unwrap();
            assert!(
                (found - wanted).abs() < wanted * 1e-9,
                "{found} for {wanted}"
            );
        };
        let of = |faces: &[[[Corner; 3]; 2]], slim| {
            let all: Vec<_> = faces.iter().flatten().copied().collect();
            (covers(all.iter().copied()), largest(all.into_iter(), slim))
        };
        // Alike everywhere: both numbers are the same.
        let (average, most) = of(&[flat(4., 3., 2.), flat(1., 1., 2.)], SLIM);
        near(average, 4.);
        near(most, 4.);
        // One large face of 12 m for a picture, and ten of 2 m.
        let mut faces = vec![flat(6., 5., 12.)];
        faces.extend([flat(3., 1., 2.); 10]);
        let (average, most) = of(&faces, SLIM);
        near(average, 60. / (30. / 144. + 30. / 4.));
        near(most, 144.);
        // The edge of a slab is lower in the picture than its rounding allows.
        let edge = [flat(5., 0.1, 12.), flat(3., 3., 2.)];
        near(of(&edge, SLIM).1, of(&edge, SLIM).0.unwrap());
        near(of(&edge, 0.).1, 144.);
        // Never less than on average, and nothing without a picture.
        let edges = [flat(5., 0.1, 12.); 2];
        near(of(&edges, SLIM).1, 144.);
        let none = flat(1., 1., f64::INFINITY);
        assert_eq!(of(&[none], SLIM), (None, None));
        // A face without a picture beside one that has it.
        near(of(&[none, flat(1., 1., 2.)], SLIM).1, 8.);
    }

    #[test]
    fn the_axes_follow_the_order() {
        let f = |order| Frame {
            offset: [100., 200., 300.],
            order,
            scale: [1.; 3],
        };
        // 1, 2 and 3 steps.
        let w = [1 << 8 | 2, 3 << 16];
        assert_eq!(f(0).point(w), [303., 202., 101.]);
        assert_eq!(f(1).point(w), [202., 303., 101.]);
        assert_eq!(f(2).point(w), [101., 202., 303.]);
    }

    #[test]
    fn a_corner_that_two_parts_share_is_one_point() {
        // A floor as in a drawn house.
        let (min, max) = ([-15., -10., -0.3], [15., 10., 3.7]);
        let f = Frame::of(min, max);
        assert_eq!(f, Frame::of(min, max));
        let steps = [30. / 16_777_215., 20. / 16_777_215., 4. / 65_535.];
        let mut n = numbers();
        for _ in 0..20_000 {
            let at: Three = std::array::from_fn(|i| {
                let part = f64::from(n.next().unwrap()) / f64::from(u32::MAX);
                f64::from(min[i]) + part * f64::from(max[i] - min[i])
            });
            let back = f.point(f.packed(at).unwrap());
            for i in 0..3 {
                assert!(
                    (back[i] - at[i]).abs() < steps[i] * 0.51 + 3e-6,
                    "{at:?} {back:?}"
                );
            }
        }
        for corner in [min, max] {
            let corner = corner.map(f64::from);
            let back = f.point(f.packed(corner).unwrap());
            assert!((0..3).all(|i| (back[i] - corner[i]).abs() < 3e-6));
        }
        assert_eq!(f.packed([15.1, 0., 0.]), None);
        assert_eq!(f.packed([0., 0., f64::NAN]), None);
    }

    #[test]
    fn every_direction_comes_back_as_the_same_one() {
        let mut n = numbers();
        let mut other = 0;
        for _ in 0..50_000 {
            let word = n.next().unwrap() | 1 << 31;
            let (facing, form) = Facing::of(word);
            assert!(form);
            assert!((dot(facing.normal, facing.tangent)).abs() < 1e-9);
            assert!((dot(facing.tangent, facing.tangent) - 1.).abs() < 1e-9);
            let again = facing.packed().unwrap();
            other += u32::from(again != word);
            assert!(facing.close(&Facing::of(again).0), "{word:08X} {again:08X}");
        }
        // Only at the edges, where two words mean one direction.
        assert!(other < 500, "{other}");
    }

    #[test]
    fn the_six_sides_of_a_box_are_kept() {
        for axis in 0..3 {
            for side in [1., -1.] {
                for along in (0..3).filter(|a| *a != axis) {
                    for mark in [false, true] {
                        let mut f = Facing {
                            normal: [0.; 3],
                            tangent: [0.; 3],
                            mark,
                        };
                        f.normal[axis] = side;
                        f.tangent[along] = 1.;
                        let back = Facing::of(f.packed().unwrap()).0;
                        assert!(f.close(&back), "{f:?} {back:?}");
                    }
                }
            }
        }
        let same = Facing {
            normal: [0., 0., 1.],
            tangent: [0., 0., 1.],
            mark: false,
        };
        assert_eq!(same.packed(), None);
    }

    #[test]
    fn the_shorter_form_of_a_direction_is_read() {
        // Both in the middle of the unfolded body, but for half a step.
        let (f, form) = Facing::of(0x7F | 0x7F << 8 | 0x7F << 16 | 0x3F << 23 | 1 << 30);
        assert!(!form && f.mark);
        assert!(f.normal[2] > 0.999);
        assert!(f.tangent[0] > 0.98, "{f:?}");
    }

    #[test]
    fn half_precision_is_exact_for_known_numbers() {
        for (v, bits) in [
            (0., 0),
            (1., 0x3C00),
            (-2., 0xC000),
            (0.5, 0x3800),
            (65504., 0x7BFF),
            (6.103_515_6e-5, 0x0400),
            (5.960_464_5e-8, 0x0001),
            (1. / 3., 0x3555),
        ] {
            assert_eq!(half(v), Ok(bits), "{v}");
        }
        for bits in (0..0x7C00).chain(0x8000..0xFC00) {
            assert_eq!(half(from_half(bits)), Ok(bits));
        }
        assert!(half(70_000.).is_err() && half(f32::NAN).is_err());
    }

    /// `side` by `side` fields on a hilly floor.
    pub(in super::super) fn hills(side: u16) -> (Vec<Three>, Vec<u16>) {
        let points = (0..=side)
            .flat_map(|y| {
                (0..=side).map(move |x| {
                    let [x, y] = [f64::from(x), f64::from(y)];
                    [x * 0.5, y * 0.5, (x * 0.7).sin() * (y * 0.4).cos()]
                })
            })
            .collect();
        let row = side + 1;
        let indices = (0..side)
            .flat_map(|y| (0..side).map(move |x| y * row + x))
            .flat_map(|i| [i, i + 1, i + row + 1, i, i + row + 1, i + row])
            .collect();
        (points, indices)
    }

    #[test]
    fn a_mesh_comes_back_out_of_its_groups() {
        let (points, indices) = hills(60);
        let list = List::of(&points, &indices).unwrap();
        assert!(list.groups.len() > 50);
        let found: Vec<u16> = list.indices().into_iter().flatten().collect();
        assert_eq!(found, indices);
        for g in &list.groups {
            assert!(g.vertices.1 <= MOST && g.triangles.1 <= MOST);
            let own = &list.vertices[g.vertices.0..g.vertices.0 + g.vertices.1];
            let inside = own.iter().map(|&v| points[usize::from(v)]);
            assert!(g.ball.outside(inside) < 0.);
            assert_eq!(Group::of(g.words()), *g);
        }
        let bytes = list.bytes();
        assert_eq!(bytes.len(), list.size());
        let counts = list.counts(true);
        assert_eq!(List::read(&bytes, counts, points.len()), Ok(list.clone()));
        assert!(List::of(&points[..100], &indices).is_err());
    }

    #[test]
    fn a_number_out_of_range_leaves_no_list() {
        let (points, indices) = hills(12);
        let list = List::of(&points, &indices).unwrap();
        let (bytes, counts) = (list.bytes(), list.counts(false));
        let count = points.len();
        let groups = list.groups.len();
        assert!(groups > 1);
        let bad = |at: usize, v: u32| {
            let mut b = bytes.clone();
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
            List::read(&b, counts, count).unwrap_err()
        };
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert!(bad(0, 9).contains("beside the pointer"));
        assert!(bad(4, 1).contains("beside the pointer"));
        // One vertex fewer, one triangle fewer, the next group's places.
        assert!(bad(LIST, word(LIST) - 1).contains("group"));
        assert!(bad(LIST, word(LIST) - (1 << 7)).contains("group"));
        assert!(bad(LIST + GROUP + 4, word(LIST + GROUP + 4) + 1).contains("does not start"));
        let first = LIST + GROUP * groups;
        assert!(bad(first, word(first) | 0x7F).contains("a vertex too many"));
        assert!(bad(first, word(first) | 1 << 21).contains("says"));
        let vertices = first + 4 * list.triangles.len();
        assert!(bad(vertices, count as u32).contains("has vertex"));
        assert!(List::read(&bytes[..bytes.len() - 1], counts, count).is_err());
        assert!(List::read(&bytes, counts + (1 << 40), count).is_err());
        assert!(List::read(&bytes, counts, count - 1).is_err());
    }
}
