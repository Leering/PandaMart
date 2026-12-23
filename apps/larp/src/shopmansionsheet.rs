//! Large single pieces for the outside of a house. Every script object costs
//! one entry of the game's table whatever its size, so a wall takes the
//! fewest pieces which cover it. The builders name a pose outright here.
use super::super::Role;
use super::super::mansionplan::Rect;
use super::{Extra, ORIGIN, facade, finish, floor, jamb, luxe, mm3, site, tread, world};

/// The broader leaf on the floors of rooms. It has one finished face.
pub(super) const BROAD: [f32; 2] = [1.51709, 2.95019];
const BROAD_FACE: f32 = 0.021484;
/// An open line runs this far from the edge without the lip of a broad leaf.
/// What lies behind it shows there.
const LINE: f32 = 0.416;
/// Loaded box of the plain partition, nominal bounds in HomeScout
/// 20261219-211546-658. Its scaled collision was hit at 2.08 in 143520.
const PANEL: [[f32; 3]; 2] = [[-3., -0.10999, -0.0059], [3., 0.105957, 3.59424]];
pub(super) const PANEL_DEEP: f32 = PANEL[1][1] - PANEL[0][1];

/// A sheet of glass which stops the player.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Pane {
    /// The glass of the penthouse, clean in front of the sky.
    Penthouse,
    /// The same glass in a narrow sheet, as clean (HomeScout
    /// 20261222-044356-746).
    Narrow,
    /// Nearly square. Its dirt shows in front of a bright sky (HomeScout
    /// 20261222-030829-098).
    Clear,
    /// Longer, for the openings which the other does not fit.
    Long,
}

pub(super) const PENTHOUSE: &str = "glass_frag_bk04_apt_3m_3m3";
pub(super) const NARROW: &str = "glass_frag_bk04_apt_1m2_2m95";
pub(super) const CLEAR: &str = "nb_08_cpark_glass";

impl Pane {
    /// The cleaner ones first.
    pub const ALL: [Self; 4] = [Self::Penthouse, Self::Narrow, Self::Clear, Self::Long];

    pub fn model(self) -> &'static str {
        match self {
            Self::Penthouse => PENTHOUSE,
            Self::Narrow => NARROW,
            Self::Clear => CLEAR,
            Self::Long => luxe::GLASS,
        }
    }

    pub fn bounds(self) -> [[f32; 3]; 2] {
        match self {
            Self::Penthouse => [[-1.5, -0.05, -0.001], [1.5, 0.05, 3.3]],
            Self::Narrow => [[-0.6001, -0.05, -0.001], [0.6001, 0.05, 2.9502]],
            Self::Clear => [[-1.9277, -0.0011, -0.0250], [1.9278, 0.0051, 3.3369]],
            Self::Long => [[0., -0.005371, 0.], [2.13672, 0.004883, 1.32129]],
        }
    }

    /// Width and height at natural size.
    pub fn size(self) -> [f32; 2] {
        let [a, b] = self.bounds();
        [b[0] - a[0], b[2] - a[2]]
    }

    /// Half the depth of what stops the player, around the middle of the
    /// sheet. The box of the penthouse glass has its frame in it. Rays hit
    /// that glass 6 mm from the middle in HomeScout 20261222-041906-643, all
    /// from one side. That it is as far on the other side is assumed here and
    /// tried by every survey, and so is the same depth for the narrow sheet,
    /// which nothing has hit yet.
    pub fn solid(self) -> f32 {
        match self {
            Self::Penthouse | Self::Narrow => 0.006,
            Self::Clear | Self::Long => 0.005,
        }
    }

    pub fn of(model: u64) -> Option<Self> {
        Self::ALL.into_iter().find(|p| mm3(p.model()) == model)
    }
}

/// What stops the player of a piece which stands upright along a wall, given
/// the box around it: all of it, but only the sheet of a pane.
pub(super) fn solid(model: u64, [mut lo, mut hi]: [[f32; 3]; 2]) -> [[f32; 3]; 2] {
    if let Some(pane) = Pane::of(model) {
        let n = usize::from(hi[1] - lo[1] < hi[0] - lo[0]);
        let at = (lo[n] + hi[n]) * 0.5;
        (lo[n], hi[n]) = (at - pane.solid(), at + pane.solid());
    }
    [lo, hi]
}

/// The box around a piece, but around a pane of any scale only as deep as
/// around one of a single floor. The rest of it is a frame which does not
/// show.
pub(super) fn slender(model: u64, [mut lo, mut hi]: [[f32; 3]; 2]) -> [[f32; 3]; 2] {
    const DEEP: f32 = 0.07;
    if Pane::of(model).is_some() {
        let n = usize::from(hi[1] - lo[1] < hi[0] - lo[0]);
        let at = (lo[n] + hi[n]) * 0.5;
        (lo[n], hi[n]) = (lo[n].max(at - DEEP), hi[n].min(at + DEEP));
    }
    [lo, hi]
}

/// The door of the entrance, dark wood on both sides, 2.95 m high.
pub(super) const DOOR: &str = "mint_bk04_penthouse_door_01a";
pub(super) const DOOR_BOX: [[f32; 3]; 2] = [[-0.0100, -0.0900, -0.0100], [1.1064, 0.0904, 2.9410]];
/// A plain white post, square and finished all round. Bounds and picture in
/// HomeScout 20261222-015655-269.
/// A long strip of clean blue glass, from the third round of the object search.
pub(super) const BLUE: &str = "glass_frag_ds13_bnk_2m9_0m32";
pub(super) const BLUE_BOX: [[f32; 3]; 2] = [[-1.4502, -0.0050, -0.0010], [1.4502, 0.0050, 0.3711]];
pub(super) const POST: &str = "mint_rt_pillar_low_01a";
pub(super) const POST_BOX: [[f32; 3]; 2] = [[-0.1309, -0.1309, -0.0015], [0.1313, 0.1323, 3.6001]];
pub(super) const POST_WIDE: f32 = POST_BOX[1][0] - POST_BOX[0][0];
pub(super) const POST_HIGH: f32 = POST_BOX[1][2] - POST_BOX[0][2];
const SLAB: [[f32; 3]; 2] = [
    [-0.49707, -0.05806, -0.276367],
    [0.49756, 0.007018, 0.276367],
];
pub(super) const SLAB_HIGH: f32 = SLAB[1][0] - SLAB[0][0];
pub(super) const SLAB_WIDE: f32 = SLAB[1][2] - SLAB[0][2];
pub(super) const SLAB_DEEP: f32 = SLAB[1][1] - SLAB[0][1];

/// Stone and wood in leaves. Marble and walnut are finished on both faces
/// and on every edge (scout pictures 20261222-015655-269 and, from behind,
/// 021256-711).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Stone {
    /// Grey stone. Its back is not drawn at all: a single leaf between two
    /// rooms was a hole from one of them (HomeScout 20261222-031305-329).
    Grey,
    /// Cream marble.
    Pale,
    /// The same marble in narrower leaves, by their width in centimetres.
    Pale106,
    Pale97,
    Pale84,
    /// Dark walnut boards along the leaf.
    Walnut,
    /// Half a metre wide, for the ends of walls.
    SlimPale,
    SlimWalnut,
    /// A plain pale sheet. The upper face is the pale one and the other dark
    /// grey, both seen from below in 20261222-044356-746. Polished stone
    /// overhead mirrored the trees green (HomeScout 20261222-030406-043),
    /// boards had wide black grooves at this size (041906-643), and the edge
    /// of a cloth looked like a rug (061418-259).
    Plaster,
    /// A plain roller blind with a rail along both long edges. Only a survey
    /// hangs it, to compare it with the plaster. Its long side is X, and both
    /// faces were seen from below in 044356-746.
    Blind,
    /// Brown boards of a thick gate. Its long side is X. Only the front was
    /// seen.
    Timber,
}

pub(super) const GREY: &str = "prop_am_bk04_stonepanel_08a_1_186x3m";
pub(super) const PALE: &str = "prop_am_bk04_marble_03a_1m186x3";
const PALE_106: &str = "prop_am_bk04_marble_07a_1m064x3";
const PALE_97: &str = "prop_am_bk04_marble_08a_0m972x3m01";
const PALE_84: &str = "prop_am_bk04_marble_02a_0m839x3";
pub(super) const WALNUT: &str = "prop_am_bk04_wood_01a";
pub(super) const SLIM_PALE: &str = "prop_am_bk04_marble_10a_0m5x3m03";
pub(super) const SLIM_WALNUT: &str = "prop_am_bk04_wood_04a";
pub(super) const PLASTER: &str = "prop_am_drywall_sheet_01a";
/// How far the boxes of a blind reach past its cloth at natural size, on its
/// back and on its front, by eye in HomeScout 20261222-081148-215.
pub(super) const BOX: [f32; 2] = [0.022, 0.048];
/// The breadth of a box along each long edge, by eye as well.
pub(super) const BOX_WIDE: f32 = 0.06;
pub(super) const BLIND: &str = "prop_am_blinds_roller_01a";
pub(super) const TIMBER: &str = "prop_am_gate_res_57a";

/// What white stone sends back of the light of a lamp, see `Stone::share`. It
/// is 1.6 times as much as travertine: 1.76 in the garden and 1.50 and 1.39 on
/// the left side of one house in the same daylight (HomeScout
/// 20261222-030406-043).
pub(super) const WHITE_SHARE: f32 = 0.128;

impl Stone {
    /// The brightness shown, from 0 to 1 and linear, for 1000 of the light on
    /// it, which is the power of a lamp over the square of its distance. A leaf
    /// which was not measured counts as white.
    pub fn share(self) -> f32 {
        match self {
            // Fitted to the kitchen and the bathroom, 0.05 to 0.10 (HomeScout
            // 20261222-201748-253 and 20261222-202246-616).
            Self::Pale | Self::Pale106 | Self::Pale97 | Self::Pale84 | Self::SlimPale => 0.080,
            // The bar in this stone against the one in travertine, in the same
            // two runs: 0.43 to 0.52 on the floor, 0.38 to 0.42 on the wall.
            Self::Grey => 0.036,
            _ => WHITE_SHARE,
        }
    }

    pub const ALL: [Self; 11] = [
        Self::Grey,
        Self::Pale,
        Self::Pale106,
        Self::Pale97,
        Self::Pale84,
        Self::Walnut,
        Self::SlimPale,
        Self::SlimWalnut,
        Self::Plaster,
        Self::Blind,
        Self::Timber,
    ];

    pub fn model(self) -> &'static str {
        match self {
            Self::Grey => GREY,
            Self::Pale => PALE,
            Self::Pale106 => PALE_106,
            Self::Pale97 => PALE_97,
            Self::Pale84 => PALE_84,
            Self::Walnut => WALNUT,
            Self::SlimPale => SLIM_PALE,
            Self::SlimWalnut => SLIM_WALNUT,
            Self::Plaster => PLASTER,
            Self::Blind => BLIND,
            Self::Timber => TIMBER,
        }
    }

    /// The corners of a leaf in its own frame.
    pub fn bounds(self) -> [[f32; 3]; 2] {
        match self {
            Self::Grey => [[-0.0010, -0.6953, -1.7378], [0.0161, 0.4897, 1.2124]],
            Self::Pale => [[-0.0015, 0., 0.], [0.0156, 1.1855, 2.9497]],
            Self::Pale106 => [[0., 0., 0.], [0.0200, 1.0640, 2.9502]],
            Self::Pale97 => [[0., 0., 0.], [0.0200, 0.9717, 2.9502]],
            Self::Pale84 => [[0., 0., 0.], [0.0239, 0.8389, 2.9502]],
            Self::Walnut => [[-1.25, -0.0063, 0.], [0., 0.0200, 2.9502]],
            Self::SlimPale => [[-0.0005, 0., 0.], [0.0200, 0.5029, 2.9502]],
            Self::SlimWalnut => [[-0.5029, -0.0063, 0.], [0., 0.0200, 2.9502]],
            Self::Plaster => [[-0.6108, -1.2202, 0.], [0.6108, 1.2202, 0.0181]],
            Self::Blind => [[-2.6807, -0.0698, -2.6025], [2.6816, 0., 0.]],
            Self::Timber => [[-5.5591, -0.1167, -0.0100], [0.0100, 0.0232, 1.5906]],
        }
    }

    /// The faces of wood look along their Y, those of stone along X and that
    /// of plaster along Z.
    pub fn across(self) -> usize {
        match self {
            Self::Walnut | Self::SlimWalnut | Self::Timber | Self::Blind => 1,
            Self::Plaster => 2,
            _ => 0,
        }
    }

    /// The way the front of a leaf looks in the model's own frame.
    pub fn normal(self) -> [f32; 3] {
        [[1., 0., 0.], [0., -1., 0.], [0., 0., 1.]][self.across()]
    }

    /// How far a leaf underfoot is drawn over the face of its box for each
    /// unit of its scale: everywhere, in the middle, and what clears all of
    /// it. Both grey stones are uneven. At a scale of 9.8 to 11.8 the broad
    /// one covered all of a rug 26 mm over its face and came through boards 36
    /// mm over it in places (HomeScout 20261222-012519-057 and 957-768). At
    /// 5.3 the other one covered marble 16 mm over its box in four rooms, and
    /// a rug at that height but for a hand's breadth lay on it, as one at 21
    /// mm did (20261222-154312-003).
    pub fn rise(self) -> [f32; 3] {
        match self {
            Self::Grey => [0.0030, 0.0035, 0.0050],
            _ => [0.; 3],
        }
    }

    /// Whether the back of a leaf can be seen too.
    pub fn two_sided(self) -> bool {
        !matches!(self, Self::Grey | Self::Plaster | Self::Timber)
    }

    /// Dark line along one long edge of the marble at natural size, measured
    /// in the base walls of HomeScout 20261222-030829-098. The next leaf has
    /// to lie over it.
    pub fn strip(self) -> f32 {
        if self == Self::Pale { 0.0085 } else { 0. }
    }

    /// The leaves of this stone, from the widest to the narrowest.
    pub fn cuts(self) -> &'static [Self] {
        const PALE: [Stone; 5] = [
            Stone::Pale,
            Stone::Pale106,
            Stone::Pale97,
            Stone::Pale84,
            Stone::SlimPale,
        ];
        match self {
            Self::Pale => &PALE,
            Self::Walnut => &[Self::Walnut, Self::SlimWalnut],
            _ => &[],
        }
    }

    /// Largest scale of a face one looks at.
    pub fn most(self) -> f32 {
        match self {
            Self::Plaster => 9.2,
            _ => 12.5,
        }
    }

    /// The narrow leaf that goes with it.
    pub fn slim(self) -> Self {
        match self {
            Self::Walnut | Self::SlimWalnut => Self::SlimWalnut,
            _ => Self::SlimPale,
        }
    }

    /// Broad and long side at natural size.
    pub fn size(self) -> [f32; 2] {
        let [a, b] = self.bounds();
        let [broad, long] = [[1, 2], [0, 2], [0, 1]][self.across()];
        [b[broad] - a[broad], b[long] - a[long]]
    }

    pub fn deep(self) -> f32 {
        let [a, b] = self.bounds();
        let i = self.across();
        b[i] - a[i]
    }

    /// Middle of the front face in the model's own frame.
    pub fn front(self) -> [f32; 3] {
        let b = self.bounds();
        let mut at = middle(b);
        let i = self.across();
        at[i] = if i == 1 { b[0][i] } else { b[1][i] };
        at
    }

    /// The broad leaf in the same stone.
    pub fn broad(self) -> &'static str {
        match self {
            Self::Grey => finish::MODEL,
            _ => tread::MODEL,
        }
    }

    /// Middle of the finished face of a broad leaf.
    pub fn broad_middle(self) -> [f32; 3] {
        match self {
            Self::Grey => [BROAD_FACE, 0.157471, -0.208985],
            _ => [BROAD_FACE, 0.758545, 1.478515],
        }
    }
}

/// Which way a piece looks, as the heading of its outward normal.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Look {
    Up,
    Down,
    Side(f32),
}

pub(super) fn visual(model: &str, at: [f32; 3], angles: [f32; 3], scale: f32) -> Extra {
    Extra {
        model: mm3(model),
        at,
        tilt: angles[0],
        pitch: angles[1],
        heading: angles[2].rem_euclid(360.),
        nosnap: true,
        scale,
        collision: false,
        role: Role::Finish,
    }
}

/// Move a piece so that the point `inner` of its model lies at `at`.
pub(super) fn pinned(mut p: Extra, inner: [f32; 3], at: [f32; 3]) -> Extra {
    let off = site::turned(inner.map(|v| v * p.scale), &p);
    p.at = world(std::array::from_fn(|i| at[i] - off[i]));
    p
}

/// Any flat piece with the point `inner` of its model at `at`.
pub(super) fn flat(model: &str, inner: [f32; 3], at: [f32; 3], angles: [f32; 3], k: f32) -> Extra {
    pinned(visual(model, at, angles, k), inner, at)
}

/// A leaf with the middle of its front face at `at`. On a wall it stands or
/// lies. On a floor or ceiling its length follows X if it lies.
pub(super) fn leaf(stone: Stone, at: [f32; 3], look: Look, lies: bool, k: f32) -> Extra {
    laid(stone, at, look, if lies { 0. } else { 90. }, k)
}

/// A leaf whose length runs `along` degrees from X on a floor or ceiling, and
/// upright on a wall if they are 90.
fn laid(stone: Stone, at: [f32; 3], look: Look, along: f32, k: f32) -> Extra {
    let lies = along == 0.;
    let angles = if stone.across() == 2 {
        match look {
            Look::Up => [0., 0., along + 90.],
            Look::Down => [180., 0., along + 90.],
            Look::Side(yaw) if lies => [0., 90., yaw],
            Look::Side(yaw) => [90., 0., yaw + 90.],
        }
    } else if stone.across() == 0 {
        match look {
            Look::Up => [0., -90., along],
            Look::Down => [0., 90., along],
            Look::Side(yaw) if lies => [90., 0., yaw],
            Look::Side(yaw) => [0., 0., yaw],
        }
    } else {
        match look {
            Look::Up => [-90., 0., along + 90.],
            Look::Down => [90., 0., along + 90.],
            Look::Side(yaw) if lies => [0., 90., yaw + 90.],
            Look::Side(yaw) => [0., 0., yaw + 90.],
        }
    };
    pinned(visual(stone.model(), at, angles, k), stone.front(), at)
}

/// A broad leaf on a floor. `flip` moves the long edge with the lip from the
/// low side to the high side.
pub(super) fn broad(stone: Stone, at: [f32; 3], lies: bool, flip: bool, k: f32) -> Extra {
    let along = if lies { 0. } else { 90. };
    let half = if flip { 180. } else { 0. };
    let p = visual(stone.broad(), at, [0., -90., half + along], k);
    pinned(p, stone.broad_middle(), at)
}

/// Heights in the house at which a piece on a floor is drawn: the lowest, the
/// middle one and the highest. The box of a broad leaf ends 8 mm for each unit
/// of its scale over its face, at the lip along one long edge. The type box in
/// the game's own data leaves the lip out and ends at the face, 0.021484 for
/// both stones (HomeScout 20261219-211546-658, lines 298 and 299 of its log).
pub(super) fn drawn(p: &Extra) -> Option<[f32; 3]> {
    let [_, high] = facade::bounds(p)?.1;
    let up = |s: &Stone| site::turned(s.normal(), p)[2] > 0.99;
    let is = |name: &str| p.model == mm3(name);
    let broad = [Stone::Grey, Stone::Pale];
    if let Some(stone) = broad.into_iter().find(|s| is(s.broad())).filter(up) {
        let off = site::turned(stone.broad_middle().map(|v| v * p.scale), p);
        let face = p.at[2] - ORIGIN[2] + off[2];
        return Some(stone.rise().map(|r| face + r * p.scale));
    }
    let stone = Stone::ALL.into_iter().find(|s| is(s.model())).filter(up);
    let rise = stone.map_or([0.; 3], Stone::rise);
    Some(rise.map(|r| high[2] + r * p.scale))
}

/// The upper corner of the box around a piece in house metres, with the height
/// at which one sees it.
pub(super) fn top(p: &Extra) -> Option<[f32; 3]> {
    let [_, [x, y, _]] = facade::bounds(p)?.1;
    Some([x, y, drawn(p)?[1]])
}

/// Where the open line of a broad leaf runs: a point on it in house metres, the
/// direction from one side of it to the other, and half its width.
pub(super) fn open_line(p: &Extra) -> Option<([f32; 3], [f32; 3], f32)> {
    let stone = [Stone::Grey, Stone::Pale]
        .into_iter()
        .find(|s| p.model == mm3(s.broad()))?;
    let mut inner = stone.broad_middle();
    inner[1] += BROAD[0] * 0.5 - LINE;
    let off = site::turned(inner.map(|v| v * p.scale), p);
    let at = std::array::from_fn(|i| p.at[i] - ORIGIN[i] + off[i]);
    // About 7 mm wide at natural size, and light also falls through askew.
    Some((at, site::turned([0., 1., 0.], p), 0.012 * p.scale))
}

/// The solid marble slab upright, `yaw` looking out of its broad side. The
/// broad side runs along the wall. `at` is the middle of the slab.
pub(super) fn slab(at: [f32; 3], yaw: f32, k: f32) -> Extra {
    let p = visual(jamb::MODEL, at, [0., -90., yaw + 90.], k);
    pinned(p, middle(SLAB), at)
}

/// A white post with its middle at `at`, square to the walls.
pub(super) fn post(at: [f32; 3], k: f32) -> Extra {
    pinned(visual(POST, at, [0.; 3], k), middle(POST_BOX), at)
}

/// The same slab flat on the ground, its long side along X at a `yaw` of 0.
pub(super) fn slab_flat(at: [f32; 3], yaw: f32, k: f32) -> Extra {
    pinned(
        visual(jamb::MODEL, at, [-90., 0., yaw], k),
        middle(SLAB),
        at,
    )
}

/// The same slab on its long side.
pub(super) fn slab_lying(at: [f32; 3], yaw: f32, k: f32) -> Extra {
    let p = visual(jamb::MODEL, at, [0., 0., yaw + 90.], k);
    pinned(p, middle(SLAB), at)
}

pub(super) fn middle(b: [[f32; 3]; 2]) -> [f32; 3] {
    std::array::from_fn(|i| (b[0][i] + b[1][i]) * 0.5)
}

/// Whether glass or stone of this model can stop the player on its own. The
/// collision of the blind and the timber was never tried. That of the plaster
/// lies within 2 mm of its face at scale 9, and that of the marble up to 7 cm
/// over it at 7.3 (HomeScout 20261222-081148-215 and 080648-367).
pub(super) fn stops(model: u64) -> bool {
    [jamb::MODEL, finish::MODEL, tread::MODEL, POST]
        .into_iter()
        .chain(Pane::ALL.map(Pane::model))
        .chain(Stone::ALL.map(Stone::model))
        .filter(|m| ![BLIND, TIMBER].contains(m))
        .any(|m| model == mm3(m))
}

/// A partition which only stops the player. `along_y` is the direction of the
/// wall. Upright, its natural height runs along the wall.
pub(super) fn guard(at: [f32; 3], along_y: bool, upright: bool, k: f32) -> Extra {
    let pitch = if upright { 90. } else { 0. };
    let mut p = visual(
        luxe::PLAIN,
        at,
        [0., pitch, if along_y { 90. } else { 0. }],
        k,
    );
    p.role = Role::Structure;
    p.collision = true;
    pinned(p, middle(PANEL), at)
}

/// A deck slab with its walking surface at `top`.
pub(super) fn deck(rect: [f32; 2], along_y: bool, top: f32, k: f32) -> Extra {
    let mut p = visual(
        floor::MODEL,
        [0.; 3],
        [floor::TILT, 0., if along_y { 90. } else { 0. }],
        k,
    );
    p.role = Role::Structure;
    p.collision = true;
    let mut inner = middle(PANEL);
    inner[1] = PANEL[1][1];
    pinned(p, inner, [rect[0], rect[1], top])
}

pub(super) const DECK: [f32; 2] = [PANEL[1][0] - PANEL[0][0], PANEL[1][2] - PANEL[0][2]];

/// A sheet of glass in the wall line.
pub(super) fn pane(pane: Pane, at: [f32; 3], along_y: bool, upright: bool, k: f32) -> Extra {
    let pitch = if upright { 90. } else { 0. };
    let mut p = visual(
        pane.model(),
        at,
        [0., pitch, if along_y { 90. } else { 0. }],
        k,
    );
    p.role = Role::Glass;
    let [x, _, z] = middle(pane.bounds());
    pinned(p, [x, 0., z], at)
}

/// A leaf of the entrance door with its hinge at `at`, its foot. It runs from
/// there along `heading`.
pub(super) fn door(at: [f32; 3], heading: f32, k: f32) -> Extra {
    let foot = [0., 0., DOOR_BOX[0][2]];
    let mut p = visual(DOOR, at, [0., 0., heading], k);
    p.collision = true;
    pinned(p, foot, at)
}

/// A part of a wall to cover: along the wall, then up.
#[derive(Clone, Copy, Debug)]
pub(super) struct Field {
    pub along: [f32; 2],
    pub up: [f32; 2],
    /// How far a piece may reach past each side: low end, high end, below
    /// and above. What lies there hides it.
    pub past: [f32; 4],
}

/// One piece of a cover, by its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tile {
    pub along: f32,
    pub up: f32,
    pub upright: bool,
    pub k: f32,
    pub index: usize,
    /// How many lie before and after it, along and up.
    pub order: [[usize; 2]; 2],
}

impl Tile {
    /// How many layers a leaf lies behind the front one. Every leaf covers the
    /// dark edge of the next. That edge is the upper one of a lying leaf, and
    /// of a standing one the edge at the high end of its row if `high`.
    pub fn layer(&self, high: bool) -> usize {
        self.order[0][usize::from(high)] + self.order[1][1]
    }

    /// The same for a leaf on a wall which looks along `yaw`.
    pub fn layer_on(&self, yaw: f32) -> usize {
        let yaw = yaw.rem_euclid(360.);
        self.layer(yaw < 45. || yaw > 225.)
    }
}

/// The fewest leaves of one stone which cover a field.
pub(super) fn leaves(f: Field, stone: Stone) -> Option<Vec<Tile>> {
    tiles(f, stone.size(), 0.02, stone.strip(), stone.most(), &TURNS)
}

/// The same underfoot, where the veins must not get too large. Beside an
/// opening the leaves may run either way.
pub(super) fn underfoot(f: Field, stone: Stone) -> Option<Vec<Tile>> {
    match stone {
        Stone::Plaster => leaves(f, stone),
        _ => tiles(f, stone.size(), 0.02, stone.strip(), UNDERFOOT, &TURNS),
    }
}

/// A leaf lies as its size says or a quarter turned.
const TURNS: [bool; 2] = [false, true];

/// The widest narrow leaf of the pale marble which covers a field on its own.
pub(super) fn single(f: Field) -> Option<(Stone, Tile)> {
    let cuts = [Stone::Pale106, Stone::Pale97, Stone::Pale84];
    cuts.into_iter()
        .find_map(|stone| match leaves(f, stone)?[..] {
            [t] => Some((stone, t)),
            _ => None,
        })
}

/// The fewest equal pieces of a size [along, up] which cover a field. Pieces
/// may also be turned by a quarter. None if no scale up to `most` fits.
pub(super) fn cover(f: Field, size: [f32; 2], lap: f32, most: f32) -> Option<Vec<Tile>> {
    tiles(f, size, lap, 0., most, &TURNS)
}

/// Pieces beside each other lap by `lap`, and by `strip` at natural size more
/// where their long edges meet.
fn tiles(
    f: Field,
    size: [f32; 2],
    lap: f32,
    strip: f32,
    most: f32,
    turns: &[bool],
) -> Option<Vec<Tile>> {
    let [w, h] = [f.along[1] - f.along[0], f.up[1] - f.up[0]];
    if !(w > 0. && h > 0.) {
        return None;
    }
    let [low, high, below, above] = f.past;
    // Of two covers with as many pieces, the one with fewer level joints.
    let mut best: Option<(usize, f32, usize, usize, bool)> = None;
    for &upright in turns {
        let [u, v] = if upright { [size[1], size[0]] } else { size };
        for columns in 1..=12 {
            for rows in 1..=6 {
                let need = |span: f32, n: usize, s: f32, strip: f32| {
                    let joints = (n - 1) as f32;
                    (span + joints * lap) / (n as f32 * s - joints * strip)
                };
                let strips = if upright { [0., strip] } else { [strip, 0.] };
                let k = need(w, columns, u, strips[0]).max(need(h, rows, v, strips[1]));
                let fits = u * k <= w + low + high + 0.0001
                    && v * k <= h + below + above + 0.0001
                    && k <= most;
                let n = columns * rows;
                let better = |(m, q, _, j, _): (usize, f32, usize, usize, bool)| {
                    (n, rows) < (m, j) || (n, rows) == (m, j) && k < q
                };
                if fits && best.is_none_or(better) {
                    best = Some((n, k, columns, rows, upright));
                }
            }
        }
    }
    let (_, k, columns, rows, upright) = best?;
    let [u, v] = if upright { [size[1], size[0]] } else { size }.map(|s| s * k);
    // Spread the excess over the hidden margins, first below.
    let spread = |[a, b]: [f32; 2], total: f32, before: f32, after: f32| {
        let extra = (total - (b - a)).max(0.);
        let first = if before + after > 0. {
            (extra * before / (before + after)).min(before)
        } else {
            0.
        };
        [a - first, b + (extra - first).min(after)]
    };
    let [a, b] = spread(f.along, u, low, high);
    let sunk = (v - h).max(0.).min(below);
    let [c, d] = [
        f.up[0] - sunk,
        f.up[1] + ((v - h).max(0.) - sunk).min(above),
    ];
    let place = |lo: f32, hi: f32, s: f32, i: usize, n: usize| {
        if n == 1 {
            (lo + hi) * 0.5
        } else {
            lo + s * 0.5 + (hi - lo - s) * i as f32 / (n - 1) as f32
        }
    };
    let mut out = Vec::with_capacity(columns * rows);
    for i in 0..columns {
        for j in 0..rows {
            out.push(Tile {
                along: place(a, b, u, i, columns),
                up: place(c, d, v, j, rows),
                upright,
                k,
                index: i + j,
                order: [[i, columns - 1 - i], [j, rows - 1 - j]],
            });
        }
    }
    Some(out)
}

/// The panes for one opening, all of one kind. Two kinds beside each other
/// would differ in colour.
pub(super) fn panes(f: Field) -> Option<(Pane, Vec<Tile>)> {
    let tiles = Pane::ALL.map(|p| (p, row(f, p.size())));
    tiles.into_iter().find(|t| !t.1.is_empty())
}

/// Panes as high as a room, side by side, lying or upright. Two of them over
/// each other show as a dark stripe (HomeScout 20261222-011037-193), so what
/// they are too wide goes behind the stone beside the glass if it can.
fn row(f: Field, pane: [f32; 2]) -> Vec<Tile> {
    /// Two sheets over each other show as a bright line (HomeScout
    /// 20261222-030829-098), so they only just meet.
    const LAP: f32 = 0.002;
    /// A stripe of 0.7 m is worth one more pane.
    const STRIPE: f32 = 1.5;
    let [wide, high] = [f.along[1] - f.along[0], f.up[1] - f.up[0]];
    if !(wide > 0. && high > 0.) {
        return Vec::new();
    }
    let [low, end, below, above] = f.past;
    // Scale and width of a pane exactly as high as the opening.
    let lying = (high / pane[1], pane[0] / pane[1] * high);
    let upright = (high / pane[0], pane[1] / pane[0] * high);
    let mut best: Option<(f32, Vec<bool>, f32, f32)> = None;
    for broad in 0..=8 {
        for slim in (0..=4).filter(|n| n + broad > 0) {
            let n = broad + slim;
            let natural = broad as f32 * lying.1 + slim as f32 * upright.1;
            let need = wide + (n - 1) as f32 * LAP;
            let grow = (need / natural).max(1.);
            if high * grow > high + below + above + 0.0001 {
                continue;
            }
            let hidden = (natural * grow - need).min(low + end);
            let over = natural * grow - need - hidden;
            // No pane may reach past the next one, nor past the opening.
            let used = [(broad, lying.1), (slim, upright.1)];
            let used = used.iter().filter(|u| u.0 > 0).map(|u| u.1);
            let slimmest = grow * used.fold(f32::INFINITY, f32::min);
            if over > (n - 1) as f32 * (slimmest - LAP) + 0.0001 {
                continue;
            }
            let cost = n as f32 + over * STRIPE;
            if best.as_ref().is_none_or(|b| cost < b.0 - 0.0001) {
                let kinds = (0..n).map(|i| i >= broad).collect();
                best = Some((cost, kinds, grow, hidden));
            }
        }
    }
    let Some((_, kinds, grow, hidden)) = best else {
        return Vec::new();
    };
    let of = |up: bool| if up { upright } else { lying };
    let total: f32 = kinds.iter().map(|&u| of(u).1 * grow).sum();
    let between = (kinds.len() - 1).max(1) as f32;
    let lap = (total - wide - hidden) / between;
    let extra = high * (grow - 1.);
    let sunk = extra.min(below);
    let up = (f.up[0] + f.up[1] + extra) * 0.5 - sunk;
    let mut x = f.along[0] - (hidden * low / (low + end).max(0.001)).min(low);
    let place = |(index, &turned): (usize, &bool)| {
        let (k, across) = of(turned);
        let along = x + across * grow * 0.5;
        x += across * grow - lap;
        Tile {
            along,
            up,
            upright: turned,
            k: k * grow,
            index,
            order: [[0; 2]; 2],
        }
    };
    kinds.iter().enumerate().map(place).collect()
}

/// A finished floor, ceiling or roof out of a few very large leaves. `least`
/// has to be covered and `most` is as far as the plate may reach.
#[derive(Clone, Debug)]
pub(super) struct Plate {
    pub area: Rect,
    pub leaves: Vec<Tile>,
    pub k: f32,
    /// The leaf with the rough edge on the outside is turned half round.
    turned: bool,
}

/// How far the leaves of a plate overlap at least.
pub(super) const LAP: f32 = 0.02;
/// One leaf of a plate behind the next where they overlap. The player stands
/// on the sheet below all of them.
pub(super) const LAYER: f32 = 0.002;
/// Largest scale of the stone underfoot. At 9.8 its veins were blotches like
/// wet concrete from standing height (HomeScout 20261222-061904-650).
const UNDERFOOT: f32 = 7.5;
/// Largest scale of a sheet of which only the edge shows.
pub(super) const EDGE: f32 = 14.5;

impl Plate {
    pub fn fit(stone: Stone, least: Rect, most: Rect) -> Option<Self> {
        Self::cut(stone, least, most, stone.most(), &TURNS)
    }

    /// A floor. The veins of the stone run across a leaf. Seen along them they
    /// mirror the garden in long streaks, so they lie across the way from the
    /// street to the garden.
    pub fn floor(stone: Stone, least: Rect, most: Rect) -> Option<Self> {
        match stone {
            Stone::Plaster => Self::fit(stone, least, most),
            _ => Self::cut(stone, least, most, UNDERFOOT, &[false]),
        }
    }

    /// Leaves side by side, with their long side from the street to the
    /// garden if that is X on the model.
    pub fn along(stone: Stone, least: Rect, most: Rect) -> Option<Self> {
        Self::cut(stone, least, most, stone.most(), &[true])
    }

    /// A sheet for the edge of a floor, with its faces hidden.
    pub fn edge(stone: Stone, least: Rect, most: Rect) -> Option<Self> {
        Self::cut(stone, least, most, EDGE, &TURNS)
    }

    fn cut(stone: Stone, least: Rect, most: Rect, scale: f32, turns: &[bool]) -> Option<Self> {
        let f = Field {
            along: [least.min[0], least.max[0]],
            up: [least.min[1], least.max[1]],
            past: [
                least.min[0] - most.min[0],
                most.max[0] - least.max[0],
                least.min[1] - most.min[1],
                most.max[1] - least.max[1],
            ],
        };
        let leaves = tiles(f, stone.size(), LAP, stone.strip(), scale, turns)?;
        let k = leaves.first()?.k;
        let mut area = least;
        for t in &leaves {
            let [broad, long] = stone.size().map(|v| v * k * 0.5);
            let half = if t.upright {
                [long, broad]
            } else {
                [broad, long]
            };
            for (i, at) in [t.along, t.up].into_iter().enumerate() {
                area.min[i] = area.min[i].min(at - half[i]);
                area.max[i] = area.max[i].max(at + half[i]);
            }
        }
        Some(Self {
            area,
            leaves,
            k,
            turned: false,
        })
    }

    /// The same with its rough edge at the next leaf. One long edge of the
    /// marble is chipped and brown, on the outside of the last leaf (HomeScout
    /// 20261222-051624-099).
    pub fn turned(self) -> Self {
        Self {
            turned: true,
            ..self
        }
    }

    /// How far the last leaf lies behind the first.
    pub fn step(&self) -> f32 {
        let layers = self.leaves.iter().map(|t| t.layer(false));
        layers.max().unwrap_or(0) as f32 * LAYER
    }

    /// How its stone lies.
    pub fn skin(&self, stone: Stone) -> super::fabric::Skin {
        let lies = self.leaves.first().is_some_and(|t| t.upright);
        super::fabric::skin(stone, self.k, lies)
    }

    /// The same a hair smaller on every side, so that the edges of two plates
    /// on each other do not flicker.
    pub fn inside(&self, i: usize) -> Self {
        Self {
            k: self.k * (1. - 0.0005 * i as f32),
            ..self.clone()
        }
    }

    /// The leaves with the highest, or for a ceiling the lowest, face at `z`.
    pub fn lay(&self, stone: Stone, z: f32, down: bool) -> impl Iterator<Item = Extra> + '_ {
        let (look, sign) = if down {
            (Look::Down, 1.)
        } else {
            (Look::Up, -1.)
        };
        // Where two of them overlap, one is a hair behind the other. It is
        // also a hair smaller, so that their edges do not flicker.
        self.leaves.iter().map(move |t| {
            let layer = t.layer(false) as f32;
            let at = [t.along, t.up, z + sign * LAYER * layer];
            let k = self.k - 0.003 * layer / stone.size()[0];
            // The rough edge is the upper one of a leaf along X, and the low
            // one of a leaf along Y.
            let [outer, inner] = if t.upright {
                [t.order[1][1], t.order[1][0]]
            } else {
                t.order[0]
            };
            let rough = self.turned && stone.strip() > 0.;
            let half = if rough && outer == 0 && inner > 0 {
                180.
            } else {
                0.
            };
            laid(stone, at, look, half + if t.upright { 0. } else { 90. }, k)
        })
    }
}

/// Middle of a piece in house metres, for a check of its place.
pub(super) fn local(p: &Extra) -> [f32; 3] {
    std::array::from_fn(|i| p.at[i] - ORIGIN[i])
}

#[cfg(test)]
mod tests {
    use super::super::facade;
    use super::*;

    fn boxed(p: &Extra) -> [[f32; 3]; 2] {
        facade::bounds(p).unwrap().1
    }

    fn near(a: f32, b: f32, by: f32) {
        assert!((a - b).abs() <= by, "{a} {b}");
    }

    #[test]
    fn a_leaf_has_its_face_where_it_was_asked() {
        for stone in Stone::ALL {
            for (look, axis, sign) in [
                (Look::Up, 2, 1.),
                (Look::Down, 2, -1.),
                (Look::Side(0.), 0, 1.),
                (Look::Side(90.), 1, 1.),
                (Look::Side(180.), 0, -1.),
                (Look::Side(270.), 1, -1.),
            ] {
                for lies in [false, true] {
                    let [a, b] = boxed(&leaf(stone, [3., 4., 5.], look, lies, 2.));
                    let at = [3., 4., 5.];
                    let (front, back) = if sign > 0. {
                        (b[axis], a[axis])
                    } else {
                        (a[axis], b[axis])
                    };
                    near(front, at[axis], 0.0002);
                    near(back, at[axis] - sign * stone.deep() * 2., 0.0002);
                    // The long side follows the wall, or X on a floor.
                    let long = match (look, lies) {
                        (Look::Side(_), false) => 2,
                        (Look::Side(_), true) => 1 - axis,
                        (_, true) => 0,
                        _ => 1,
                    };
                    near(b[long] - a[long], stone.size()[1] * 2., 0.002);
                    let broad = 3 - axis - long;
                    near(b[broad] - a[broad], stone.size()[0] * 2., 0.002);
                    for i in [long, broad] {
                        near((a[i] + b[i]) * 0.5, at[i], 0.0005);
                    }
                }
            }
        }
    }

    #[test]
    fn slabs_panes_and_guards_stand_around_their_middle() {
        for (p, size) in [
            (slab([1., 2., 3.], 270., 3.5), [1.9346, 0.2278, 3.4812]),
            (slab([1., 2., 3.], 0., 3.5), [0.2278, 1.9346, 3.4812]),
            (
                pane(Pane::Long, [1., 2., 3.], false, false, 2.),
                [4.2734, 0.0205, 2.6426],
            ),
            (
                pane(Pane::Long, [1., 2., 3.], true, true, 2.),
                [0.0205, 2.6426, 4.2734],
            ),
            (
                pane(Pane::Clear, [1., 2., 3.], true, true, 1.),
                [0.0062, 3.3619, 3.8555],
            ),
            (guard([1., 2., 3.], false, false, 2.), [12., 0.4319, 7.2003]),
            (guard([1., 2., 3.], true, true, 1.), [0.2160, 3.6001, 6.]),
        ] {
            let [a, b] = boxed(&p);
            for i in 0..3 {
                near(b[i] - a[i], size[i], 0.002);
                near((a[i] + b[i]) * 0.5, [1., 2., 3.][i], 0.002);
            }
        }
        // The broad side of a slab looks out over the street.
        let p = slab([1., 2., 3.], 270., 1.);
        assert_eq!((p.pitch, p.heading), (-90., 0.));
        let [a, b] = boxed(&deck([1., 2.], true, 4., 2.));
        near(b[2], 4., 0.001);
        near(b[1] - a[1], 12., 0.001);
        near(b[0] - a[0], 7.2003, 0.001);
    }

    #[test]
    fn a_cover_reaches_every_side_and_no_farther_than_its_margins() {
        for w in [0.9, 1.7, 2.4, 3.6, 5., 6.9, 8., 13.4, 27.] {
            for past in [[0., 0., 12., 0.3], [0., 0., 0.5, 0.4], [0.3, 0.1, 0.5, 0.4]] {
                let f = Field {
                    along: [2., 2. + w],
                    up: [4., 7.45],
                    past,
                };
                let tiles = cover(f, Stone::Pale.size(), 0.01, 12.).unwrap();
                let size = |t: &Tile| {
                    let [u, v] = Stone::Pale.size().map(|s| s * t.k);
                    if t.upright { [v, u] } else { [u, v] }
                };
                let edge = |i: usize, sign: f32| {
                    tiles
                        .iter()
                        .map(|t| sign * ([t.along, t.up][i] + sign * size(t)[i] * 0.5))
                        .fold(f32::NEG_INFINITY, f32::max)
                        * sign
                };
                for (i, [lo, hi]) in [f.along, f.up].into_iter().enumerate() {
                    let (a, b) = (edge(i, -1.), edge(i, 1.));
                    assert!(a <= lo + 0.001 && a >= lo - past[2 * i] - 0.001, "{w} {a}");
                    assert!(
                        b >= hi - 0.001 && b <= hi + past[2 * i + 1] + 0.001,
                        "{w} {b}"
                    );
                }
            }
        }
        let deep = Field {
            along: [0., 6.],
            up: [0., 3.45],
            past: [0., 0., 12., 0.],
        };
        assert_eq!(cover(deep, Stone::Pale.size(), 0.01, 12.).unwrap().len(), 1);
    }

    #[test]
    fn a_plate_covers_its_area_with_few_leaves() {
        for size in [
            [18.6, 13.],
            [28.6, 19.4],
            [34.6, 17.4],
            [20., 20.],
            [40., 14.],
            [9., 30.],
        ] {
            let least = Rect::between([0.; 2], size);
            let most = Rect::between([-0.7, -0.7], [size[0] + 0.7, size[1] + 0.9]);
            let p = Plate::fit(Stone::Grey, least, most).unwrap();
            for i in 0..2 {
                assert!(p.area.min[i] <= 0.001 && p.area.max[i] >= size[i] - 0.001);
                assert!(p.area.min[i] >= most.min[i] - 0.001);
                assert!(p.area.max[i] <= most.max[i] + 0.001);
            }
            assert!(p.leaves.len() <= 6, "{size:?} {}", p.leaves.len());
            let mut high = f32::NEG_INFINITY;
            for l in p.lay(Stone::Grey, 1., false) {
                let [a, b] = boxed(&l);
                high = high.max(b[2]);
                assert!(b[2] > 0.990 && b[2] < 1.0005);
                for i in 0..2 {
                    assert!(a[i] > p.area.min[i] - 0.001 && b[i] < p.area.max[i] + 0.001);
                }
            }
            near(high, 1., 0.0005);
        }
    }

    #[test]
    fn the_dark_edge_of_a_marble_leaf_lies_behind_the_next_leaf() {
        let stone = Stone::Pale;
        let strip = stone.strip();
        let hidden = |pieces: &[Extra], front: [f32; 3]| {
            let mut inner = 0;
            for p in pieces {
                for part in [0.1, 0.5, 0.9] {
                    let [a, b] = stone.bounds();
                    let at = [b[0], b[1] - strip, a[2] + (b[2] - a[2]) * part];
                    let off = site::turned(at.map(|v| v * p.scale), p);
                    let q: [f32; 3] = std::array::from_fn(|i| p.at[i] - ORIGIN[i] + off[i]);
                    let axis = (0..3).find(|&i| front[i] != 0.).unwrap();
                    let across = site::turned([0., 1., 0.], p);
                    // On the rim of the whole sheet nothing can cover it.
                    let edge = |i: usize| {
                        let sign = across[i].signum();
                        let far = |p: &Extra| sign * boxed(p)[usize::from(sign > 0.)][i];
                        let all = pieces.iter().map(far).fold(f32::NEG_INFINITY, f32::max);
                        all - far(p) < 0.03
                    };
                    let i = (0..3).find(|&i| across[i].abs() > 0.5).unwrap();
                    if edge(i) {
                        continue;
                    }
                    inner += 1;
                    assert!(pieces.iter().any(|o| {
                        let [a, b] = boxed(o);
                        let face = if front[axis] > 0. { b } else { a }[axis];
                        (face - q[axis]) * front[axis] > 0.001
                            && (0..3)
                                .filter(|j| *j != axis)
                                .all(|j| a[j] < q[j] + 0.001 && q[j] < b[j] + 0.001)
                    }));
                }
            }
            inner
        };
        let mut inner = 0;
        for size in [[9., 3.5], [27., 9.], [12., 13.], [28., 20.], [7., 26.]] {
            let f = Field {
                along: [0., size[0]],
                up: [0., size[1]],
                past: [0.; 4],
            };
            let tiles = leaves(f, stone).unwrap();
            for yaw in [0., 90., 180., 270.] {
                let [x, y] = [0f32, 90., 180., 270.]
                    .iter()
                    .position(|v| *v == yaw)
                    .map(|i| [[1., 0.], [0., 1.], [-1., 0.], [0., -1.]][i])
                    .unwrap();
                let wall: Vec<_> = tiles
                    .iter()
                    .map(|t| {
                        let out = -0.003 * t.layer_on(yaw) as f32;
                        let at = if x == 0. {
                            [t.along, y * out, t.up]
                        } else {
                            [x * out, t.along, t.up]
                        };
                        leaf(stone, at, Look::Side(yaw), t.upright, t.k)
                    })
                    .collect();
                inner += hidden(&wall, [x, y, 0.]);
            }
            let area = Rect::between([0.; 2], size);
            let plate = Plate::fit(stone, area, area).or_else(|| {
                let most = Rect::between([-0.7; 2], size.map(|s| s + 0.7));
                Plate::fit(stone, area, most)
            });
            for down in [false, true] {
                let flat: Vec<_> = plate.as_ref().unwrap().lay(stone, 0., down).collect();
                inner += hidden(&flat, [0., 0., if down { -1. } else { 1. }]);
            }
        }
        assert!(inner > 40, "{inner}");
    }

    #[test]
    fn panes_fill_an_opening_without_a_broad_stripe() {
        for step in 5..160 {
            let wide = step as f32 * 0.1;
            for past in [0., 0.5, 1.7] {
                let f = Field {
                    along: [1., 1. + wide],
                    up: [0., 3.5],
                    past: [past, past, 0.4, 0.4],
                };
                let (kind, tiles) = panes(f).unwrap_or((Pane::Long, Vec::new()));
                let size = kind.size();
                // The narrow pane is 1.20 x 2.95 m, so 1.42 m wide at 3.5 m.
                assert_eq!(tiles.is_empty(), wide + past * 2. < 1.42, "{wide} {past}");
                let mut reach = f.along[0];
                let mut stripe = 0f32;
                for t in &tiles {
                    let [u, v] = if t.upright { [size[1], size[0]] } else { size };
                    let [u, v] = [u, v].map(|s| s * t.k * 0.5);
                    let [a, b] = [t.along - u, t.along + u];
                    assert!(a <= reach + 0.001 && a > f.along[0] - past - 0.001);
                    assert!(b < f.along[1] + past + 0.001);
                    assert!(t.up - v < 0.001 && t.up - v > -0.401);
                    assert!(t.up + v > 3.499 && t.up + v < 3.901);
                    if t.index > 0 {
                        stripe = stripe.max(reach - a);
                    }
                    reach = b;
                }
                assert!(tiles.is_empty() || reach > f.along[1] - 0.001);
                // The narrowest of the clean ones is 3.18 m wide, so two of
                // them lap by 1.36 m over an opening of 5 m.
                assert!(stripe < 1.40 || wide < 5., "{wide} {past}: {stripe}");
            }
        }
    }
}
