//! The opening over a flight. The shell closes every floor with a few leaves
//! as long as the house: stone to look at, a white sheet under it which
//! carries the player, the ceiling below, and white sheets in the edge between
//! them. None of them can be cut. So the floor at the head of a flight is laid
//! again around the opening, each of the first three with the fewest leaves
//! which reach. Narrow leaves on end line the opening, and pale strips close
//! the edge outside. Nothing of it needs a raw deck. Blinds under the ceiling
//! are laid again as well.
//!
//! Leaves lie in the metres of the house. What stands around the opening is
//! laid out as `Shaft` sees it: `u` across the flight and `v` from its head
//! towards its foot.
use super::super::mansionplan::{
    Rect, floor,
    shaft::{self, Make, Shaft},
};
use super::envelope::PROUD;
use super::patch;
use super::sheet::{self, Field, Look, Stone};
use super::{Extra, ORIGIN, Shell, WALL_HEIGHT, facade, mm3, site, world};

/// An opening in a floor.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Cut {
    /// Half its width, as far as a foot could fall.
    pub half: f32,
    /// A slope under the steps ends here.
    pub head: f32,
    pub far: f32,
    /// The finished edge at the head.
    pub lip: f32,
    /// Walnut under the flight ends there, so nobody sees that edge.
    pub hidden: bool,
}

pub(super) const fn cut(make: Make) -> Cut {
    match make {
        Make::Oak => Cut {
            half: 1.,
            // Half a tread before the head, as the slope.
            head: shaft::RUN / 38.,
            far: 4.5,
            lip: 0.195,
            hidden: false,
        },
        // The beam of the model lies in the floor, 2.65 m from the head and
        // 0.94 m from the middle at the nearest.
        Make::Ship => Cut {
            half: 0.96,
            head: -0.03,
            far: 2.66,
            lip: 0.,
            hidden: true,
        },
    }
}

/// The opening which a flight leaves in the floor above it.
pub(super) fn opening(s: Shaft) -> Rect {
    let cut = cut(s.make);
    s.rect([-cut.half, cut.half], [cut.head, cut.far])
}

impl Cut {
    pub const fn end(self) -> f32 {
        self.far - 0.015
    }

    /// The lining at the sides stands a little inside.
    pub const fn side(self) -> f32 {
        self.half - 0.018
    }
}

/// Face of the stone over the raw deck, as the shell lays it.
pub(super) const FACE: f32 = 0.018;
/// Where two leaves overlap, one is this far behind the other.
const STEP: f32 = 0.002;
/// The same under the stone, where nobody sees them. The player sinks in less.
const UNSEEN: f32 = 0.001;
/// Room for so many of them over each other.
pub(super) const DEEP: f32 = 3. * STEP;
/// The narrow leaves nearest to the white sheet.
const SLIM: Stone = Stone::SlimPale;
/// How far they overlap. That is more than the dark edge of a marble leaf.
const LAP: f32 = 0.11;
/// The same in the edge outside, which nobody sees from above.
const HIDDEN_LAP: f32 = 0.02;
/// Stone and boards end inside the lining at the sides.
const INTO: f32 = 0.012;
/// The white sheet goes on over the lining. One sees the edge of the marble
/// 2.6 cm inside its box, and between it and the lining was a dark slit
/// (HomeScout 20261222-085617-390).
const OVER: f32 = 0.002;
/// The lining at both ends stands this far before their edges.
const BEFORE: f32 = 0.004;
/// The strips in the edge end this far inside of the sheet over them.
const INSET: f32 = 0.004;

/// Half the breadth a player takes on the stairs, over the treads of both
/// kinds.
const HEAD: f32 = 0.85;

type Range = [f32; 2];
type Area = [Range; 2];

/// The finished floor between two storeys, as the shell built it.
#[derive(Clone)]
pub(super) struct Floor {
    level: usize,
    house: Rect,
    /// Outline of its stone, of the ceiling and of what lies between.
    area: Rect,
    over: Rect,
    band: Rect,
    stone: Stone,
    ceiling: Stone,
    /// Face of the ceiling, over the deck.
    under: f32,
    /// Lowest cloth of the blinds under the ceiling, and their outline.
    cloth: Option<(f32, Rect)>,
    /// Where none of their boxes should hang: lamps and the heads of doors.
    clear: Vec<Rect>,
    /// What carries a player under the stone, and its outline. None if the
    /// stone does that itself.
    sheet: Option<(Stone, Rect)>,
    decks: Vec<usize>,
    leaves: Vec<usize>,
}

/// A leaf of the shell which lies flat, and whether it looks up.
fn flat_leaf(p: &Extra) -> Option<(Stone, bool)> {
    let stone = Stone::ALL.into_iter().find(|s| p.model == mm3(s.model()))?;
    let z = site::turned(stone.normal(), p)[2];
    (z.abs() > 0.99).then_some((stone, z > 0.))
}

fn flat([lo, hi]: [[f32; 3]; 2]) -> Rect {
    Rect {
        min: [lo[0], lo[1]],
        max: [hi[0], hi[1]],
    }
}

/// Is this a slab of the raw deck of `level`? Returns its box.
pub(super) fn deck(p: &Extra, level: usize) -> Option<[[f32; 3]; 2]> {
    if p.model != mm3(floor::MODEL) || p.tilt != floor::TILT {
        return None;
    }
    let (_, b) = facade::bounds(p)?;
    ((b[1][2] - level as f32 * WALL_HEIGHT).abs() < 0.05).then_some(b)
}

/// The same for whatever carries a player there, a slab or a leaf of stone.
pub(super) fn walked(p: &Extra, level: usize) -> Option<[[f32; 3]; 2]> {
    if !p.collision || !flat_leaf(p).is_some_and(|(_, up)| up) {
        return deck(p, level);
    }
    let (_, b) = facade::bounds(p)?;
    ((b[1][2] - level as f32 * WALL_HEIGHT).abs() < 0.05).then_some(b)
}

impl Floor {
    pub fn stone(&self) -> Stone {
        self.stone
    }

    /// The space between the ceiling below and the face of the stone.
    pub fn hollow(&self) -> [[f32; 3]; 2] {
        let top = self.level as f32 * WALL_HEIGHT;
        let Rect { min, max } = self.over;
        let (low, high) = (top + self.under, top + FACE);
        [[min[0], min[1], low], [max[0], max[1], high]]
    }

    /// The floor of `level`, which is over the first one.
    pub fn find(pieces: &[Extra], level: usize, house: Rect) -> Option<Self> {
        let top = level as f32 * WALL_HEIGHT;
        // Leaves which look up and down, by the height of their face.
        let (mut up, mut down) = (Vec::new(), Vec::new());
        let (mut decks, mut leaves) = (Vec::new(), Vec::new());
        let mut cloth: Option<(f32, Rect)> = None;
        for (i, p) in pieces.iter().enumerate() {
            let z = p.at[2] - ORIGIN[2] - top;
            // Skip most pieces before turning their corners.
            if !(-1.2..0.6).contains(&z) {
                continue;
            }
            let leaf = flat_leaf(p);
            let b = if leaf.is_some() {
                facade::bounds(p).map(|b| b.1)
            } else {
                deck(p, level)
            };
            let Some(b) = b else { continue };
            let r = flat(b);
            // The roof of the garage may lie as high.
            let c = r.center();
            if (0..2).any(|i| c[i] < house.min[i] || c[i] > house.max[i]) {
                continue;
            }
            match leaf {
                None => decks.push(i),
                // The cloth hangs over the lowest part of the boxes.
                Some((Stone::Blind, up)) => {
                    let z = b[0][2] - top + sheet::BOX[usize::from(!up)] * p.scale;
                    cloth = Some(cloth.map_or((z, r), |(low, all)| (low.min(z), all.union(r))));
                    leaves.push(i);
                }
                Some((s, true)) => {
                    let z = sheet::drawn(p).map_or(b[1][2], |z| z[0]);
                    up.push((z - top, s, r, p.collision));
                    leaves.push(i);
                }
                Some((s, false)) => {
                    down.push((b[0][2] - top, s, r, p.collision));
                    leaves.push(i);
                }
            }
        }
        // The stone is the highest and the ceiling the lowest. Between them the
        // shell has other sheets, which close the edge of the deck outside.
        type Lies = (f32, Stone, Rect, bool);
        let above = |a: &&Lies, b: &&Lies| a.0.total_cmp(&b.0);
        let stone = up.iter().max_by(above)?.1;
        let carries = up.iter().filter(|l| l.3 && l.1 != stone);
        let sheet = carries
            .map(|l| (l.1, l.2))
            .reduce(|a, b| (a.0, a.1.union(b.1)));
        let &(under, ceiling, ..) = down.iter().min_by(above)?;
        let of = |all: &[Lies], stone: Stone| {
            let same = all.iter().filter(|l| l.1 == stone).map(|l| l.2);
            same.reduce(Rect::union)
        };
        let area = of(&up, stone)?;
        Some(Self {
            level,
            house,
            area,
            over: of(&down, ceiling)?,
            band: grown(sheet.map_or(area, |s| s.1), -INSET),
            stone,
            ceiling,
            under,
            cloth,
            clear: Vec::new(),
            sheet,
            decks,
            leaves,
        })
    }
}

/// One leaf of a floor or a ceiling.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Leaf {
    at: [f32; 2],
    /// Its long side follows X.
    lies: bool,
    k: f32,
    /// Turned by half, so that its dark edge is on the other side.
    flip: bool,
    /// How many others lie in front of it.
    layer: usize,
}

impl Leaf {
    fn rect(&self, stone: Stone) -> Rect {
        let [broad, long] = stone.size().map(|s| s * self.k * 0.5);
        let half = if self.lies {
            [long, broad]
        } else {
            [broad, long]
        };
        Rect {
            min: [0, 1].map(|i| self.at[i] - half[i]),
            max: [0, 1].map(|i| self.at[i] + half[i]),
        }
    }

    /// The boxes along both long edges of a blind.
    fn boxes(&self) -> [Rect; 2] {
        let r = self.rect(Stone::Blind);
        let across = usize::from(!self.lies);
        let wide = sheet::BOX_WIDE * self.k;
        let (mut low, mut high) = (r, r);
        low.max[across] = r.min[across] + wide;
        high.min[across] = r.max[across] - wide;
        [low, high]
    }

    /// Axis across its dark edge, and whether that is on the high side.
    fn dark(&self) -> (usize, bool) {
        (usize::from(self.lies), self.lies != self.flip)
    }

    /// `z` is the face of the front ones, and the others are `step` behind.
    fn piece(&self, stone: Stone, z: f32, step: f32, look: Look) -> Extra {
        let layer = self.layer as f32;
        let up = if look == Look::Down { -1. } else { 1. };
        let z = z - up * step * layer;
        // A hair smaller too, so that their edges do not flicker.
        let k = self.k - STEP * layer / stone.size()[0];
        let at = [self.at[0], self.at[1], z];
        let mut p = sheet::leaf(stone, at, look, self.lies, k);
        if self.flip {
            let middle = world(at);
            for i in 0..2 {
                p.at[i] = 2. * middle[i] - p.at[i];
            }
            p.heading = (p.heading + 180.).rem_euclid(360.);
        }
        p
    }
}

/// Equal leaves over one side of the opening.
type Block = Vec<Leaf>;

/// From where one sees the leaves of a ring.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Seen {
    Above,
    Below,
    /// Only their edges.
    Never,
}

/// The fewest over `need`. Along one axis they may reach as far as `most`.
fn block(stone: Stone, seen: Seen, need: Rect, most: Rect, along: usize) -> Option<Block> {
    let past = |i: usize| {
        if i == along {
            [need.min[i] - most.min[i], most.max[i] - need.max[i]]
        } else {
            [0.; 2]
        }
    };
    let ([a, b], [c, d]) = (past(0), past(1));
    let field = Field {
        along: [need.min[0], need.max[0]],
        up: [need.min[1], need.max[1]],
        past: [a, b, c, d],
    };
    let tiles = match seen {
        Seen::Above => sheet::underfoot(field, stone)?,
        Seen::Below => sheet::leaves(field, stone)?,
        Seen::Never => sheet::cover(field, stone.size(), sheet::LAP, sheet::EDGE)?,
    };
    let leaf = |t: &sheet::Tile| Leaf {
        at: [t.along, t.up],
        lies: t.upright,
        k: t.k,
        flip: false,
        layer: 0,
    };
    Some(tiles.iter().map(leaf).collect())
}

/// The fewest leaves over `area` but for `hole`, in one block at each side of
/// it: street, garden, left, right. Each corner belongs to one of the two
/// blocks which meet there, and the other one reaches under that.
fn ring(stone: Stone, seen: Seen, area: Rect, hole: Rect) -> Option<[Block; 4]> {
    around(area, hole, LAP, |need, along| {
        let all = block(stone, seen, need, area, along)?;
        Some((all.len(), all))
    })
}

/// The same with the block at each side by `lay`, from the part it has to cover
/// and the axis along that side. It returns its price as well.
fn around(
    area: Rect,
    hole: Rect,
    lap: f32,
    lay: impl Fn(Rect, usize) -> Option<(usize, Block)>,
) -> Option<[Block; 4]> {
    let one = |side: usize, corners: usize| {
        let along = side / 2;
        let across = 1 - along;
        let mut need = area;
        if side % 2 == 0 {
            need.max[across] = hole.min[across];
        } else {
            need.min[across] = hole.max[across];
        }
        if corners & 1 == 0 {
            need.min[along] = (hole.min[along] - lap).max(area.min[along]);
        }
        if corners & 2 == 0 {
            need.max[along] = (hole.max[along] + lap).min(area.max[along]);
        }
        lay(need, along)
    };
    let blocks = [0, 1, 2, 3].map(|side| [0, 1, 2, 3].map(|corners| one(side, corners)));
    // A bit for each corner: left and right at the street, then at the garden.
    // Set, it belongs to the street or the garden.
    let ways = (0..16usize).filter_map(|c| {
        let own = |a: usize, b: usize| (c >> a & 1) | (c >> b & 1) << 1;
        let of = [own(0, 1), own(2, 3), own(0, 2) ^ 3, own(1, 3) ^ 3];
        let mut all = [None; 4];
        for side in 0..4 {
            all[side] = Some(blocks[side][of[side]].as_ref()?);
        }
        let all = all.map(Option::unwrap);
        let n: usize = all.iter().map(|g| g.0).sum();
        let all = all.map(|g| &g.1);
        // Leaves of one breadth look better, so of equal ones take those.
        let sizes = all.iter().copied().flatten().map(|l| l.k);
        let (lo, hi) = sizes.fold((f32::INFINITY, 0f32), |(a, b), k| (a.min(k), b.max(k)));
        Some((n, hi / lo, all))
    });
    let best = ways.min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))?;
    Some(best.2.map(Clone::clone))
}

/// Blinds over `need`, the fewest whose boxes stay out of `never` and of all
/// `clear`. A box runs along each of their long edges and hangs a little under
/// the cloth. A piece more for a place of `clear` is worth it, and so are two.
fn hang(
    need: Rect,
    most: Rect,
    along: usize,
    never: Rect,
    clear: &[Rect],
) -> Option<(usize, Block)> {
    const LAP: f32 = sheet::LAP;
    let span = |r: &Rect, i: usize| r.max[i] - r.min[i];
    // The opening reaches the end of the cloth.
    if (0..2).any(|i| span(&need, i) <= 0.) {
        return Some((0, Vec::new()));
    }
    // None of the boxes hangs further out than this.
    let around = |i: usize| [&need, &most][usize::from(i == along)];
    let field = Rect {
        min: [0, 1].map(|i| around(i).min[i]),
        max: [0, 1].map(|i| around(i).max[i]),
    };
    let clear: Vec<_> = clear.iter().filter(|r| patch::meets(**r, field)).collect();
    let [broad, long] = Stone::Blind.size();
    let mut best: Option<((usize, f32), Block)> = None;
    for lies in [true, false] {
        let size = if lies { [long, broad] } else { [broad, long] };
        for n in (1..=6).flat_map(|x| (1..=6).map(move |y| [x, y])) {
            let count = n[0] * n[1];
            if count > 8 || best.as_ref().is_some_and(|b| b.0.0 < count) {
                continue;
            }
            let least = |i: usize| (span(&need, i) + (n[i] - 1) as f32 * LAP) / n[i] as f32;
            let k = (least(0) / size[0]).max(least(1) / size[1]);
            let one = size.map(|s| s * k);
            let whole = |i: usize| n[i] as f32 * one[i] - (n[i] - 1) as f32 * LAP;
            let room = |i: usize| span(if i == along { &most } else { &need }, i);
            if (0..2).any(|i| one[i] > room(i) + 0.0001) {
                continue;
            }
            // Along its side the block may be longer and move a little.
            let short = span(&need, along).max(one[along]);
            let far = whole(along).min(room(along)).max(short);
            if best.as_ref().is_some_and(|b| b.0 <= (count, short)) {
                continue;
            }
            'sizes: for wide in [short, (short + far) * 0.5, far] {
                let ends = [
                    (need.max[along] - wide).max(most.min[along]),
                    need.min[along].min(most.max[along] - wide),
                ];
                for part in [0.5, 0., 0.25, 0.75, 1.] {
                    let from = ends[0] + (ends[1] - ends[0]) * part;
                    let at = |i: usize, j: usize| {
                        let (lo, run) = if i == along {
                            (from, wide)
                        } else {
                            (need.min[i], span(&need, i))
                        };
                        let step = (run - one[i]) / (n[i] - 1).max(1) as f32;
                        let alone = if n[i] == 1 { run * 0.5 } else { one[i] * 0.5 };
                        lo + alone + step * j as f32
                    };
                    let all: Block = (0..count)
                        .map(|c| Leaf {
                            at: [at(0, c % n[0]), at(1, c / n[0])],
                            lies,
                            k,
                            flip: false,
                            layer: 0,
                        })
                        .collect();
                    let boxes: Vec<Rect> = all.iter().flat_map(Leaf::boxes).collect();
                    let cut = |r: &Rect| boxes.iter().any(|b| patch::meets(*b, *r));
                    if cut(&never) {
                        continue;
                    }
                    let price = count + 3 * clear.iter().filter(|r| cut(r)).count();
                    let rank = (price, wide);
                    if best
                        .as_ref()
                        .is_none_or(|b| rank.0 < b.0.0 || rank.0 == b.0.0 && rank.1 < b.0.1)
                    {
                        best = Some((rank, all));
                        // Nothing after it can be better.
                        if rank == (count, short) {
                            break 'sizes;
                        }
                    }
                }
            }
        }
    }
    best.map(|b| (b.0.0, b.1))
}

/// All in one plane but where two overlap. Of all ways to put them over each
/// other, the first which hides the dark edges, or else most of them.
fn layered(stone: Stone, area: Rect, blocks: &[Block; 4]) -> Vec<Leaf> {
    let dark = stone.strip() > 0.;
    let mut best: Option<((i32, usize), Vec<Leaf>)> = None;
    let orders = (0..256usize).map(|n| [n & 3, n >> 2 & 3, n >> 4 & 3, n >> 6]);
    let orders = orders.filter(|o| (0..4).all(|i| o.contains(&i)));
    'all: for order in orders {
        for flips in 0..if dark { 16 } else { 1 } {
            let mut out: Vec<Leaf> = Vec::new();
            for side in order {
                let flip = flips >> side & 1 > 0;
                let mut block = blocks[side].clone();
                for l in &mut block {
                    l.flip = flip;
                }
                // Each leaf lies over the dark edge of the one behind it.
                block.sort_by(|a, b| {
                    let (i, high) = a.dark();
                    let by = a.at[i].total_cmp(&b.at[i]);
                    let by = if high { by.reverse() } else { by };
                    by.then(a.at[1 - i].total_cmp(&b.at[1 - i]))
                });
                for mut leaf in block {
                    let r = leaf.rect(stone);
                    let over = out.iter().filter(|l| patch::meets(l.rect(stone), r));
                    leaf.layer = over.map(|l| l.layer + 1).max().unwrap_or(0);
                    out.push(leaf);
                }
            }
            let shows = shown(stone, area, &out);
            let last = out.iter().map(|l| l.layer).max().unwrap_or(0);
            let rank = ((shows * 100.) as i32, last);
            if best.as_ref().is_none_or(|b| rank < b.0) {
                best = Some((rank, out));
                if shows == 0. && last < 3 {
                    break 'all;
                }
            }
        }
    }
    best.map(|b| b.1).unwrap_or_default()
}

/// How many metres of the dark edges show, but for those along the outside.
fn shown(stone: Stone, area: Rect, leaves: &[Leaf]) -> f32 {
    if stone.strip() == 0. {
        return 0.;
    }
    let one = |l: &Leaf| {
        let (i, high) = l.dark();
        let mut strip = l.rect(stone);
        let wide = stone.strip() * l.k;
        let off = if high {
            strip.min[i] = strip.max[i] - wide;
            area.max[i] - strip.max[i]
        } else {
            strip.max[i] = strip.min[i] + wide;
            strip.min[i] - area.min[i]
        };
        if off < 0.03 {
            return 0.;
        }
        let front = leaves.iter().filter(|f| f.layer < l.layer);
        let rest = front.fold(vec![strip], |rest, f| patch::without(&rest, f.rect(stone)));
        rest.iter().map(|r| r.max[1 - i] - r.min[1 - i]).sum()
    };
    leaves.iter().map(one).sum()
}

/// So many equal strips, which lie flat along one side of a floor and show
/// their edge outside. Where the white sheet is too broad beside the hole, they
/// are narrow leaves.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Course {
    stone: Stone,
    k: f32,
    /// In a line along the side, side by side towards the hole, and over each
    /// other.
    row: usize,
    broad: usize,
    layers: usize,
}

impl Course {
    fn count(&self) -> usize {
        self.row * self.broad * self.layers
    }

    fn long(&self) -> f32 {
        self.stone.size()[1] * self.k
    }

    fn wide(&self) -> f32 {
        self.stone.size()[0] * self.k
    }

    /// How far it reaches from its side towards a hole which is `room` away.
    fn closes(&self, room: f32) -> f32 {
        (self.broad as f32 * (self.wide() - HIDDEN_LAP)).min(room)
    }

    /// All which close `need` of a side as long as `whole`.
    fn all([need, whole]: [f32; 2], room: f32, gap: &Gap) -> Vec<Self> {
        let mut out = Vec::new();
        for (stone, row) in [Stone::Plaster, SLIM]
            .into_iter()
            .flat_map(|s| (1..=4).map(move |row| (s, row)))
        {
            let (size, deep) = (stone.size(), stone.deep());
            let laps = HIDDEN_LAP * (row - 1) as f32;
            let least = (need + laps) / (row as f32 * size[1]);
            // Larger ones are thicker and may need no other layer.
            for m in 1..=4 {
                let thick = gap.high() / (m as f32 * deep);
                let k = least.max(thick + 0.001);
                let fits = k <= sheet::EDGE
                    && size[1] * k <= whole + 0.001
                    && size[0] * k <= room
                    && deep * k <= gap.tall();
                if !fits {
                    continue;
                }
                let layers = (gap.high() / (deep * k)).ceil() as usize;
                let one = Self {
                    stone,
                    k,
                    row,
                    broad: 1,
                    layers,
                };
                let most = few(room, one.wide()).min(3);
                out.extend((1..=most).map(|broad| Self { broad, ..one }));
            }
        }
        out
    }
}

/// What the strips in an edge close, by heights over the deck.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Gap {
    /// Open between the ceiling and the sheet.
    between: Range,
    /// So far it may reach into both.
    most: Range,
}

impl Gap {
    /// How much a pile of strips has to close, of which every other one along
    /// the side lies a step higher. They leave no joint: somebody outside
    /// would look through it at the back of the lining.
    fn high(&self) -> f32 {
        self.between[1] - self.between[0] + STEP
    }

    fn tall(&self) -> f32 {
        self.most[1] - self.most[0]
    }
}

/// Each by its side. Larger leaves are thicker and leave less open.
type Gaps = [[Gap; 2]; 2];

/// What closes the edge of a floor outside. The same everywhere along a side: a
/// course, or narrow leaves on end if there is none.
#[derive(Clone, PartialEq, Debug)]
struct Edge {
    area: Rect,
    hole: Rect,
    /// At the first two sides and at the other two.
    gaps: Gaps,
    /// Axis along the first two sides, which run from corner to corner.
    along: usize,
    sides: [Option<Course>; 2],
    /// The other two, between those.
    ends: [Option<Course>; 2],
}

/// One side of an edge.
#[derive(Clone, Copy)]
struct Side {
    /// It runs along this one, at the low or the high end of the other.
    axis: usize,
    side: usize,
    range: Range,
    /// How far its strips stand back.
    back: f32,
    gap: Gap,
}

/// The fewest pieces `long` which close a part of an edge.
fn few(part: f32, long: f32) -> usize {
    if part < 0.002 {
        return 0;
    }
    let n = (part - HIDDEN_LAP) / (long - HIDDEN_LAP);
    n.ceil().max(1.) as usize
}

impl Edge {
    /// The fewest pieces around `area`, for the gaps with the first two sides
    /// along either axis.
    fn fit(area: Rect, hole: Rect, gaps: [Gaps; 2]) -> Self {
        let mut edge = Self {
            area,
            hole,
            gaps: gaps[0],
            along: 0,
            sides: [None; 2],
            ends: [None; 2],
        };
        let mut best = (edge.count(), edge.clone());
        for along in [0, 1] {
            (edge.along, edge.gaps) = (along, gaps[along]);
            let (size, rooms) = (edge.size(along), edge.room(1 - along));
            // For each breadth it closes, only the one with the fewest.
            let lists = [0, 1].map(|side| {
                let room = rooms[side];
                let mut all = Course::all([size; 2], room, &edge.gaps[0][side]);
                all.sort_by(|a, b| {
                    let by = a.count().cmp(&b.count());
                    by.then(b.closes(room).total_cmp(&a.closes(room)))
                });
                let mut kept: Vec<Option<Course>> = vec![None];
                let mut far = 0.;
                for c in all {
                    if c.closes(room) > far {
                        far = c.closes(room);
                        kept.push(Some(c));
                    }
                }
                kept
            });
            for &low in &lists[0] {
                for &high in &lists[1] {
                    edge.sides = [low, high];
                    let sides = [low, high].into_iter().flatten();
                    if sides.map(|c| c.count()).sum::<usize>() + 2 >= best.0 {
                        continue;
                    }
                    let [a, b] = edge.left();
                    let whole = edge.size(1 - along);
                    let rooms = edge.room(along);
                    edge.ends = [0, 1].map(|side| {
                        let gap = &edge.gaps[1][side];
                        let all = Course::all([b - a, whole], rooms[side], gap);
                        let one = all.into_iter().min_by_key(Course::count);
                        one.filter(|c| c.count() < few(b - a, edge.upright(gap)))
                    });
                    let n = edge.count();
                    if n < best.0 {
                        best = (n, edge.clone());
                    }
                }
            }
        }
        best.1
    }

    fn size(&self, axis: usize) -> f32 {
        self.area.max[axis] - self.area.min[axis]
    }

    /// From both sides to the hole.
    fn room(&self, axis: usize) -> Range {
        [
            self.hole.min[axis] - self.area.min[axis],
            self.area.max[axis] - self.hole.max[axis],
        ]
    }

    /// What the first two sides leave open of the others.
    fn left(&self) -> Range {
        let axis = 1 - self.along;
        let room = self.room(axis);
        let [a, b] = [0, 1].map(|i| self.sides[i].map_or(0., |c| c.closes(room[i])));
        [self.area.min[axis] + a, self.area.max[axis] - b]
    }

    /// Scale of a leaf on end, and how long it is.
    fn scale(&self, gap: &Gap) -> f32 {
        let [narrow, long] = SLIM.size();
        let least = self.size(0).min(self.size(1));
        (gap.tall() / narrow).min(least / long)
    }

    fn upright(&self, gap: &Gap) -> f32 {
        SLIM.size()[1] * self.scale(gap)
    }

    /// Its four sides, and what closes each.
    fn parts(&self) -> [(Side, Option<Course>); 4] {
        let along = self.along;
        let whole = [self.area.min[along], self.area.max[along]];
        let side = |n: usize, side: usize| Side {
            axis: [along, 1 - along][n],
            side,
            range: if n == 0 { whole } else { self.left() },
            // Never level with the edges of the others.
            back: 0.004 * n as f32,
            gap: self.gaps[n][side],
        };
        [
            (side(0, 0), self.sides[0]),
            (side(0, 1), self.sides[1]),
            (side(1, 0), self.ends[0]),
            (side(1, 1), self.ends[1]),
        ]
    }

    fn count(&self) -> usize {
        let part = |(s, c): (Side, Option<Course>)| match c {
            Some(c) => c.count(),
            None => few(s.range[1] - s.range[0], self.upright(&s.gap)),
        };
        self.parts().map(part).into_iter().sum()
    }

    fn pieces(&self, top: f32) -> Vec<Extra> {
        let mut out = Vec::new();
        for (side, course) in self.parts() {
            match course {
                Some(c) => self.lie(&c, &side, top, &mut out),
                None => self.stand(&side, top, &mut out),
            }
        }
        out
    }

    /// From where to where a row of `n` pieces runs, by their middles.
    fn row(&self, axis: usize, [a, b]: Range, long: f32, n: usize) -> impl Fn(usize) -> f32 {
        let whole = (b - a).max(long);
        let from = ((a + b - whole) * 0.5)
            .min(self.area.max[axis] - whole)
            .max(self.area.min[axis]);
        let step = (whole - long) / (n - 1).max(1) as f32;
        move |i| from + long * 0.5 + step * i as f32
    }

    /// The middle of a piece whose outer edge is `off` inside of a side.
    fn off(&self, &Side { axis, side, .. }: &Side, off: f32, along: f32) -> [f32; 2] {
        let mut at = [along; 2];
        at[1 - axis] = if side == 0 {
            self.area.min[1 - axis] + off
        } else {
            self.area.max[1 - axis] - off
        };
        at
    }

    /// Narrow leaves on end at one side.
    fn stand(&self, s: &Side, top: f32, out: &mut Vec<Extra>) {
        let long = self.upright(&s.gap);
        let n = few(s.range[1] - s.range[0], long);
        let row = self.row(s.axis, s.range, long, n);
        let yaw = [[270., 90.], [180., 0.]][s.axis][s.side];
        let z = top + (s.gap.most[0] + s.gap.most[1]) * 0.5;
        for i in 0..n {
            let [x, y] = self.off(s, s.back + 0.002 * (1 + i % 2) as f32, row(i));
            let look = Look::Side(yaw);
            let k = self.scale(&s.gap);
            out.push(sheet::leaf(SLIM, [x, y, z], look, true, k));
        }
    }

    /// A course at one side.
    fn lie(&self, c: &Course, s: &Side, top: f32, out: &mut Vec<Extra>) {
        if c.layers == 0 {
            // The ceiling and the sheet meet already.
            return;
        }
        let deep = c.stone.deep() * c.k;
        // What a pile is too high goes into the others, or a little into both
        // the ceiling and the sheet if it is only one strip.
        let over = deep - s.gap.high();
        let low = s.gap.between[0] - STEP;
        let (from, by) = if c.layers == 1 {
            let [least, most] = s.gap.most;
            ((low - over * 0.5).min(most - deep).max(least), 0.)
        } else {
            (low, -over / (c.layers - 1) as f32)
        };
        let room = self.room(1 - s.axis)[s.side];
        let row = self.row(s.axis, s.range, c.long(), c.row);
        for b in 0..c.broad {
            let step = b as f32 * (c.wide() - HIDDEN_LAP);
            let off = s.back + c.wide() * 0.5 + step.min(room - c.wide());
            for i in 0..c.row {
                for layer in 0..c.layers {
                    let leaf = Leaf {
                        at: self.off(s, off, row(i)),
                        lies: s.axis == 0,
                        // Edges over each other must not flicker.
                        k: c.k * (1. - 0.0005 * layer as f32),
                        flip: false,
                        layer: (i + b) % 2,
                    };
                    let z = top + from + by * layer as f32;
                    out.push(leaf.piece(c.stone, z, STEP, Look::Down));
                }
            }
        }
    }
}

/// What closes one floor around a flight.
struct Work<'a> {
    shaft: Shaft,
    cut: Cut,
    top: f32,
    floor: &'a Floor,
}

/// The finish of a floor around its opening.
struct Laid {
    stone: [Block; 4],
    /// What carries a player under that, if the stone does not.
    sheet: Option<(Stone, Rect, [Block; 4])>,
    boards: [Block; 4],
    cloth: Option<[Block; 4]>,
    edge: Edge,
    /// Narrow leaves in a row at each side of the opening, and at its ends.
    row: usize,
    ends: usize,
}

impl Work<'_> {
    fn seen(&self, r: Rect) -> Area {
        let [a, b] = [r.min, r.max].map(|p| self.shaft.seen(p));
        [0, 1].map(|i| [a[i].min(b[i]), a[i].max(b[i])])
    }

    /// From the face of the boards or the cloth to that of the lowest leaf over the lining,
    /// `sunk` under the face of the stone. A hair less, so that nothing shows
    /// where the lining runs on inside the floor.
    fn whole(&self, sunk: f32) -> Range {
        let f = self.floor;
        let low = f.cloth.map_or(f.under, |c| c.0);
        [low + 0.001, FACE - sunk - 0.001]
    }

    /// The hole in the leaves, which end `into` the lining at its sides.
    fn hole(&self, into: f32) -> Rect {
        let side = self.cut.side() + into;
        self.shaft
            .rect([-side, side], [self.cut.lip, self.cut.end()])
    }

    /// None also if it takes `most` pieces or more.
    fn lay(&self, most: usize) -> Option<Laid> {
        let f = self.floor;
        let hole = self.hole(INTO);
        let stone = ring(f.stone, Seen::Above, f.area, hole)?;
        let boards = ring(f.ceiling, Seen::Below, f.over, hole)?;
        let sheet = match f.sheet {
            Some((of, area)) => Some((of, area, ring(of, Seen::Never, area, self.hole(OVER))?)),
            None => None,
        };
        let cloth = match f.cloth {
            Some((_, area)) => {
                // Over the highest step which goes on under the ceiling, a box
                // would hang into the way of a head.
                let end = self.cut.end();
                let never = self.shaft.rect([-HEAD, HEAD], [end - 0.1, end + 0.3]);
                Some(around(area, hole, sheet::LAP, |need, along| {
                    hang(need, area, along, never, &f.clear)
                })?)
            }
            None => None,
        };
        // The edge takes four at the least, and so does the lining.
        let count = |all: &[Block; 4]| all.iter().map(Vec::len).sum::<usize>();
        let under = sheet.as_ref().map_or(0, |s| count(&s.2)) + cloth.as_ref().map_or(0, count);
        if count(&stone) + under + count(&boards) + 8 >= most {
            return None;
        }
        // What carries begins right under the lowest leaf of the stone.
        let (face, upper) = match &sheet {
            Some((of, area, blocks)) => (FACE - PROUD, (*of, *area, blocks)),
            None => (FACE, (f.stone, f.area, &stone)),
        };
        let lower = (f.ceiling, f.over, &boards);
        let gaps = [0, 1].map(|along| {
            [0, 1].map(|n| {
                [0, 1].map(|side| {
                    let thin = |leaves| thinnest(leaves, hole, along, n == 0, side);
                    Gap {
                        between: [f.under + thin(lower), face - thin(upper)],
                        most: [f.under + 0.012, face - 2. * DEEP - 0.002],
                    }
                })
            })
        });
        let edge = Edge::fit(f.band, grown(hole, 0.04), gaps);
        // As short as they get.
        let [low, high] = self.whole(2. * DEEP + PROUD);
        let [wide, long] = slim(self.floor.stone).size();
        let long = long / wide * (high - low);
        let row = ((self.cut.end() - self.cut.lip - 0.03) / long).ceil();
        Some(Laid {
            stone,
            sheet,
            boards,
            cloth,
            edge,
            row: row.max(1.) as usize,
            ends: if self.cut.hidden { 1 } else { 2 },
        })
    }

    /// Narrow leaves on end around the opening, before the edges of stone and
    /// boards.
    fn lining(&self, row: usize, sunk: f32) -> Vec<Extra> {
        let stone = slim(self.floor.stone);
        let [wide, long] = stone.size();
        let turn = f32::from(self.shaft.turn);
        let (a, b) = (self.cut.lip, self.cut.end());
        let [low, high] = self.whole(sunk);
        let mut out = Vec::new();
        let mut put = |[u, v]: [f32; 2], yaw: f32, k: f32| {
            let [x, y] = self.shaft.point(u, v);
            let look = Look::Side((yaw + turn).rem_euclid(360.));
            let at = [x, y, self.top + (low + high) * 0.5];
            out.push(sheet::leaf(stone, at, look, true, k));
        };
        let k = (high - low) / wide;
        let long = long * k;
        // It looks at the flight.
        for (side, yaw) in [(-1., 0.), (1., 180.)] {
            for i in 0..row {
                let whole = (b - a).max(long);
                let step = (whole - long) / (row - 1).max(1) as f32;
                let v = (a + b - whole + long) * 0.5 + step * i as f32;
                let u = side * (self.cut.side() + 0.001 * (i % 2) as f32);
                put([u, v], yaw, k);
            }
        }
        if !self.cut.hidden {
            put([0., a + BEFORE], 90., k);
        }
        put([0., b - BEFORE], 270., k);
        out
    }

    /// All of it as pieces.
    fn finish(&self, laid: &Laid) -> Vec<Extra> {
        let f = self.floor;
        let last = |all: &[Leaf]| all.iter().map(|l| l.layer).max().unwrap_or(0) as f32;
        let up = layered(f.stone, f.area, &laid.stone);
        let mut sunk = STEP * last(&up);
        // Uneven stone lies lower, as the shell lays it.
        let face = self.top + FACE;
        let stone = up.iter().map(|l| Extra {
            collision: laid.sheet.is_none(),
            ..l.piece(f.stone, face - f.stone.rise()[0] * l.k, STEP, Look::Up)
        });
        let mut out: Vec<_> = stone.collect();
        if let Some((of, area, blocks)) = &laid.sheet {
            let under = layered(*of, *area, blocks);
            sunk += PROUD;
            out.extend(under.iter().map(|l| Extra {
                collision: true,
                ..l.piece(*of, face - sunk, UNSEEN, Look::Up)
            }));
            sunk += UNSEEN * last(&under);
        }
        let boards = layered(f.ceiling, f.over, &laid.boards);
        let face = self.top + f.under;
        let boards = boards.iter();
        out.extend(boards.map(|l| l.piece(f.ceiling, face, STEP, Look::Down)));
        if let (Some((low, area)), Some(blocks)) = (f.cloth, &laid.cloth) {
            // The front ones hang the lowest, as those of the shell.
            let all = layered(Stone::Blind, area, blocks);
            out.extend(all.iter().map(|l| {
                let z = self.top + low + sheet::BOX[1] * l.k;
                l.piece(Stone::Blind, z, -STEP, Look::Up)
            }));
        }
        out.extend(self.lining(laid.row, sunk));
        out.extend(laid.edge.pieces(self.top));
        out
    }
}

/// How thick the leaves of a ring are at the least where they end at one side
/// of its outline. The sides along `along` come `first` and go on around both
/// corners, as far as the hole.
fn thinnest(
    (stone, area, blocks): (Stone, Rect, &[Block; 4]),
    hole: Rect,
    along: usize,
    first: bool,
    side: usize,
) -> f32 {
    let at_end = |l: &&Leaf| {
        let r = l.rect(stone);
        let ends = |i: usize| [r.min[i] < area.min[i] + 0.1, r.max[i] > area.max[i] - 0.1];
        if !first {
            return ends(along)[side];
        }
        let across = 1 - along;
        let beside = [
            r.min[across] < hole.min[across],
            r.max[across] > hole.max[across],
        ];
        ends(across)[side] || beside[side] && ends(along).contains(&true)
    };
    let leaves = blocks.iter().flatten().filter(at_end);
    leaves.map(|l| l.k).fold(f32::INFINITY, f32::min) * stone.deep()
}

impl Laid {
    fn count(&self) -> usize {
        let sheet = self.sheet.iter().flat_map(|s| &s.2);
        let cloth = self.cloth.iter().flatten();
        let leaves = self.stone.iter().chain(sheet).chain(&self.boards);
        let leaves = leaves.chain(cloth);
        leaves.map(Vec::len).sum::<usize>() + self.edge.count() + 2 * self.row + self.ends
    }
}

fn grown(r: Rect, by: f32) -> Rect {
    Rect {
        min: r.min.map(|v| v - by),
        max: r.max.map(|v| v + by),
    }
}

/// The narrow leaf for the edge of a floor and for the risers of its steps.
/// Nobody makes one in grey stone.
pub(super) fn slim(floor: Stone) -> Stone {
    match floor {
        Stone::Pale => Stone::SlimPale,
        _ => Stone::SlimWalnut,
    }
}

/// One floor which can be laid again around an opening.
pub(super) struct Opening<'a> {
    work: Work<'a>,
    laid: Laid,
}

impl Opening<'_> {
    /// How many more pieces the floor has with it.
    pub fn cost(&self) -> i32 {
        self.laid.count() as i32 - self.work.floor.count() as i32
    }

    /// Put it in. Returns the height of its lowest part over the deck.
    pub fn put(self, s: &mut Shell) -> f32 {
        let Floor { decks, leaves, .. } = self.work.floor;
        let laid = self.work.finish(&self.laid);
        s.slabs -= decks.len();
        s.finishes = s.finishes + laid.len() - leaves.len();
        let mut old = [decks.as_slice(), leaves].concat();
        old.sort_unstable();
        for i in old.into_iter().rev() {
            s.pieces.remove(i);
        }
        s.pieces.extend(laid);
        let f = self.work.floor;
        f.cloth.map_or(f.under, |c| c.0.min(f.under))
    }
}

impl Floor {
    fn count(&self) -> usize {
        self.decks.len() + self.leaves.len()
    }

    /// Keep the boxes of the blinds away from these places if it can be done.
    pub fn keeping(self, clear: Vec<Rect>) -> Self {
        Self { clear, ..self }
    }

    /// Lay it again with an opening for `shaft`. It may not take `most` pieces
    /// or more over what it has, if that is known to be too many.
    pub fn open(&self, shaft: Shaft, most: Option<i32>) -> Result<Opening<'_>, String> {
        let fault = |what: &str| format!("floor {}: {what}", self.level + 1);
        let work = Work {
            shaft,
            cut: cut(shaft.make),
            top: self.level as f32 * WALL_HEIGHT,
            floor: self,
        };
        let ([u, v], cut) = (work.seen(self.area), work.cut);
        if u[0] > -cut.half - 0.2
            || u[1] < cut.half + 0.2
            || v[0] > cut.lip - 1.
            || v[1] < cut.far + 0.5
        {
            return Err(fault("the stairs reach the edge of the house"));
        }
        let most = most.map_or(usize::MAX, |m| (m + self.count() as i32).max(0) as usize);
        let laid = work.lay(most).filter(|l| l.count() < most);
        let laid = laid.ok_or_else(|| fault("no stone fits around the stairs"))?;
        Ok(Opening { work, laid })
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::mansionplan::{Design, Plan, Side, edit::Layout, shaft::Prefer};
    use super::super::house::{Choices, resolve, tests::GAME};
    use super::super::interior::Interior;
    use super::super::{choice::Style, site::Site};
    use super::*;

    fn plans(w: u8, h: u8) -> Vec<Plan> {
        let mut l = Layout::blank(w, h, Design::default().garage);
        let ground = l.plan().unwrap();
        l.upstairs = true;
        vec![ground, l.plan().unwrap()]
    }

    /// Every floor of empty houses in all styles, with each flight.
    fn openings(look: impl Fn(&str, &Opening)) {
        for (w, h) in [(16, 12), (20, 14), (28, 18), (30, 20), (34, 16)] {
            let plans = plans(w, h);
            for style in Style::ALL {
                let choices = Choices {
                    flat: true,
                    ..Choices::styled(Some(style), Interior::default())
                };
                let house = resolve(&plans, choices, Site::SURVEY, GAME).unwrap();
                let floor = Floor::find(&house.shell.pieces, 1, plans[1].house).unwrap();
                for make in Make::ALL {
                    for prefer in [Prefer::Left, Prefer::Right] {
                        let shaft = shaft::find(&plans, prefer, make).unwrap()[0];
                        let open = floor.open(shaft, None).unwrap();
                        look(&format!("{w}x{h} {style:?} {make:?} {prefer:?}"), &open);
                    }
                }
            }
        }
    }

    #[test]
    fn stone_and_boards_close_a_floor_up_to_its_opening() {
        openings(|why, open| {
            let f = open.work.floor;
            // The lining hides what the leaves leave open at the hole.
            let hole = open.work.hole(INTO);
            let (of, sheet, carry) = open.laid.sheet.as_ref().unwrap();
            let (low, cloth) = f.cloth.unwrap();
            let blinds = open.laid.cloth.as_ref().unwrap();
            for (stone, area, blocks, hole) in [
                (f.stone, f.area, &open.laid.stone, hole),
                (*of, *sheet, carry, open.work.hole(OVER)),
                (f.ceiling, f.over, &open.laid.boards, hole),
                (Stone::Blind, cloth, blinds, hole),
            ] {
                let leaves = layered(stone, area, blocks);
                let mut bare = patch::without(&[area], hole);
                for l in &leaves {
                    let r = l.rect(stone);
                    assert!(patch::within(area, r), "{why}: {r:?} in {area:?}");
                    assert!(!patch::meets(r, hole), "{why}: {r:?} in {hole:?}");
                    // Neither may one leaf go through another, nor may a foot
                    // feel that one lies behind another.
                    let behind = l.layer as f32 * STEP;
                    assert!(behind < stone.deep() * l.k && behind < 0.02, "{why}: {l:?}");
                    // Cloth stays under the plaster.
                    let hangs = stone != Stone::Blind || low + behind < f.under - 0.001;
                    assert!(hangs, "{why}: {l:?} {low} {}", f.under);
                    let most = if stone == *of && area == *sheet {
                        sheet::EDGE
                    } else {
                        stone.most()
                    };
                    assert!(l.k <= most, "{why}: {l:?}");
                    bare = patch::without(&bare, r);
                }
                assert!(bare.is_empty(), "{why}: {stone:?} leaves {bare:?}");
                let dark = shown(stone, area, &leaves);
                assert!(dark < 0.01, "{why}: {dark} m of dark edge");
                for (i, a) in leaves.iter().enumerate() {
                    for b in &leaves[..i] {
                        let apart = a.layer != b.layer;
                        assert!(apart || !patch::meets(a.rect(stone), b.rect(stone)));
                    }
                }
            }
            let new = open.work.finish(&open.laid);
            assert_eq!(new.len(), open.laid.count(), "{why}");
            // All of the white sheet carries a player and nothing else does.
            // It lies under all of the stone, as little as anywhere else.
            let solid: Vec<_> = new.iter().filter(|p| p.collision).collect();
            assert_eq!(solid.len(), carry.iter().flatten().count());
            let faces = |p: &&Extra| facade::bounds(p).unwrap().1[1][2] - open.work.top;
            let stone = new.iter().filter(|p| p.model == mm3(f.stone.model()));
            let stone = stone.map(|p| sheet::drawn(p).unwrap()[0] - open.work.top);
            let stone = stone.fold(f32::INFINITY, f32::min);
            for p in solid {
                assert_eq!(p.model, mm3(of.model()));
                let z = faces(&p);
                assert!(z <= stone - PROUD + 0.0005, "{why}: {z} under {stone}");
                assert!(FACE - z < 0.0131, "{why}: {z}");
            }
        });
    }

    #[test]
    fn pale_strips_close_the_edge_of_a_floor_all_the_way_around() {
        openings(|why, open| {
            let edge = &open.laid.edge;
            assert_eq!(edge.pieces(0.).len(), edge.count(), "{why}");
            let boxes: Vec<_> = edge
                .pieces(0.)
                .iter()
                .map(|p| facade::bounds(p).unwrap().1)
                .collect();
            let area = edge.area;
            let [least, most] = edge.gaps[0][0].most;
            for [a, b] in &boxes {
                assert!(patch::within(area, flat([*a, *b])), "{why}: {a:?} {b:?}");
                assert!(
                    !patch::meets(flat([*a, *b]), edge.hole),
                    "{why}: {a:?} {b:?}"
                );
                assert!(
                    a[2] > least - 0.002 && b[2] < most + 0.002,
                    "{why}: {a:?} {b:?}"
                );
            }
            // From outside nothing is open between the ceiling and the stone.
            let (floor, top) = (open.work.floor, open.work.top);
            let all = open.work.finish(&open.laid);
            let all: Vec<_> = all.iter().map(|p| facade::bounds(p).unwrap().1).collect();
            for along in [0, 1] {
                for side in [area.min, area.max].map(|p| p[1 - along]) {
                    let long = area.max[along] - area.min[along];
                    for i in 0..=(long * 5.) as usize {
                        // The layers step back by up to 1 cm at a corner.
                        let at =
                            area.min[along] + 0.02 + (long - 0.04) * i as f32 / (long * 5.).floor();
                        let near = all.iter().filter(|[a, b]| {
                            let off = (a[1 - along] - side).abs().min((b[1 - along] - side).abs());
                            a[along] <= at && at <= b[along] && off < 0.05
                        });
                        let mut spans: Vec<_> =
                            near.map(|[a, b]| [a[2] - top, b[2] - top]).collect();
                        spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
                        // The rear leaves of the ceiling lie a little higher.
                        let mut top = floor.under + DEEP;
                        for s in spans.into_iter().chain([[FACE - PROUD - 2. * DEEP; 2]]) {
                            let joint = s[0] - top;
                            assert!(joint < 0.0005, "{why}: {joint} open at {at} of {along}");
                            top = top.max(s[1]);
                        }
                    }
                }
            }
        });
    }

    /// It is worth more to close an edge with a few broad leaves lying flat
    /// than with a row of narrow ones on end, and never costs more.
    #[test]
    fn an_edge_takes_the_fewest_pieces_it_can() {
        openings(|why, open| {
            let e = &open.laid.edge;
            let plain = Edge {
                sides: [None; 2],
                ends: [None; 2],
                ..e.clone()
            };
            assert!(e.count() <= plain.count(), "{why}");
            // At most one strip along each of four sides, in four layers.
            assert!((4..=16).contains(&e.count()), "{why}: {}", e.count());
        });
    }
}
