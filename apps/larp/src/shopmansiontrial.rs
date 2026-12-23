//! Isolated, full-size construction inspection of the drawing saved at
//! the desk. No purchases, actor changes, save writes or replacement plans.
use crate::modaddr::vise;
use super::{
    Extra, Prop, PropState, Role, architect, building, grass,
    mansionplan::{
        Axis, Plan, WALL_HEIGHT, edit::LANDING, finish, floor, jamb, lining, reef, shaft::Prefer,
        stair, tread, walls,
    },
    mm3, set_site, set_site_extras,
};
use budget::Want;

#[cfg(test)]
#[path = "shopmansionascent.rs"]
mod ascent;
#[path = "shopmansionbench.rs"]
mod bench;
#[path = "shopmansionbudget.rs"]
mod budget;
#[path = "shopmansionbuiltin.rs"]
mod builtin;
#[path = "shopmansioncabinet.rs"]
mod cabinet;
#[path = "shopmansionchoice.rs"]
mod choice;
#[path = "shopmansionclimb.rs"]
mod climb;
#[path = "shopmansioncloth.rs"]
mod cloth;
#[path = "shopmansioncollection.rs"]
mod collection;
#[path = "shopmansionconsole.rs"]
mod console;
#[path = "shopmansiondrive.rs"]
pub(super) mod drive;
#[path = "shopmansionenvelope.rs"]
mod envelope;
/// Noted for every house, but not used before one is built of its own models.
#[allow(dead_code)]
#[path = "shopmansionfabric.rs"]
mod fabric;
#[path = "shopmansionfacade.rs"]
mod facade;
#[path = "shopmansionfiles.rs"]
pub(super) mod files;
#[cfg(test)]
#[path = "shopmansionfitting.rs"]
mod fitting;
/// Not in use before a house is one object: only its tests call it.
#[allow(dead_code)]
#[path = "shopmansionflightmesh.rs"]
mod flightmesh;
#[cfg(test)]
#[path = "shopmansionfooting.rs"]
mod footing;
#[path = "shopmansionfurnish.rs"]
mod furnish;
#[path = "shopmansiongarden.rs"]
mod garden;
#[path = "shopmansionhall.rs"]
mod hall;
#[path = "shopmansionhome.rs"]
mod home;
#[path = "shopmansionhouse.rs"]
mod house;
#[cfg(test)]
#[path = "shopmansioninspect_tests.rs"]
mod inspect_tests;
#[path = "shopmansioninterior.rs"]
mod interior;
#[path = "shopmansionjoinery.rs"]
mod joinery;
#[path = "shopmansionkerb.rs"]
mod kerb;
#[path = "shopmansionlens.rs"]
mod lens;
#[path = "shopmansionlights.rs"]
mod lights;
#[path = "shopmansionluxe.rs"]
mod luxe;
#[path = "shopmansionmodels.rs"]
pub(super) mod models;
#[path = "shopmansionmood.rs"]
mod mood;
#[path = "shopmansionoak.rs"]
mod oak;
#[path = "shopmansionpaint.rs"]
mod paint;
#[path = "shopmansionpanes.rs"]
mod panes;
#[path = "shopmansionpatch.rs"]
mod patch;
#[path = "shopmansionplot.rs"]
mod plot;
#[path = "shopmansionpreview.rs"]
mod preview;
#[cfg(test)]
#[path = "shopmansionproperty.rs"]
mod property;
#[path = "shopmansionrefit.rs"]
mod refit;
#[path = "shopmansionrooms.rs"]
mod rooms;
#[path = "shopmansionshots.rs"]
mod shots;
#[cfg(test)]
#[path = "shopmansionviews.rs"]
mod views;
#[rustfmt::skip]
#[path = "shopmansionsalon.rs"]
mod salon;
#[path = "shopmansionsets.rs"]
mod sets;
#[path = "shopmansionsheet.rs"]
mod sheet;
#[path = "shopmansionship.rs"]
mod ship;
#[path = "shopmansionsite.rs"]
mod site;
#[path = "shopmansionsizes.rs"]
mod sizes;
#[path = "shopmansionsmaller.rs"]
mod smaller;
#[path = "shopmansionsound.rs"]
mod sound;
#[cfg(test)]
#[path = "shopmansionstroll.rs"]
mod stroll;
#[path = "shopmansionstyle.rs"]
mod style;
#[cfg(test)]
#[path = "shopmansionsurvey.rs"]
mod survey;
#[path = "shopmansiontravel.rs"]
mod travel;
#[path = "shopmansionway.rs"]
mod way;
#[path = "shopmansionwell.rs"]
mod well;
pub use choice::{Style, Windows};
pub use collection::Collection;
pub(super) use collection::{DARK_TABLE, likely, offered, picks};
pub(super) use console::display_on_plan;
#[cfg(test)]
pub(super) use furnish::obstructed_by;
pub(super) use furnish::{FitIssue, projector, sample_checker};
pub use garden::Garden;
pub(super) use home::{Ready, Size, ready};
pub(super) use house::Bar;
pub(super) use house::fit_checker;
pub(super) use house::unless;
pub use interior::{Feature, Furniture, Material, RoomChoice};
pub(super) use lights::frame as light_frame;
pub(super) use lights::lend as lend_lamp;
pub(super) use luxe::{GLASS as GARDEN_GLASS, garden_window};
pub use mood::Mood;
pub(super) use preview::{
    BAYS, EMPTY_STREET, Ground, Kind, Lamp, Missing, Part, Seen, Shown, Space, Stair, Storey,
    failed, floor_of, hangs_art, materials, refusal, shown_at, stand,
};
#[cfg(test)]
pub(super) use preview::{Refusal, built, shown, shown_as, tests::generated};
/// Every model of the furniture sets.
#[cfg(test)]
pub(super) fn set_models() -> Vec<&'static str> {
    sets::MODELS.iter().map(|m| m.name).collect()
}
pub(super) use style::garden_seats;
pub(super) use way::{Blocked, Ends, stairs};

pub(super) const KEY: u32 = 0x504d_4102;
// Above the test field. A ray that reaches terrain cannot pass as our floor.
const ORIGIN: [f32; 3] = [-4245.5, 5553., 117.];
const MAX_PIECES: usize = 200;
// The title's script table holds 400 entries. The mod leaves 120 of them to
// the game, whose own use peaked at 34 in free roam. The paired stairs have
// staged 268 pieces here many times without a refusal. Only the last pass
// over an otherwise complete house may use the space above MAX_PIECES, and
// only if the live table has it (see fits_closed).
const MAX_CLOSED: usize = 240;
/// Rays of an inspection in one pass, which comes every 0.115 s. With 12 of
/// them the 1,694 checks of a wide house at Watson Bay took longer than the
/// house may take (HomeScout 20261222-122112-787).
const BATCH: usize = 36;
/// How long a test house may take until it has passed.
const PATIENCE: u64 = 20_000;
/// For a house of models, which can have five floors. The same as for a
/// player's house.
const TALL_PATIENCE: u64 = 60_000;
// The approved JUNCTION inspection visits terrain only. In particular it
// cannot use the former upstairs spawn inside an uncut upper deck.
const STAIR_TERRAIN: &str = "-4246.5,5555,110,0@w10|1194.8,-1510.49,2.1,0@w76";
const PAIR_TERRAIN: &str = "-4246.5,5555,110,0@w10|1194.8,-1510.49,2.1,0@w160";
const PAIR_CAMERA: &str = "view:-4246.5,5558.4,109.88:-4246.5,5555.3,109.42@w27|view:-4247.10,5558.60,124.35:-4247.10,5558.70,120@w34|view:-4247.10,5558.25,122.66:-4247.1,5553.20,122.38@w52|view:-4245.50,5553.90,123.25:-4245.50,5561.90,121.85@w57|view:-4243.90,5558.60,133:-4243.90,5558.70,124@w83|view:-4243.90,5554.15,126.90:-4243.90,5560.25,122.50@w98|view:-4245.50,5564.90,123.25:-4245.50,5556.20,121.85@w114|view:-4247.10,5554.15,122.90:-4247.10,5560.25,118.50@w139|chaseoff@w157";
const STAIR_COUNTS: [usize; 7] = [15, 12, 24, 6, 26, 12, 18];
const STAIR_TOTAL: usize = tread::BASE + tread::COUNT;
const FLIGHT_ROUTE: &str = "ascend:-4243.9,5555.15,122.05@w44|descend:-4243.9,5563.35,118.05@w59";
const FLIGHT_CAMERA: &str = "view:-4243.90,5558.60,131:-4243.90,5558.70,120@w34|chaseoff@w73";
const FOOT: [f32; 3] = [-4243.9, 5563.35, 118.05];
const TOP: [f32; 3] = [-4243.9, 5555.15, 122.05];
// Use the prop's orientation to distinguish floor tiles from the upright
// lining made from the same mesh. World height is ambiguous upstairs.
const TILE_PITCH: f32 = -90.;
// The same upward rotation represented one turn apart distinguishes the
// paired courses in the existing Extra/Prop transform. Do not infer scale
// from the height of the entity or affect the ordinary JUNCTION deck.
const WIDE_TILE_PITCH: f32 = TILE_PITCH + 360.;
/// Floor stone which covers two rows of slabs.
const BROAD_TILE_PITCH: f32 = WIDE_TILE_PITCH + 360.;
const COLLISION: crate::modaddr::Addr = vise::ENTITY::SET_ENTITY_COLLISION;
const GO_STRAIGHT: crate::modaddr::Addr = vise::TASK::TASK_GO_STRAIGHT_TO_COORD;

/// # Safety
/// A live entity from this inspection on the room maker's script thread.
pub(super) unsafe fn scale_piece(image: usize, entity: [u64; 2], p: &Prop) {
    unsafe {
        // For the eye only: finishes, panes and what lies on furniture.
        if !p.collision {
            super::call(image + COLLISION, &[entity[0], entity[1], 0, 1, 0]);
        }
        // The maker has only applied the tilt about local X.
        if p.pitch != 0. {
            let r = super::place([p.tilt, p.pitch, p.heading].map(f32::to_radians));
            super::call(
                image + super::SET_ENTITY_ROTATION,
                &[entity[0], entity[1], r[0], r[1], 2, 1],
            );
        }
        if p.scale != 1. && !super::piecebox::late() {
            super::set_object_scale(image, entity, p.scale);
        }
        // A pane which breaks would leave a hole to walk out through.
        if p.role == Role::Glass {
            super::call(image + luxe::INVINCIBLE, &[entity[0], entity[1], 1]);
        }
    }
}

/// Pose, scale and collision of a piece as its builder means them. The stone
/// and rug builders still name a fixed pose by a tag in the tilt.
fn explicit(p: &Extra) -> Extra {
    if p.role != Role::Plain {
        return *p;
    }
    let seen = |[tilt, pitch, heading]: [f32; 3], scale, collision| Extra {
        tilt,
        pitch,
        heading,
        scale,
        collision,
        ..*p
    };
    let mut out = if p.tilt == style::ACCENT {
        seen([0., 0., p.heading], 1., false)
    } else if p.model == mm3(luxe::GLASS) || p.scale != 1. || !p.collision {
        // Glass and the furniture of the rooms have their pose already.
        *p
    } else if p.tilt == floor::TILT && p.model == mm3(floor::MODEL) {
        seen([p.tilt, 0., p.heading], floor::SCALE, true)
    } else if let Some(scale) = furnish::decorative_scale(p.model, p.tilt)
        .or_else(|| (p.model == mm3(oak::MODEL)).then_some(oak::SCALE))
    {
        seen([p.tilt.rem_euclid(360.), 0., p.heading], scale, false)
    } else if refit::pose(p.tilt, p.heading).is_some()
        || (p.model == mm3(floor::MODEL) && style::is_roof(p.tilt))
        || p.model == mm3(finish::MODEL)
        || p.model == mm3(jamb::MODEL)
        || p.model == mm3(style::RUNNER)
        || p.model == mm3(tread::MODEL)
    {
        // Of the finishes only the entrance steps participate in physics.
        let (angles, scale) = surface_pose(p.model, p.tilt, p.heading);
        let mut e = seen(angles, scale, refit::is_step(p.tilt));
        e.role = Role::Finish;
        e
    } else {
        seen([p.tilt, 0., p.heading], 1., true)
    };
    out.role = site::role(&out);
    out
}

/// Floor slabs, wall partitions and the entrance steps.
fn is_structure(p: &Extra) -> bool {
    p.role == Role::Finish
        || p.model == mm3(floor::MODEL)
        || [
            "prefab_am_wall_partition_02a",
            "prefab_am_wall_partition_03a",
            "prefab_am_wall_partition_03d",
            "prefab_am_wall_partition_04a",
            "prop_am_wall_partition_01a",
        ]
        .iter()
        .any(|m| p.model == mm3(m))
}

/// Degrees about local X, Y and then Z, and the uniform scale.
fn surface_pose(model: u64, tilt: f32, heading: f32) -> ([f32; 3], f32) {
    if let Some(pose) = refit::pose(tilt, heading) {
        pose
    } else if model == mm3(style::RUNNER) {
        ([0., tilt, heading], style::RUNNER_SCALE)
    } else if model == mm3(tread::MODEL) {
        // Leaves of the house carry a tag of a full turn or more.
        style::pose(tilt, heading)
            .filter(|_| tilt >= 360.)
            .unwrap_or_else(|| tread::pose(tilt, heading))
    } else if model == mm3(jamb::MODEL) {
        let face = jamb::Face::from_tilt(tilt).unwrap_or(jamb::Face::End);
        face.pose(heading)
    } else if let Some(pose) = style::pose(tilt, heading) {
        pose
    } else if tilt == WIDE_TILE_PITCH {
        ([0., TILE_PITCH, heading], stair::pair::TILE_SCALE)
    } else if tilt == BROAD_TILE_PITCH {
        ([0., TILE_PITCH, heading], finish::BROAD)
    } else if tilt == TILE_PITCH {
        ([0., TILE_PITCH, heading], finish::SCALE)
    } else {
        ([0., 0., heading], lining::SCALE)
    }
}

/// LARP_MANSION_GONE=w<seconds after the world began> takes the test house away
/// for good while the player and the camera stay, to look at its ground.
fn gone() -> bool {
    static AT: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    let at = AT.get_or_init(|| crate::shopgoto::moment(&super::switch("LARP_MANSION_GONE")?));
    at.is_some_and(|at| crate::shopgoto::due(at, 0))
}

/// House metres to the drawn frame. `site::Stand` puts that on the ground.
fn world(p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| p[i] + ORIGIN[i])
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Check {
    Floor,
    Door,
    Wall,
}

#[derive(Clone, Copy)]
struct Sample {
    at: [f32; 2],
    check: Check,
    level: usize,
    across: Option<(usize, f32)>,
}

// Short piers consist of tightly overlapping parallel panels. Prefer a
// broad face, but probe an end if both sides are buried in the pier.
fn exposed_face(panel: &walls::Panel, walls: &[walls::Panel]) -> Option<(usize, f32)> {
    let r = panel.footprint();
    let c = r.center();
    let normal = usize::from(panel.heading == 0.);
    for i in [normal, 1 - normal] {
        for side in [-1., 1.] {
            let face = (r.max[i] - r.min[i]) * 0.5 * side;
            let start = c[i] + face + 0.22 * side;
            let end = c[i] + face + 0.005 * side;
            if !walls.iter().any(|w| {
                let q = w.footprint();
                q.min[1 - i] <= c[1 - i]
                    && c[1 - i] <= q.max[1 - i]
                    && q.min[i] <= start.max(end)
                    && start.min(end) <= q.max[i]
            }) {
                return Some((i, face));
            }
        }
    }
    None
}

impl Sample {
    /// Lets a ray which begins in a wall of a model begin 5 cm before it
    /// instead. Its end stays. Returns how far it moved, or None if nothing is
    /// free there within 2 m, as in a corner of the house. A slab on edge beside
    /// a door is up to 1.6 m long.
    fn before(&mut self, model: &fabric::Fabric) -> Option<f32> {
        let Some((axis, face)) = self.across else {
            return Some(0.);
        };
        let mut free = |by: f32| {
            self.across = Some((axis, face + by * face.signum()));
            let from = self.ray()[0];
            !model.within(std::array::from_fn(|i| from[i] - ORIGIN[i]))
        };
        if free(0.) {
            return Some(0.);
        }
        let by = (1..=200).map(|n| n as f32 * 0.01).find(|&by| free(by))? + 0.05;
        free(by).then_some(by)
    }

    fn ray(&self) -> [[f32; 3]; 2] {
        let [x, y] = self.at;
        let z = self.level as f32 * WALL_HEIGHT;
        if let Some((axis, face)) = self.across {
            // The next deck hides the top of this wall. Cross the centre
            // of the panel at chest height, never the slab above.
            return [face + 0.22 * face.signum(), 0.].map(|offset| {
                let mut point = [x, y, z + 1.4];
                point[axis] += offset;
                world(point)
            });
        }
        let start = match self.check {
            Check::Floor => 0.03,
            Check::Door => 3.3,
            Check::Wall => 4.2,
        };
        [start, -0.3].map(|h| world([x, y, z + h]))
    }
}

struct Shell {
    /// Height of the entrance over the street, in metres.
    drop: f32,
    terms: budget::Terms,
    pieces: Vec<Extra>,
    furnishings: Vec<Vec<furnish::Piece>>,
    /// Wall tanks by floor and room, whether or not their set went in.
    tanks: Vec<(usize, usize, reef::Display)>,
    /// What the builders have to say about this house.
    notes: Vec<String>,
    slabs: usize,
    finishes: usize,
    lined: usize,
    caps: usize,
    probes: Vec<Sample>,
    /// Floors with open edges, as far as one sees them.
    decks: Vec<kerb::Deck>,
    /// The way a car takes into the garage.
    drive: Option<drive::Track>,
    /// The survey ends with shots at the glass.
    shoot: bool,
    /// Outside walls which stay closed against the choice of the player, by
    /// floor and room.
    closed: Vec<(usize, usize, choice::Side)>,
    street: Option<luxe::Street>,
    stair: Option<stair::Stair>,
    pair: Option<stair::pair::Pair>,
    climb: climb::Climb,
    /// Its solid parts, and the pieces which they stand for.
    fabric: fabric::Fabric,
}

impl Default for Shell {
    fn default() -> Self {
        Self {
            drop: site::Site::SURVEY.drop(),
            terms: budget::Terms::default(),
            pieces: Vec::new(),
            furnishings: Vec::new(),
            tanks: Vec::new(),
            notes: Vec::new(),
            slabs: 0,
            finishes: 0,
            lined: 0,
            caps: 0,
            probes: Vec::new(),
            decks: Vec::new(),
            drive: None,
            shoot: false,
            closed: Vec::new(),
            street: None,
            stair: None,
            pair: None,
            climb: climb::Climb::default(),
            fabric: fabric::Fabric::default(),
        }
    }
}

fn storey(
    plans: &[Plan],
    level: usize,
    trim_budget: Option<usize>,
    upper: Option<&[floor::Slab]>,
    broad: bool,
    terms: &budget::Terms,
) -> Result<Shell, &'static str> {
    let (plan, levels) = (&plans[level], plans.len());
    let floor = if level == 0 {
        floor::build(plan)
    } else if let Some(slabs) = upper {
        Some(slabs.to_vec())
    } else {
        floor::upper(plan.house)
    }
    .ok_or("unsupported foundation")?;
    let tiles = if broad {
        let along = if floor.first().is_some_and(|s| s.heading == 90.) {
            Axis::Y
        } else {
            Axis::X
        };
        let lines: Vec<_> = plan
            .walls
            .iter()
            .filter(|w| w.axis == along)
            .map(|w| w.at)
            .collect();
        finish::broad(&floor, &lines)
    } else {
        finish::build(&floor).map(|t| t.into_iter().map(|t| (t, finish::SCALE)).collect())
    }
    .ok_or("unsupported floor finish")?;
    let jamb::Deck { walls, mut caps } = if let Some(budget) = trim_budget {
        jamb::trial(plan, level, levels, budget)
    } else {
        walls::panels(plan).map(|walls| jamb::Deck {
            caps: jamb::build(plan, &walls),
            walls,
        })
    }
    .map_err(|e| {
        tracing::warn!("mansion trial: wall layout {e:?}");
        e.reason()
    })?;
    let n = floor.len() + tiles.len() + walls.len();
    if n > terms.most {
        return Err("structure exceeds inspection budget");
    }
    let mut panels = lining::build(plan).ok_or("unsupported wall finish")?;
    if n + panels.len() > terms.most {
        panels.clear();
    }
    // Each return uses two faces and two panels per face.
    if trim_budget.is_some() && n + panels.len() + caps.len() > terms.most {
        return Err("insufficient space for the complete trim");
    }
    caps.truncate((terms.most - n - panels.len()) / 4 * 4);
    let mut pieces = Vec::with_capacity(n + panels.len() + caps.len());
    let mut add = |model, mut at: [f32; 3], heading, tilt| {
        at[2] += level as f32 * WALL_HEIGHT;
        let piece = Extra {
            model,
            at: world(at),
            heading,
            tilt,
            nosnap: true,
            ..Extra::PLAIN
        };
        // sync_extras identifies pieces by (site, model, position).
        if piece.at.iter().any(|v| !v.is_finite())
            || pieces
                .iter()
                .any(|p: &Extra| p.model == model && p.at == piece.at)
        {
            return Err("invalid or duplicate part");
        }
        pieces.push(piece);
        Ok(())
    };
    for s in &floor {
        add(mm3(floor::MODEL), s.at, s.heading, floor::TILT)?;
    }
    for (tile, scale) in &tiles {
        let pitch = if *scale == finish::BROAD {
            BROAD_TILE_PITCH
        } else {
            TILE_PITCH
        };
        add(mm3(finish::MODEL), tile.at, tile.heading, pitch)?;
    }
    for w in &walls {
        add(mm3(w.model), w.at, w.heading, 0.)?;
    }
    for p in &panels {
        add(mm3(lining::MODEL), p.at, p.heading, 0.)?;
    }
    for p in &caps {
        add(mm3(jamb::MODEL), p.at, p.heading, p.face.tilt())?;
    }

    let mut probes = Vec::new();
    let mut support = |at: [f32; 2]| {
        // The wall can obscure a seam. Test its own collision separately.
        if !walls.iter().any(|w| {
            let r = w.footprint();
            (0..2).all(|i| at[i] >= r.min[i] - 0.01 && at[i] <= r.max[i] + 0.01)
        }) {
            probes.push(Sample {
                at,
                check: Check::Floor,
                level,
                across: None,
            });
        }
    };
    for slab in &floor {
        let rect = slab.floor;
        support(rect.center());
        // Paired checks, one on each side of every shared edge.
        for axis in 0..2 {
            let other = 1 - axis;
            if floor.iter().any(|b| {
                rect.max[axis] == b.floor.min[axis] && rect.min[other] == b.floor.min[other]
            }) {
                for offset in [-0.04, 0.04] {
                    let mut p = rect.center();
                    p[axis] = rect.max[axis] + offset;
                    support(p);
                }
            }
        }
    }
    let garage = (level == 0).then_some(plan.garage.floor);
    for area in std::iter::once(plan.house).chain(garage) {
        for x in [area.min[0] + 0.45, area.max[0] - 0.45] {
            for y in [area.min[1] + 0.45, area.max[1] - 0.45] {
                support([x, y]);
            }
        }
    }
    for room in &plan.rooms {
        support(room.floor.center());
    }
    if levels > 1 {
        support(LANDING.center());
    }
    if let Some(path) = plan.garage.path.filter(|_| level == 0) {
        support(path.center());
    }
    for door in &plan.doors {
        let along = match door.span.axis {
            Axis::X => 0,
            Axis::Y => 1,
        };
        for offset in [-0.35, 0., 0.35] {
            let mut at = door.span.center();
            at[along] += offset;
            probes.push(Sample {
                at,
                check: Check::Door,
                level,
                across: None,
            });
        }
    }
    for wall in &walls {
        probes.push(Sample {
            at: wall.footprint().center(),
            check: Check::Wall,
            level,
            across: if level + 1 < levels {
                Some(exposed_face(wall, &walls).ok_or("no exposed wall face for inspection")?)
            } else {
                None
            },
        });
    }
    let mut furnishings = Vec::new();
    let mut tanks = Vec::new();
    for (i, room) in plan.rooms.iter().enumerate() {
        if !terms.takes(Want::Room(level, i)) {
            continue;
        }
        let tank = if let Some(rooms) = &terms.rooms {
            let (tank, sets) = interior::furnish(rooms, plans, terms, [level, i], &walls);
            furnishings.extend(sets);
            tank
        } else {
            let tank = furnish::fitted_tank(plan, room, &walls, terms.tank(level, i));
            furnishings.extend(furnish::sized_set(plan, room, &walls, level, tank));
            tank
        };
        tanks.extend(tank.map(|d| (level, i, d)));
    }
    Ok(Shell {
        pieces,
        furnishings,
        tanks,
        slabs: floor.len(),
        finishes: tiles.len(),
        lined: panels.len(),
        caps: caps.len(),
        probes,
        ..Shell::default()
    })
}

/// Reserve every deck before allocating complete furniture sets, decorative
/// lining and sets of four jamb faces. Never split a display or bookcase.
#[cfg(test)]
fn build(plans: &[Plan]) -> Result<Shell, &'static str> {
    assemble(plans, false)
}

#[cfg(test)]
fn assemble(plans: &[Plan], trim: bool) -> Result<Shell, &'static str> {
    assemble_decks(plans, trim, None)
}

/// A finished house with everything in it, whatever it costs.
#[cfg(test)]
fn finished_stack(plans: &[Plan], _trim: bool) -> Result<Shell, &'static str> {
    house::whole(plans).map_err(|e| -> &'static str { e.leak() })
}

fn assemble_decks(
    plans: &[Plan],
    trim: bool,
    upper: Option<&[floor::Slab]>,
) -> Result<Shell, &'static str> {
    assemble_reserved(plans, trim, 0, |_| upper, budget::Terms::default())
}

// Cut each opening above its own incoming flight. Reserve both flights
// before assigning any space to furnishings or to decorative panels.
fn assemble_reserved<'a>(
    plans: &[Plan],
    trim: bool,
    reserved: usize,
    deck: impl Fn(usize) -> Option<&'a [floor::Slab]>,
    terms: budget::Terms,
) -> Result<Shell, &'static str> {
    let ground = plans.first().ok_or("no floors")?;
    // Both stair surveys exchange exact tiles around their openings, and the
    // single floor is a control. Every other stack uses the larger stone.
    let broad = plans.len() > 1 && (0..plans.len()).all(|level| deck(level).is_none());
    let mut floors = Vec::new();
    let mut spare = terms
        .most
        .checked_sub(reserved)
        .ok_or("no space for flights")?;
    for (level, plan) in plans.iter().enumerate() {
        if plan.house != ground.house {
            return Err("inconsistent floor plates");
        }
        let s = storey(plans, level, None, deck(level), broad, &terms)?;
        spare = spare
            .checked_sub(s.pieces.len() - s.lined - s.caps)
            .ok_or("complete stack exceeds inspection budget")?;
        floors.push(s);
    }
    let mut out = Shell::default();
    for s in &mut floors {
        out.tanks.append(&mut s.tanks);
        for set in s.furnishings.drain(..) {
            if set.len() <= spare {
                spare -= set.len();
                out.furnishings.push(set);
            }
        }
    }
    for (level, mut s) in floors.into_iter().enumerate() {
        let core = s.pieces.len() - s.lined - s.caps;
        // Resolve the optional doorway lining last. A smaller object
        // pool or a changed furniture fit keeps the original supports.
        if trim
            && level > 0
            && level + 1 == plans.len()
            && s.caps > 0
            && spare >= s.lined + s.caps + 4
            && let Ok(next) = storey(
                plans,
                level,
                Some(spare - s.lined),
                deck(level),
                broad,
                &terms,
            )
            && next.caps > s.caps
            && next.caps + next.lined <= spare
            && next.pieces.len() == core + s.lined + next.caps
            && next.lined == s.lined
            && next.slabs == s.slabs
            && next.finishes == s.finishes
            && s.probes
                .iter()
                .map(|p| p.check)
                .eq(next.probes.iter().map(|p| p.check))
        {
            let position = |f: &furnish::Piece| (f.prop.model, f.prop.at, f.prop.heading);
            if next.furnishings.iter().flatten().map(position).eq(out
                .furnishings
                .iter()
                .flatten()
                .filter(|p| p.level == level)
                .map(position))
            {
                s = next;
            }
        }
        if s.lined > spare {
            s.pieces.drain(core..core + s.lined);
            s.lined = 0;
        }
        spare -= s.lined;
        s.caps = s.caps.min(spare / 4 * 4);
        spare -= s.caps;
        s.pieces.truncate(core + s.lined + s.caps);
        out.pieces.extend(s.pieces);
        out.slabs += s.slabs;
        out.finishes += s.finishes;
        out.lined += s.lined;
        out.caps += s.caps;
        out.probes.extend(s.probes);
    }
    let most = terms.most;
    out.terms = terms;
    if reserved == 0 && deck(1).is_none() {
        oak::bedrooms(&mut out, plans, spare);
    }
    // Oak flooring can use the last slots. Count it before dressing any
    // table, preserving all required sets, jambs and reserved flights.
    let furniture = out.furnishings.iter().map(Vec::len).sum::<usize>();
    let mut available = most - reserved - out.pieces.len() - furniture;
    for set in &mut out.furnishings {
        if available == 0 || !out.terms.takes(Want::Bowls) {
            break;
        }
        if let Some(bowl) = furnish::centerpiece(set) {
            set.push(bowl);
            available -= 1;
        }
    }
    out.pieces
        .extend(out.furnishings.iter().flatten().map(|f| f.prop));
    Ok(out)
}

fn stair_requested(get: impl Fn(&str) -> Option<String>) -> Result<bool, &'static str> {
    let walking = get("LARP_MANSION_STAIR_WALK");
    let pair = get("LARP_MANSION_STAIR_PAIR");
    let round_trip = get("LARP_MANSION_STAIR_PAIR_WALK");
    if pair
        .as_ref()
        .is_some_and(|s| s != "1" || get("LARP_MANSION_STAIR").as_deref() != Some("1"))
    {
        return Err("expected the three-storey stair inspection");
    }
    if round_trip.is_some() || (pair.is_some() && walking.is_some()) {
        if pair.is_none()
            || walking.as_deref() != Some("1")
            || round_trip.as_deref() != Some("1")
            || get("LARP_WALK_TO") != Some(travel::route())
            || get("LARP_STRETCH").as_deref() != Some(PAIR_CAMERA)
            || get("LARP_PLACE_LOG").as_deref() != Some("w12-w173")
        {
            return Err("expected the complete two-flight route");
        }
    } else if let Some(value) = &walking {
        if value != "1"
            || get("LARP_MANSION_STAIR").as_deref() != Some("1")
            || get("LARP_WALK_TO").as_deref() != Some(FLIGHT_ROUTE)
            || get("LARP_STRETCH").as_deref() != Some(FLIGHT_CAMERA)
            || get("LARP_PLACE_LOG").as_deref() != Some("w12-w89")
        {
            return Err("expected the inspected stair walk route");
        }
    }
    if get("LARP_MANSION_STAIR").as_deref() != Some("1") {
        return Ok(false);
    }
    let view_count = if pair.is_some() { 8 } else { 6 };
    let views_only = get("LARP_STRETCH").is_some_and(|script| {
        let mut steps = script.split('|');
        steps.next_back() == Some("chaseoff@w70")
            && steps.clone().count() == view_count
            && steps.all(|step| step.starts_with("view:"))
    });
    if (walking.is_none() && (!views_only || get("LARP_WALK_TO").is_some()))
        || get("LARP_SHOP_GOTO").as_deref()
            != Some(if round_trip.is_some() {
                PAIR_TERRAIN
            } else {
                STAIR_TERRAIN
            })
        || [
            "LARP_MANSION_STACK",
            "LARP_MANSION_PREVIEW",
            "LARP_TEST_DND",
        ]
        .iter()
        .any(|k| get(k).as_deref() != Some("1"))
        || ["LARP_MANSION_TRIM", "LARP_INPUT_LIVE", "LARP_PROPERTY_WALK"]
            .iter()
            .any(|k| get(k).is_some())
    {
        return Err("stairs require the approved terrain visit");
    }
    Ok(true)
}

fn stair_piece(p: stair::Part) -> Extra {
    let base = if p.model == luxe::GLASS {
        luxe::guard_pane(p.heading)
    } else {
        Extra::PLAIN
    };
    Extra {
        model: mm3(p.model),
        at: world(p.at),
        heading: p.heading,
        tilt: p.tilt,
        nosnap: true,
        ..base
    }
}

fn stair_index(check: stair::Check) -> usize {
    use stair::Check::*;
    match check {
        Ground => 0,
        Upper => 1,
        Ramp => 2,
        Bridge => 3,
        Seam => 4,
        Headroom => 5,
        Guard => 6,
    }
}

fn assemble_stair(plans: &[Plan]) -> Result<Shell, &'static str> {
    let flight = stair::build(plans)?;
    let mut shell = assemble_decks(plans, false, Some(&flight.upper))?;
    let base = flight.budget(shell.pieces.len(), false, MAX_PIECES)?;
    let marble = tread::build(&flight, base, MAX_PIECES)?;
    // Preserve the original order and ownership of the complete inspected
    // shell, seven furnishings and nine stair parts. Append only the finish.
    for p in flight.parts.into_iter().chain(marble).map(stair_piece) {
        if !p.at.iter().all(|v| v.is_finite())
            || !p.heading.is_finite()
            || !p.tilt.is_finite()
            || shell
                .pieces
                .iter()
                .any(|q| p.model == q.model && p.at == q.at)
        {
            return Err("invalid or duplicate stair part");
        }
        shell.pieces.push(p);
    }
    let mut totals = [0; 7];
    for probe in &flight.probes {
        if !shell.pieces[..base].contains(&stair_piece(probe.owner)) {
            return Err("stair survey has an unstaged support");
        }
        totals[stair_index(probe.check)] += 1;
    }
    if totals != STAIR_COUNTS {
        return Err("unexpected stair survey coverage");
    }
    shell.stair = Some(flight);
    Ok(shell)
}

/// Exchange only the exact upper-deck finish instances. Keep the original
/// structural shell, furnishing order and complete Theater lining intact.
/// All replacements occupy the end of the list for the survey pivot check.
fn pair_finishes(route: &stair::pair::Pair, shell: &mut Shell) -> Result<(), &'static str> {
    use stair::pair;
    let mut old = Vec::with_capacity(pair::REPLACEMENTS);
    let mut next = Vec::with_capacity(pair::REPLACEMENTS);
    for flight in &route.flights {
        let place = |tile: finish::Tile, tilt| {
            let [x, y, z] = tile.at;
            Extra {
                model: mm3(finish::MODEL),
                at: world([x, y, z + flight.exit[2]]),
                heading: tile.heading,
                tilt,
                nosnap: true,
                ..Extra::PLAIN
            }
        };
        let original = finish::build(&flight.upper).ok_or("missing paired floor finish")?;
        old.extend(original.into_iter().map(|p| place(p, TILE_PITCH)));
        next.extend(pair::tiles(flight)?.map(|p| place(p, WIDE_TILE_PITCH)));
    }
    next.extend(route.backing()?.map(stair_piece));
    if old.len() != pair::REPLACEMENTS
        || next.len() != old.len()
        || old.iter().enumerate().any(|(i, q)| {
            old[..i].contains(q) || shell.pieces.iter().filter(|p| *p == q).count() != 1
        })
        || next.iter().enumerate().any(|(i, q)| {
            !q.at.iter().all(|v| v.is_finite())
                || !q.heading.is_finite()
                || !q.tilt.is_finite()
                || shell
                    .pieces
                    .iter()
                    .chain(&next[..i])
                    .any(|p| p.model == q.model && p.at == q.at)
        })
    {
        return Err("invalid or incomplete paired finishes");
    }
    shell.pieces.retain(|p| !old.contains(p));
    // These 22 decorative faces remain part of the 36 finishes.
    shell.pieces.extend(next);
    Ok(())
}

/// The two-flight camera survey must keep both flights, their respective
/// cut-outs, the middle transfer and all furnishings as a single assembly.
fn assemble_pair(plans: &[Plan]) -> Result<Shell, &'static str> {
    use stair::pair;
    let route = pair::build(plans)?;
    let mut shell = assemble_reserved(
        plans,
        false,
        pair::PARTS,
        |level| {
            level
                .checked_sub(1)
                .and_then(|i| route.flights.get(i))
                .map(|s| s.upper.as_slice())
        },
        budget::Terms::default(),
    )?;
    let total = route.budget(shell.pieces.len(), MAX_PIECES)?;
    if (shell.slabs, shell.finishes, shell.lined, shell.caps) != (28, 36, 14, 0)
        || shell.furnishings.iter().map(Vec::len).collect::<Vec<_>>() != [5, 5]
    {
        return Err("unexpected three-storey shell");
    }
    for part in route.parts().map(stair_piece) {
        if !part.at.into_iter().all(f32::is_finite)
            || !part.heading.is_finite()
            || !part.tilt.is_finite()
            || shell
                .pieces
                .iter()
                .any(|p| p.model == part.model && p.at == part.at)
        {
            return Err("invalid or duplicate flight part");
        }
        shell.pieces.push(part);
    }
    pair_finishes(&route, &mut shell)?;
    let mut totals = [0; 7];
    for p in route.probes() {
        if !shell.pieces[..total - pair::REPLACEMENTS].contains(&stair_piece(p.owner)) {
            return Err("unsupported transfer or flight contact");
        }
        totals[stair_index(p.check)] += 1;
    }
    if totals != pair::COUNTS || shell.pieces.len() != total {
        return Err("incomplete three-storey survey");
    }
    shell.pair = Some(route);
    Ok(shell)
}

fn stair_hit(
    probe: &stair::Probe,
    hit: Option<([u64; 2], [f32; 3])>,
    props: &[Prop],
    now: u64,
) -> bool {
    let Some((entity, point)) = hit else {
        return false;
    };
    let owner = stair_piece(probe.owner);
    entity[0] != 0
        && probe.accepts(std::array::from_fn(|i| point[i] - ORIGIN[i]))
        && props.iter().any(|p| {
            p.entity == entity
                && p.extra == Some(KEY)
                && p.until > now
                && p.state == PropState::Made
                && p.nosnap
                && p.model == owner.model
                && p.at == owner.at
                && p.heading == owner.heading
                && p.tilt == owner.tilt
        })
}

fn fits(pool: Option<(i32, u32)>, n: usize) -> bool {
    n <= MAX_PIECES && available(pool, n)
}
fn fits_closed(pool: Option<(i32, u32)>, n: usize) -> bool {
    n <= MAX_CLOSED && available(pool, n)
}
/// Entries of the script table which the rooms leave to the game.
pub(super) fn reserve() -> i32 {
    models::Most::asked(super::switch).reserve()
}
fn fits_pair(pool: Option<(i32, u32)>, n: usize) -> bool {
    n == style::TOTAL && available(pool, n)
}
fn available(pool: Option<(i32, u32)>, n: usize) -> bool {
    pool.is_some_and(|(used, cap)| {
        used >= 0 && used as u64 + n as u64 + super::RESERVE_FOR_GAME as u64 <= u64::from(cap)
    })
}

#[derive(Default, Clone, Copy)]
struct Checks {
    total: [usize; 3],
    passed: [usize; 3],
}

struct Survey {
    probes: Vec<Sample>,
    stair_probes: Vec<stair::Probe>,
    stair_passed: [usize; 7],
    /// Slopes and guards of the stairs, which are not shown.
    unseen: Vec<Extra>,
    kerbs: Vec<kerb::Kerb>,
    kerbs_passed: usize,
    feet: Vec<kerb::Foot>,
    /// How level each floor is.
    floors: Vec<(&'static str, kerb::Level)>,
    drive: Option<drive::Track>,
    ruts: Vec<drive::Rut>,
    /// What the looks down on the drive hit, and whose it was. The ground is
    /// nobody's.
    driven: Vec<Option<([u64; 2], [f32; 3])>>,
    glass: Vec<Extra>,
    looks: Vec<panes::Look>,
    /// What the looks at the glass hit.
    looked: Vec<Option<[f32; 3]>>,
    pair: bool,
    front: Option<facade::Front>,
    /// The models of the floors, if the house has any.
    shells: Vec<Extra>,
    bound_parts: Vec<Extra>,
    bound_owners: Vec<[u64; 2]>,
    furnishings: Vec<furnish::Piece>,
    count: usize,
    deadline: u64,
    ready_since: Option<u64>,
    cursor: usize,
    levels: Vec<Checks>,
}

impl Survey {
    /// The log lines about the way into the garage and about the glass.
    fn tell_ways_and_glass(&self, model: impl Fn([u64; 2]) -> u64) {
        let hits = self.driven.iter().map(|d| d.map(|h| h.1));
        let found: Vec<_> = self.ruts.iter().copied().zip(hits).collect();
        let hit = |at: [f32; 2]| {
            let i = self.ruts.iter().position(|r| r.at == at)?;
            let id = self.driven[i]?.0;
            Some(if id[0] == 0 {
                "the ground".to_owned()
            } else {
                format!("an object {:08x}", model(id))
            })
        };
        for bay in found.chunk_by(|a, b| a.0.bay == b.0.bay) {
            let Some(track) = &self.drive else { break };
            let passed = track.passed(bay);
            let what = if passed.good() {
                "drive"
            } else {
                "missed drive"
            };
            tracing::info!(
                "mansion trial: {what} to door {} {}, there on {}",
                bay[0].0.bay + 1,
                passed.line(),
                hit(passed.at()).unwrap_or_default()
            );
            if !passed.good() {
                // From the ground into the garage, to see what stands there.
                let way: Vec<_> = bay
                    .iter()
                    .map(|(r, h)| match h {
                        Some(h) => format!("{:.1}:{:.0}", r.at[1], (h[2] - ORIGIN[2]) * 100.),
                        None => format!("{:.1}:open", r.at[1]),
                    })
                    .collect();
                tracing::info!(
                    "mansion trial: heights to door {} in cm: {}",
                    bay[0].0.bay + 1,
                    way.join(" ")
                );
            }
        }
        let hits = self.looked.iter().copied();
        let found: Vec<_> = self.looks.iter().copied().zip(hits).collect();
        for line in panes::amiss(&found).take(20) {
            tracing::info!("mansion trial: glass: {line}");
        }
        for one in found.chunk_by(|a, b| a.0.pane == b.0.pane) {
            let p = &self.glass[one[0].0.pane];
            if p.scale > 1.6 {
                let at: [f32; 3] = std::array::from_fn(|i| p.at[i] - ORIGIN[i]);
                let line = panes::told(one).1;
                let (n, k) = (one[0].0.pane + 1, p.scale);
                tracing::info!("mansion trial: pane {n} at {at:.2?}, scale {k:.2}: {line}");
            }
        }
        let (good, line) = panes::told(&found);
        let what = if good { "glass" } else { "missed glass" };
        tracing::info!("mansion trial: {what} of {} panes {line}", self.glass.len());
    }
}

#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Phase {
    #[default]
    Survey,
    Ready,
    Foot,
    Ascending,
    Descending,
    Rejected,
}

#[derive(Default)]
struct Flight {
    phase: Phase,
    // Keep the identity of the exact set which passed the current survey.
    owners: Vec<[u64; 2]>,
    ped: [u64; 2],
    rest: Option<(u64, [f32; 3])>,
    last: u64,
    previous: [f32; 3],
    foot: Option<stair::Probe>,
    trip: Option<travel::Travel>,
    reported: bool,
}

fn flight_passed(levels: &[Checks], stairs: [usize; 7], furniture: usize, count: usize) -> bool {
    count == STAIR_TOTAL
        && furniture == 7
        && stairs == STAIR_COUNTS
        && levels.len() == 2
        && levels
            .iter()
            .zip([[53, 18, 33], [21, 6, 44]])
            .all(|(c, n)| c.total == n && c.passed == n)
}

fn pair_passed(levels: &[Checks], stairs: [usize; 7], furniture: usize, count: usize) -> bool {
    count == style::TOTAL
        && furniture == 10
        && stairs == stair::pair::COUNTS
        && levels.len() == 3
        && levels
            .iter()
            .zip([[53, 18, 33], [24, 3, 26], [24, 3, 34]])
            .all(|(c, n)| c.total == n && c.passed == n)
}

fn entry_probe(probes: &[stair::Probe], pair: bool) -> Option<stair::Probe> {
    let foot = [if pair { -1.60 } else { 1.60 }, 10.35, 0.];
    probes
        .iter()
        .find(|p| p.check == stair::Check::Ground && p.expected == foot)
        .copied()
}

fn active_part(p: &Prop, now: u64) -> bool {
    p.extra == Some(KEY) && p.until > now && p.state == PropState::Made
}

// Bind every required piece to one distinct live identity at the start
// of the survey, including the collision-disabled treads and facings.
fn stair_owners(planned: &[Extra], props: &[Prop], now: u64) -> Option<Vec<[u64; 2]>> {
    assembly_owners(planned, props, now, STAIR_TOTAL)
}

fn assembly_owners(
    planned: &[Extra],
    props: &[Prop],
    now: u64,
    expected: usize,
) -> Option<Vec<[u64; 2]>> {
    if planned.len() != expected {
        return None;
    }
    let mut waiting = planned.to_vec();
    let mut owners = Vec::with_capacity(expected);
    for p in props.iter().filter(|p| active_part(p, now)) {
        if p.entity[0] == 0 || owners.contains(&p.entity) {
            return None;
        }
        let i = waiting.iter().position(|q| {
            q.model == p.model
                && q.at == p.at
                && q.nosnap == p.nosnap
                && q.heading == p.heading
                && q.tilt == p.tilt
        })?;
        waiting.swap_remove(i);
        owners.push(p.entity);
    }
    waiting.is_empty().then_some(owners)
}

fn same_parts(owners: &[[u64; 2]], props: &[Prop], now: u64) -> bool {
    unchanged(owners, props, now, STAIR_TOTAL)
}

fn unchanged(owners: &[[u64; 2]], props: &[Prop], now: u64, expected: usize) -> bool {
    owners.len() == expected
        && props
            .iter()
            .filter(|p| active_part(p, now))
            .map(|p| p.entity)
            .eq(owners.iter().copied())
}

impl Flight {
    fn intact(&self, props: &[Prop], now: u64) -> bool {
        if self.trip.is_some() {
            unchanged(&self.owners, props, now, style::TOTAL)
        } else {
            same_parts(&self.owners, props, now)
        }
    }

    fn until(&self) -> u64 {
        if self.trip.is_some() { 160_000 } else { 76_000 }
    }

    fn reject(&mut self) {
        if self.phase != Phase::Rejected {
            tracing::warn!("mansion trial: rejected stair walk in {:?}", self.phase);
            self.phase = Phase::Rejected;
        }
    }

    fn observe(&mut self, at: [f32; 3], world: u64) {
        if world < 39_000 || world >= self.until() {
            return;
        }
        if let Some(trip) = &mut self.trip {
            if self.phase != Phase::Foot || !trip.observe(world, at) {
                tracing::warn!(
                    "mansion trial: paired position {at:?} after {:?} (world {world})",
                    self.previous
                );
                self.reject();
                return;
            }
            self.previous = at;
            if world >= 156_000 {
                if !trip.complete(world) || (!self.reported && world >= 157_000) {
                    self.reject();
                } else if !self.reported {
                    self.reported = true;
                    tracing::info!("mansion trial: paired round trip complete (world {world})");
                }
            }
            return;
        }
        let goal = match self.phase {
            Phase::Foot | Phase::Descending => FOOT,
            Phase::Ascending => TOP,
            _ => return,
        };
        let expected = 118.02 + ((5562.33689 - at[1]) * (4. / 5.98689)).clamp(0., 4.);
        let step = super::dist(self.previous, at);
        let dt = world.saturating_sub(self.last);
        if !at.iter().all(|v| v.is_finite())
            || (at[0] - FOOT[0]).abs() > 0.30
            || (at[2] - expected).abs() > 0.35
            || !(TOP[1] - 0.70..=FOOT[1] + 0.70).contains(&at[1])
            || (self.last != 0
                && (world < self.last || dt > 500 || step > 0.85 || step > 5.7 * dt as f32 / 1000.))
        {
            self.reject();
            return;
        }
        self.last = world;
        self.previous = at;
        let on_deck = if goal == FOOT {
            at[1] >= 5562.33689 + 0.45
        } else {
            at[1] <= 5556.35 - 0.45
        };
        if !on_deck || super::dist(at, goal) > 0.70 {
            self.rest = None;
        } else if self
            .rest
            .is_none_or(|(_, anchor)| super::dist(at, anchor) > 0.15)
        {
            self.rest = Some((world, at));
        }
    }

    fn permit(&mut self, label: &str, to: [f32; 3], world: u64) -> bool {
        if let Some(trip) = &mut self.trip {
            return self.phase == Phase::Foot && trip.permit(label, to, world);
        }
        if self.last != world || !self.rest.is_some_and(|(start, _)| world >= start + 1500) {
            return false;
        }
        self.phase = match (self.phase, label, world) {
            (Phase::Foot, "ascend", 44_000..=44_999) if to == TOP => Phase::Ascending,
            (Phase::Ascending, "descend", 59_000..=59_999) if to == FOOT => Phase::Descending,
            _ => return false,
        };
        self.rest = None;
        true
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Turn {
    /// Only the hidden walls upstairs, with the whole batch to themselves.
    Front,
    Survey {
        end: usize,
        finish: bool,
    },
}

// One batch per tick. The hidden walls of the outside come after the last
// batch of the open survey.
fn turn(cursor: usize, total: usize, front: bool) -> Turn {
    if cursor == total && front {
        return Turn::Front;
    }
    let end = (cursor + BATCH).min(total);
    Turn::Survey {
        end,
        finish: end == total && !front,
    }
}

/// Milliseconds an inspection of so many rays takes. The objects of the wide
/// house stood still after 5.5 s in HomeScout 20261222-122112-787.
#[cfg(test)]
fn lasts(checks: usize) -> u64 {
    8_000 + checks.div_ceil(BATCH) as u64 * 115
}

unsafe fn show_part(image: usize, [a, b]: [u64; 2], show: bool) {
    unsafe { super::call(image + super::SET_ENTITY_VISIBLE, &[a, b, show as u64]) };
}

/// What an inspection asks the title. A test answers in its place.
trait Eyes {
    /// What a ray in the world meets first, and where. The ground is the
    /// object 0.
    fn strike(&self, from: [f32; 3], to: [f32; 3]) -> Option<([u64; 2], [f32; 3])>;
    /// Where an object is.
    fn place(&self, id: [u64; 2]) -> [f32; 3];
    fn model(&self, id: [u64; 2]) -> u64;
    /// Shows or hides an object if it is still there.
    fn show(&self, id: [u64; 2], show: bool);
}

/// The title itself.
struct Native(usize);

impl Native {
    /// # Safety
    /// It may be used only on the current room maker's script thread, and
    /// `image` is where the title was loaded.
    unsafe fn new(image: usize) -> Self {
        Self(image)
    }
}

// SAFETY of all calls: by the contract of `Native::new`.
impl Eyes for Native {
    fn strike(&self, from: [f32; 3], to: [f32; 3]) -> Option<([u64; 2], [f32; 3])> {
        unsafe { building::strike(self.0, from, to) }
    }

    fn place(&self, [a, b]: [u64; 2]) -> [f32; 3] {
        let at = unsafe { super::call(self.0 + super::GET_ENTITY_COORDS, &[a, b, 1]) };
        super::unplace(&at)
    }

    fn model(&self, id: [u64; 2]) -> u64 {
        unsafe { super::call(self.0 + super::GET_ENTITY_MODEL, &id)[0] & 0xffff_ffff }
    }

    fn show(&self, id: [u64; 2], show: bool) {
        unsafe {
            if super::call(self.0 + super::DOES_ENTITY_EXIST, &id)[0] & 255 != 0 {
                show_part(self.0, id, show);
            }
        }
    }
}

// Bring back any wall upstairs which is still there. The rest of the
// inspection carries on, or ends, with the original closed front.
fn reopen(eyes: &impl Eyes, front: &mut Option<facade::Front>) {
    if let Some(front) = front {
        front.restore(|id, show| eyes.show(id, show));
    }
}

struct Loading {
    house: house::House,
    floors: Vec<models::Floor>,
    since: u64,
}

/// A house with its models written. Five floors take seconds, so this is not
/// done on the script thread. A survey never builds of single parts instead,
/// for that would look like one of the models.
type Planned = Result<(house::House, Vec<models::Floor>), String>;

fn planned(
    plans: &[Plan],
    choices: house::Choices,
    site: site::Site,
    caps: house::Caps,
    title: &dyn models::Title,
) -> Planned {
    let start = std::time::Instant::now();
    let house = house::resolve(plans, choices, site, caps)?;
    let done = start.elapsed().as_millis();
    let floors = models::write(&house, title, false)?;
    tracing::info!(
        "mansion trial: planned in {done} ms, {} floors written in {} ms, {} objects of {}, {} lamps of {}",
        floors.len(),
        start.elapsed().as_millis() - done,
        house.objects(true),
        caps.most.objects,
        house.lights.len(),
        caps.most.lamps
    );
    Ok((house, floors))
}

#[derive(Default)]
pub(super) struct Trial {
    staged: site::Staged,
    generation: Option<u64>,
    survey: Option<Survey>,
    /// The models of the floors, for as long as the house stands.
    floors: Option<models::Watch>,
    /// They do not stand or carry nobody, and the house has to be planned again.
    refused: bool,
    /// Why, and the models of the floors which are the reason.
    fault: Option<(String, Vec<u64>)>,
    /// For a survey, as in shophouse.rs: what makes models, and the house whose
    /// models the title is loading.
    title: files::Found,
    loading: Option<Loading>,
    /// A house of models before that.
    plan: Option<std::thread::JoinHandle<Planned>>,
    /// Houses it was given so far.
    houses: u32,
    /// The lamps of the house until its checks are over.
    lamps: Vec<lights::Light>,
    checked_levels: usize,
    /// Both ends of every flight of the house.
    climbs: Vec<[[f32; 3]; 2]>,
    /// Follows the camera on a test walk.
    lens: Option<lens::Lens>,
    stair_mode: bool,
    flight: Option<Flight>,
    /// Stands in place of a house.
    bench: Option<bench::Bench>,
    ground: plot::Ground,
    /// Objects of the house.
    count: usize,
    /// Every object has to stand, and no ray looks at the floors and walls.
    trusted: bool,
    /// Walls behind windows that stop the player and are not to be seen, as
    /// they were asked for, and the objects that are hidden by now.
    walls: Vec<Extra>,
    veiled: Vec<[u64; 2]>,
    sizes: super::piecesize::Sizes,
    /// When the lamps with a light of their own were last put out.
    dimmed: u64,
    /// Where the player was in the last pass.
    player: [f32; 3],
    shots: Option<shots::Shots>,
}

impl Trial {
    pub(super) fn requested() -> Option<Self> {
        (super::switch("LARP_MANSION_PREVIEW").as_deref() == Some("1")
            && super::switch("LARP_TEST_DND").as_deref() == Some("1"))
        .then(Self::default)
    }

    /// Whether the next house may have models. A run which compares both kinds
    /// from the same places sets `LARP_ONE_MODEL_FROM=2`: the first house is of
    /// single parts, and the one after the player has come back has models.
    pub(super) fn models_next(&self) -> bool {
        let from = super::switch("LARP_ONE_MODEL_FROM").and_then(|v| v.parse().ok());
        self.houses + 1 >= from.unwrap_or(1)
    }

    /// A point of the drawing as the test house stands, and the heading of
    /// the house; none while there is no house or its checks still look for
    /// what is in the way.
    pub(super) fn stood(&self, drawn: [f32; 3]) -> Option<([f32; 3], f32)> {
        self.generation
            .filter(|_| self.count > 0 && self.survey.is_none())?;
        let stand = self.staged.stand();
        Some((stand.point(world(drawn)), stand.site.yaw))
    }

    pub(super) fn leave(&mut self) {
        if self.generation.take().is_some() {
            self.ground.clear(false);
            lights::clear();
            self.lamps.clear();
            self.survey = None;
            self.floors = None;
            (self.refused, self.fault) = (false, None);
            self.loading = None;
            self.plan = None;
            self.shots = None;
            self.checked_levels = 0;
            self.climbs.clear();
            self.stair_mode = false;
            self.flight = None;
            self.bench = None;
            set_site_extras(KEY, Vec::new());
            set_site(KEY, self.staged.stand().site.floor, 0.);
            grass::want(Vec::new());
            self.staged = site::Staged::default();
            self.sizes = Default::default();
            tracing::info!("mansion trial: released");
        }
    }

    /// A test walk begins.
    pub(super) fn walk_begins(&mut self, name: &str) {
        let last = self.lens.as_mut().and_then(|l| l.next(name));
        if let Some(line) = last {
            tracing::info!("mansion trial: {line}");
        }
    }

    /// Where the camera is during a test walk.
    ///
    /// # Safety
    /// As `call`, on the script thread.
    pub(super) unsafe fn follow(&mut self, image: usize, player: [f32; 3], now: u64) {
        let seen = self.lens.as_mut();
        let seen = seen.and_then(|l| unsafe { l.look(image, player, now) });
        if let Some(line) = seen {
            tracing::info!("mansion trial: {line}");
        }
    }

    /// The world pathfinder cannot route to an upstairs floor assembled
    /// from props. Use a native pedestrian task on an inspected straight
    /// test route only. Never change the player's position or velocity.
    pub(super) unsafe fn walk_storey(
        &self,
        image: usize,
        ped: [u64; 2],
        at: [f32; 3],
        to: [f32; 3],
    ) {
        if image + GO_STRAIGHT == 0
            || self.generation != Some(crate::modsave::generation())
            || !self.can_walk(at, to)
        {
            tracing::warn!("mansion trial: no inspected level for walk");
            return;
        }
        // A flight is 9 m long.
        let limit = if (at[2] - to[2]).abs() > 1. {
            15_000
        } else {
            10_000
        };
        unsafe { Self::direct(image, ped, to, limit) };
    }

    /// Straight to a place at a walk, without a way around anything.
    pub(super) unsafe fn direct(image: usize, ped: [u64; 2], to: [f32; 3], timeout: u64) {
        let [xy, z] = super::place(to);
        let pace = u64::from(1.0f32.to_bits()) | (timeout << 32);
        unsafe {
            super::call(
                image + GO_STRAIGHT,
                &[
                    ped[0],
                    ped[1],
                    xy,
                    z,
                    pace,
                    1,
                    u64::from(40_000f32.to_bits()),
                    0,
                    0,
                    0,
                    0,
                    0,
                ],
            );
        }
        tracing::info!("mansion trial: direct pedestrian task");
    }

    // Only the maker thread, once in the scheduled window. No automatic
    // GOTO to a prop deck, no placement from a stale or partial survey.
    pub(super) unsafe fn arrive_flight(
        &mut self,
        image: usize,
        ped: [u64; 2],
        pos: [f32; 3],
        props: &[Prop],
        now: u64,
        world_ms: u64,
    ) {
        let Some(f) = &mut self.flight else { return };
        if world_ms < 37_000 || !matches!(f.phase, Phase::Survey | Phase::Ready) {
            return;
        }
        if world_ms >= 38_000
            || f.phase != Phase::Ready
            || self.survey.is_some()
            || !crate::modsave::ready()
            || self.generation != Some(crate::modsave::generation())
            || !f.intact(props, now)
            || f.trip.is_some()
                != (super::switch("LARP_MANSION_STAIR_PAIR_WALK").as_deref() == Some("1"))
            || ped[0] == 0
            || !pos.iter().all(|v| v.is_finite())
            || (pos[0] + 4246.5).abs() > 1.
            || (pos[1] - 5555.).abs() > 1.
            || (pos[2] - 109.15).abs() > 0.5
            || image + super::REQUEST_COLLISION_AT_COORD == 0
            || image + super::SET_ENTITY_COORDS == 0
            || image + super::SET_ENTITY_HEADING == 0
            || (f.trip.is_some() && image + super::GET_ENTITY_HEADING == 0)
            || image + super::DOES_ENTITY_EXIST == 0
            || image + GO_STRAIGHT == 0
            || super::switch("LARP_MANSION_STAIR_WALK").as_deref() != Some("1")
            || stair_requested(super::switch) != Ok(true)
        {
            f.reject();
            return;
        }
        let Some(probe) = f.foot.as_ref() else {
            f.reject();
            return;
        };
        let hit = unsafe { building::contact(image, world(probe.from), world(probe.to)) };
        if !stair_hit(probe, hit, &self.staged.seen(props), now)
            || !f
                .owners
                .iter()
                .all(|e| unsafe { super::call(image + super::DOES_ENTITY_EXIST, e)[0] & 255 != 0 })
        {
            f.reject();
            return;
        }
        // Don't spin the actor 180 degrees in the same frame as a
        // vertical move. Let the first native walk turn toward the stairs.
        let (entry, heading, ground) = if f.trip.is_some() {
            let angle = unsafe { super::call(image + super::GET_ENTITY_HEADING, &ped) };
            let heading = f32::from_bits(angle[0] as u32);
            if !heading.is_finite() {
                f.reject();
                return;
            }
            tracing::info!("mansion trial: preserving arrival heading {heading:.3}");
            // put uses SET_ENTITY_COORDS, which adds the character's
            // pivot height. Start just above the surveyed contact rather
            // than adding that height a second time before the walk.
            (travel::ENTRY, heading, world(probe.expected)[2] + 0.05)
        } else {
            (FOOT, std::f32::consts::PI, 118.10)
        };
        f.phase = Phase::Foot;
        f.ped = ped;
        unsafe { super::put(image, ped, [entry[0], entry[1], ground, heading]) };
        if f.trip.is_some() && image + super::GET_ENTITY_COORDS != 0 {
            let at = unsafe {
                super::unplace(&super::call(
                    image + super::GET_ENTITY_COORDS,
                    &[ped[0], ped[1], 1],
                ))
            };
            tracing::info!(
                "mansion trial: paired placement z {ground:.3} immediate {:.3}",
                at[2]
            );
        }
        tracing::info!("mansion trial: stair arrival on level 1 (world {world_ms})");
    }

    pub(super) fn observe_flight(
        &mut self,
        ped: [u64; 2],
        at: [f32; 3],
        props: &[Prop],
        now: u64,
        world: u64,
    ) {
        let Some(f) = &mut self.flight else { return };
        if !matches!(f.phase, Phase::Foot | Phase::Ascending | Phase::Descending)
            || world >= f.until()
        {
            return;
        }
        if f.ped != ped
            || !crate::modsave::ready()
            || self.generation != Some(crate::modsave::generation())
            || !f.intact(props, now)
        {
            f.reject();
            return;
        }
        f.observe(at, world);
    }

    // The caller samples the current position before dispatching this step.
    // Never fall back to either general-purpose pedestrian task on rejection.
    pub(super) unsafe fn walk_flight(
        &mut self,
        image: usize,
        ped: [u64; 2],
        label: &str,
        to: [f32; 3],
        world: u64,
    ) {
        if let Some(f) = &mut self.flight {
            if image + GO_STRAIGHT != 0
                && f.ped == ped
                && crate::modsave::ready()
                && self.generation == Some(crate::modsave::generation())
                && (f.trip.is_none()
                    || (image + super::DOES_ENTITY_EXIST != 0
                        && f.owners.iter().all(|e| unsafe {
                            super::call(image + super::DOES_ENTITY_EXIST, e)[0] & 255 != 0
                        })))
                && f.permit(label, to, world)
            {
                // Native stopping distance affects only the task target. Both
                // the measured route and the approval gate use unadjusted stops.
                let aim = if f.trip.is_some() {
                    travel::aim(f.previous, to)
                } else {
                    to
                };
                unsafe { Self::direct(image, ped, aim, 12_000) };
                return;
            }
            f.reject();
        }
        tracing::warn!("mansion trial: rejected stair walk task");
    }

    fn can_walk(&self, at: [f32; 3], to: [f32; 3]) -> bool {
        let checked = !self.stair_mode && self.checked_levels > 1;
        let near = |a, b| super::dist(a, b) < 1.;
        let climbs = |[foot, head]: &[[f32; 3]; 2]| {
            near(at, *foot) && near(to, *head) || near(at, *head) && near(to, *foot)
        };
        if checked && self.climbs.iter().any(climbs) {
            return true;
        }
        checked
            && super::dist(at, to) <= 12.
            && (0..self.checked_levels).any(|i| {
                let centre = world([0., 0., 1.05 + i as f32 * WALL_HEIGHT]);
                [at, to].iter().all(|p| {
                    (p[2] - centre[2]).abs() < 0.35
                        && (0..2).all(|j| (p[j] - centre[j]).abs() <= 80.)
                })
            })
    }

    pub(super) fn visit(&mut self, image: usize, pos: [f32; 3], now: u64) {
        self.player = pos;
        let generation = crate::modsave::generation();
        let Some(site) = self.ground.site() else {
            return;
        };
        let distance = super::dist(pos, site.floor);
        if !distance.is_finite()
            || distance > 110.
            || !crate::modsave::ready()
            || self.generation.is_some_and(|g| g != generation)
            || gone()
        {
            self.leave();
            return;
        }
        if distance > 70. {
            return;
        }
        let title = files::found(&mut self.title);
        let works = title.as_ref().map_or(Ok(true), |t| t.ready());
        let alone = models::alone(super::switch);
        let title = title.filter(|_| alone || self.models_next() || self.loading.is_some());
        let patience = match title {
            Some(_) => TALL_PATIENCE,
            None => PATIENCE,
        };
        if let Some(plan) = self.plan.take_if(|p| p.is_finished()) {
            let done = plan.join().unwrap_or_else(|_| Err("a fault".into()));
            let pool = super::script_pool(image);
            let most = models::Most::asked(super::switch);
            let fits = |h: &house::House| most.fits(pool, h.objects(true));
            let fits = done.and_then(|(house, floors)| match &title {
                Some(t) if fits(&house) => {
                    let room = models::room(&floors, &**t).map_err(String::from);
                    room.map(|()| (house, floors))
                }
                Some(_) => Err(format!("no room for its objects in {pool:?}")),
                None => Err("no model is wanted any more".into()),
            });
            match fits {
                Ok((house, floors)) => {
                    let since = now;
                    self.loading = Some(Loading {
                        house,
                        floors,
                        since,
                    });
                }
                Err(why) => tracing::warn!("mansion trial: rejected {why}"),
            }
        }
        if let (Some(l), Some(title)) = (&self.loading, &title) {
            match models::known(&l.floors, &**title, l.since, now) {
                None => return,
                Some(Err(why)) => tracing::warn!("mansion trial: rejected {why}"),
                Some(Ok(())) => {
                    if let Some(l) = self.loading.take() {
                        self.stage(l.house, l.floors, false, 120., patience, now);
                    }
                }
            }
            self.loading = None;
        }
        if self.generation.is_some() {
            lights::refresh(pos);
            return;
        }
        if alone && title.is_none() {
            // Without an answer the folder of the saves is not known yet.
            if self.title.is_some() {
                tracing::warn!("mansion trial: rejected, no models and no single parts wanted");
                self.generation = Some(generation);
            }
            return;
        }
        match works {
            Ok(true) => {}
            _ if title.is_none() => {}
            Ok(false) => return,
            Err(why) => {
                tracing::warn!("mansion trial: rejected {why}");
                self.generation = Some(generation);
                return;
            }
        }
        self.generation = Some(generation);
        if image + super::SET_OBJECT_SCALE == 0
            || image + super::GET_ENTITY_COORDS == 0
            || image + COLLISION == 0
            || image + super::SET_ENTITY_ROTATION == 0
            || image + super::LOS_PROBE == 0
            || image + super::SHAPE_RESULT == 0
        {
            tracing::warn!("mansion trial: missing scale or collision support");
            return;
        }
        if super::switch("LARP_MANSION_STAIR_PROBE").as_deref() == Some("1") {
            match bench::Bench::new(now) {
                Ok(bench) if fits_closed(super::script_pool(image), bench.pieces().len()) => {
                    tracing::info!("stair probe: staged {} pieces", bench.pieces().len());
                    set_site(KEY, site.floor, 120.);
                    set_site_extras(KEY, bench.pieces());
                    self.bench = Some(bench);
                }
                Ok(_) => tracing::warn!("stair probe: no room for its pieces"),
                Err(e) => tracing::warn!("stair probe: {e}"),
            }
            return;
        }
        let stack = super::switch("LARP_MANSION_STACK").as_deref() == Some("1");
        self.stair_mode = match stair_requested(super::switch) {
            Ok(value) => value,
            Err(reason) => {
                tracing::warn!("mansion trial: rejected {reason}");
                return;
            }
        };
        if self.stair_mode && super::switch("LARP_MANSION_STAIR_WALK").as_deref() == Some("1") {
            self.flight = Some(Flight {
                trip: (super::switch("LARP_MANSION_STAIR_PAIR_WALK").as_deref() == Some("1"))
                    .then(travel::Travel::default),
                ..Flight::default()
            });
        }
        let plans = match architect::saved_plans(stack) {
            Ok(plan) => plan,
            Err(reason) => {
                tracing::warn!("mansion trial: {reason}");
                return;
            }
        };
        let plans = self.ground.plans(plans);
        self.ground.clear(true);
        let pair =
            self.stair_mode && super::switch("LARP_MANSION_STAIR_PAIR").as_deref() == Some("1");
        let glazing = image + super::SET_ENTITY_VISIBLE != 0 && image + luxe::INVINCIBLE != 0;
        if pair && !glazing {
            tracing::warn!("mansion trial: missing glass guard damage protection");
            return;
        }
        let pool = super::script_pool(image);
        let result = if pair {
            luxe::build(&plans)
                .and_then(|s| style::dress(s, &plans))
                .map(|s| house::House::inspection(s, &plans))
                .map_err(String::from)
        } else if self.stair_mode {
            assemble_stair(&plans)
                .map(|s| house::House::inspection(s, &plans))
                .map_err(String::from)
        } else {
            let file = super::switch("LARP_MANSION_PLAN");
            // Set, it takes the place of the style in the plan file.
            let style = super::switch("LARP_MANSION_STYLE").filter(|s| !s.is_empty());
            let known = style.as_deref().map(choice::Style::from_id);
            if known == Some(None) {
                tracing::warn!("mansion trial: rejected style {style:?}");
                return;
            }
            let choices = architect::saved_layouts(stack)
                .and_then(|l| preview::surveyed(&l, file.as_deref(), known.flatten()));
            let choices = match choices {
                Ok(c) => c,
                Err(reason) => {
                    tracing::warn!("mansion trial: rejected {reason}");
                    return;
                }
            };
            // So does this of the side where the stairs are.
            let stair = match super::switch("LARP_MANSION_STAIRS").as_deref() {
                Some("left") => Prefer::Left,
                Some("right") => Prefer::Right,
                _ => choices.stair,
            };
            let choices = house::Choices { stair, ..choices };
            let caps = house::Caps {
                pool,
                glazing,
                models: title.is_some(),
                alone,
                down: 0,
                most: models::Most::asked(super::switch),
            };
            if let Some(title) = title {
                let thread = std::thread::Builder::new().name("house plan".into());
                match thread.spawn(move || planned(&plans, choices, site, caps, &*title)) {
                    Ok(t) => self.plan = Some(t),
                    Err(e) => tracing::warn!("mansion trial: rejected, no thread: {e}"),
                }
                return;
            }
            house::resolve(&plans, choices, site, caps)
        };
        // Of single parts from here on.
        let house = match result {
            Ok(h) => h,
            Err(reason) => {
                tracing::warn!("mansion trial: rejected {reason} (script pool {pool:?})");
                return;
            }
        };
        let count = house.shell.pieces.len();
        let within_budget = if pair {
            fits_pair(pool, count)
        } else if self.stair_mode {
            fits(pool, count)
        } else {
            fits_closed(pool, count)
        };
        if !within_budget {
            tracing::warn!("mansion trial: insufficient script pool {pool:?} for {count} pieces");
            return;
        }
        if !crate::modsave::ready() || generation != crate::modsave::generation() {
            self.leave();
            return;
        }
        self.stage(house, Vec::new(), pair, 120., PATIENCE, now);
    }

    /// Asks for the objects of a house. They are kept while the player is
    /// within `reach`, and inspected within `patience`. `floors` are the models
    /// in place of its shell, if it has any.
    fn stage(
        &mut self,
        house: house::House,
        floors: Vec<models::Floor>,
        pair: bool,
        reach: f32,
        patience: u64,
        now: u64,
    ) {
        self.houses += 1;
        let house::House {
            plans,
            stand,
            mut shell,
            mut front,
            lights,
            features,
            report,
            sound: _,
        } = house;
        for line in shell.notes.iter().chain(&report) {
            tracing::info!("mansion trial: {line}");
        }
        // The survey looks for those only which stand in the world.
        if !floors.iter().any(|f| f.furnished) {
            shell.fabric.take_furniture();
        }
        for f in &features {
            f.report();
        }
        if let Some(front) = &front {
            let hidden: Vec<_> = front.hidden_parts().collect();
            for (level, plan) in plans.iter().enumerate() {
                let share = choice::Side::ALL.map(|side| {
                    100. * facade::visible_glass(&shell.pieces, &hidden, plan.house, side, level)
                });
                let [street, garden, left, right] = share;
                tracing::info!(
                    "mansion trial: level {} visible glass street {street:.1} % garden {garden:.1} % left {left:.1} % right {right:.1} %",
                    level + 1
                );
            }
        }
        let single = shell.pieces.len();
        let pieces: Vec<_> = if floors.is_empty() {
            shell.pieces.clone()
        } else {
            shell.fabric.rest(&shell).collect()
        };
        let count = pieces.len() + floors.len();
        self.count = count;
        let drive_area = shell.drive.as_ref().map(|d| d.cleared());
        let sheets = |p: &&Extra| sheet::Pane::of(p.model).is_some() && p.role == Role::Glass;
        let glass: Vec<_> = shell.pieces.iter().filter(sheets).copied().collect();
        let looks = panes::looks(&plans, &shell.pieces, &glass);
        let shots = shell
            .shoot
            .then(|| shots::Shots::new(&looks, &glass, &stand));
        self.shots = shots.flatten();
        let kerbs = kerb::kerbs(&shell);
        let feet = kerb::feet(&shell);
        let sets: Vec<Vec<Extra>> = shell
            .furnishings
            .iter()
            .map(|set| set.iter().map(|f| f.prop).collect())
            .collect();
        let sets: Vec<_> = sets.iter().map(Vec::as_slice).collect();
        self.staged = site::Staged::new(stand, &pieces, &sets);
        let shells: Vec<_> = floors.iter().map(|f| f.piece).collect();
        self.staged.first(shells.iter().copied());
        if let Some(front) = front.as_mut().filter(|_| !shells.is_empty()) {
            front.merge(&shells, &pieces);
        }
        (self.refused, self.fault) = (false, None);
        self.floors = (!floors.is_empty()).then(|| models::Watch::new(floors, now));
        self.climbs = shell.climb.ends(&stand);
        let shafts = &shell.climb.shafts;
        let lens = |p: &Plan| lens::Lens::new(stand, &shell.pieces, shafts, p.house, plans.len());
        self.lens = plans.first().map(lens);
        self.sizes = Default::default();
        let furnishings: Vec<_> = shell.furnishings.into_iter().flatten().collect();
        let (parts, headroom, stair_probes) = if let Some(route) = shell.pair {
            let h = route.flights[0].headroom.min(route.flights[1].headroom);
            (stair::pair::PARTS, h, route.probes().copied().collect())
        } else if let Some(s) = shell.stair {
            (s.parts.len(), s.headroom, s.probes)
        } else {
            // Its pieces are already counted with the finishes.
            (0, shell.climb.headroom, shell.climb.probes)
        };
        let mut probes = shell.probes;
        if !shells.is_empty() {
            // The leaves of a corner leave a hollow which a model fills, and its
            // walls are thicker than thin leaves.
            let all = probes.len();
            let mut moved = 0;
            probes.retain_mut(|p| match p.before(&shell.fabric) {
                Some(by) => {
                    moved += usize::from(by > 0.);
                    true
                }
                None => {
                    let ([x, y], floor) = (p.at, p.level + 1);
                    tracing::info!(
                        "mansion trial: no room before the wall at {x:.3} {y:.3} level {floor}"
                    );
                    false
                }
            });
            tracing::info!("mansion trial: {moved} of {all} rays begin before a thicker wall");
            tracing::info!(
                "mansion trial: {} of {all} rays begin in the wall of a model and are left out",
                all - probes.len()
            );
        }
        let extra_checks = stair_probes.len();
        let marble = if self.stair_mode && !pair {
            tread::COUNT
        } else {
            0
        };
        let walls = single
            - if pair { style::COUNT + luxe::GUARDS } else { 0 }
            - shell.slabs
            - shell.finishes
            - shell.lined
            - shell.caps
            - furnishings.len()
            - parts
            - marble;
        self.lamps = lights.into_iter().map(|l| l.on(&stand)).collect();
        self.survey = Some(Survey {
            pair,
            probes,
            stair_probes,
            stair_passed: [0; 7],
            kerbs,
            kerbs_passed: 0,
            feet,
            floors: shell
                .decks
                .iter()
                .map(|d| (d.name, Default::default()))
                .collect(),
            ruts: shell.drive.iter().flat_map(|d| d.ruts()).collect(),
            driven: Vec::new(),
            looks,
            looked: Vec::new(),
            glass,
            drive: shell.drive,
            bound_parts: if self.stair_mode || front.is_some() {
                [&shells, &pieces].map(Vec::as_slice).concat()
            } else {
                Vec::new()
            },
            unseen: shell.climb.hidden,
            front,
            shells,
            bound_owners: Vec::new(),
            furnishings,
            count,
            deadline: now + patience,
            ready_since: None,
            cursor: 0,
            levels: vec![Checks::default(); plans.len()],
        });
        set_site(KEY, stand.site.floor, reach);
        let on_ground = |p| stand.point(world(p));
        grass::want(grass::under(
            &plans[0],
            stand.site.drop(),
            drive_area,
            on_ground,
        ));
        set_site_extras(KEY, self.staged.asked());
        tracing::info!(
            "mansion trial: staged {} rooms, {} slabs, {} walls, {} finishes, {} linings, {} jamb panels",
            plans.iter().map(|p| p.rooms.len()).sum::<usize>(),
            shell.slabs,
            walls,
            shell.finishes,
            shell.lined,
            shell.caps
        );
        if pair {
            tracing::info!("mansion trial: glass inspection 8 side guards, 4 solid ends");
            tracing::info!(
                "mansion trial: suite dressing {} pieces, 4 ceiling panels, 3 aquarium plinth panels",
                style::COUNT
            );
            let kind = if self.flight.is_some() {
                "walk"
            } else {
                "camera only"
            };
            tracing::info!(
                "mansion trial: paired finishes 30 stone tiles, 4 marble inclines, 2 marble landings"
            );
            tracing::info!(
                "mansion trial: stair pair {kind} {parts} parts, {extra_checks} probes, headroom {headroom:.3} m"
            );
        } else if self.stair_mode {
            let kind = if self.flight.is_some() {
                "walk"
            } else {
                "camera only"
            };
            tracing::info!(
                "mansion trial: stair {kind} {parts} parts, {extra_checks} probes, headroom {headroom:.3} m"
            );
            tracing::info!(
                "mansion trial: marble stair finish {} treads, 2 inclines, 1 landing",
                tread::TREADS
            );
        }
    }

    /// The shots at a large pane once the inspection is over. A house which
    /// failed is shot at too, since its panes answer for themselves.
    ///
    /// # Safety
    /// Only on the current room maker's script thread.
    pub(super) unsafe fn shoot(&mut self, image: usize, me: [u64; 2], pos: [f32; 3], now: u64) {
        let stand = self.staged.stand();
        let Some(shots) = self.shots.as_mut().filter(|_| self.survey.is_none()) else {
            return;
        };
        let strike = |[from, to]: [[f32; 3]; 2]| {
            unsafe { building::strike(image, stand.point(from), stand.point(to)) }
                .map(|(_, at)| stand.drawn(at))
        };
        unsafe { shots.tick(image, me, pos, now, strike) };
    }

    /// # Safety
    /// Only on the current room maker's script thread.
    pub(super) unsafe fn inspect(&mut self, image: usize, props: &[Prop], now: u64) {
        if let Some(bench) = &mut self.bench {
            // SAFETY: by contract.
            if unsafe { bench.step(image, props, now) } {
                self.bench = None;
                // The player tries what the rays have measured.
                self.climbs = vec![bench::Bench::ends()];
                self.checked_levels = 2;
            }
            return;
        }
        unsafe {
            if self.keep_sizes(image, props, now) {
                return;
            }
            self.check(image, props, now);
        }
        // A failed check is in the log and ends the walks. The lamps come on
        // all the same, for the pictures of what failed.
        if self.survey.is_none()
            && !self.lamps.is_empty()
            && let Some(generation) = self.generation
        {
            lights::activate(std::mem::take(&mut self.lamps), generation, now);
        }
    }

    unsafe fn check(&mut self, image: usize, props: &[Prop], now: u64) {
        // SAFETY: by contract. It is gone at the end of this pass.
        self.examine(&unsafe { Native::new(image) }, props, now);
    }

    fn examine(&mut self, eyes: &impl Eyes, props: &[Prop], now: u64) {
        let Some(s) = &mut self.survey else { return };
        let ours = |p: &&Prop| active_part(p, now);
        let made = props.iter().filter(ours).count();
        // The drive and the glass come first. When the time ran out once, only
        // they were missing (HomeScout 20261222-122112-787).
        let drive = s.ruts.len();
        let glass = drive + s.looks.len();
        let regular = glass + s.probes.len();
        let edges = regular + s.stair_probes.len();
        let ground = edges + s.kerbs.len();
        let total = ground + s.feet.len();
        if now > s.deadline {
            tracing::warn!(
                "mansion trial: timeout {made}/{} parts and {}/{} checks",
                s.count,
                s.cursor,
                total
            );
            reopen(eyes, &mut s.front);
            self.survey = None;
            return;
        }
        if made != s.count {
            reopen(eyes, &mut s.front);
            s.ready_since = None;
            s.cursor = 0;
            s.levels.fill(Checks::default());
            s.stair_passed.fill(0);
            s.kerbs_passed = 0;
            s.floors.iter_mut().for_each(|f| f.1 = Default::default());
            s.driven.clear();
            s.looked.clear();
            s.bound_owners.clear();
            return;
        }
        if now < *s.ready_since.get_or_insert(now) + 750 {
            return;
        }
        if self.trusted {
            self.checked_levels = s.levels.len();
            self.survey = None;
            return;
        }
        // The checks below read the drawing. Turn what the game reports back
        // to it, and every ray the other way.
        let staged = &self.staged;
        let stand = staged.stand();
        let live = props;
        let position = |id| staged.settled(live, id, eyes.place(id));
        // The ground has no entity.
        let strike = |[from, to]: [[f32; 3]; 2]| {
            eyes.strike(stand.point(from), stand.point(to))
                .map(|(entity, at)| (entity, stand.drawn(at)))
        };
        let contact = |ray| strike(ray).filter(|(id, _)| id[0] != 0);
        let props = &staged.seen(props)[..];
        if self.stair_mode || s.front.is_some() {
            let expected = if s.pair {
                style::TOTAL
            } else if self.stair_mode {
                STAIR_TOTAL
            } else {
                s.count
            };
            if s.cursor == 0 {
                let identities = if self.stair_mode && !s.pair {
                    stair_owners(&s.bound_parts, props, now)
                } else {
                    assembly_owners(&s.bound_parts, props, now, expected)
                };
                let Some(owners) = identities else {
                    tracing::warn!("mansion trial: rejected incomplete assembly");
                    self.survey = None;
                    return;
                };
                if s.pair {
                    let Some(guards) = luxe::supports(&s.stair_probes, props, now) else {
                        tracing::warn!("mansion trial: missing original glass supports");
                        self.survey = None;
                        return;
                    };
                    // Only these eight verified temporary objects. Keep collision
                    // active and require the entire original survey after hiding.
                    for id in guards {
                        eyes.show(id, false);
                    }
                }
                // The survey below still has to touch each of them.
                for id in s.unseen.iter().filter_map(|&p| luxe::live(props, now, p)) {
                    eyes.show(id, false);
                }
                s.bound_owners = owners;
            } else if !unchanged(&s.bound_owners, props, now, expected) {
                tracing::warn!("mansion trial: rejected changed assembly");
                reopen(eyes, &mut s.front);
                self.survey = None;
                return;
            }
        }
        // One shared batch budget, even on the frame where the survey
        // crosses over from the general structure to the stair checks.
        let sound = s.levels.iter().all(|c| c.passed == c.total);
        let pending = s.front.as_ref().is_some_and(facade::Front::pending) && sound;
        let (end, finish) = match turn(s.cursor, total, pending) {
            Turn::Front => {
                let step = s.front.as_mut().map(|front| {
                    front.step(
                        props,
                        now,
                        &s.probes,
                        position,
                        |id, show| eyes.show(id, show),
                        contact,
                    )
                });
                if step == Some(facade::Step::Failed) {
                    tracing::warn!("mansion trial: rejected the outside walls");
                    self.survey = None;
                }
                return;
            }
            Turn::Survey { end, finish } => (end, finish),
        };
        let ruts = [s.cursor, end].map(|i| i.min(drive));
        for r in &s.ruts[ruts[0]..ruts[1]] {
            s.driven.push(strike(r.world()));
        }
        let looks = [s.cursor, end].map(|i| i.clamp(drive, glass) - drive);
        for l in &s.looks[looks[0]..looks[1]] {
            s.looked.push(strike(l.world()).map(|h| h.1));
        }
        if s.cursor < glass && end >= glass && !s.kerbs.is_empty() {
            s.tell_ways_and_glass(|id| eyes.model(id));
        }
        // With models the walls, the floors and the stairs are one object.
        let shells = &s.shells;
        let whole = |p: &Prop| shells.iter().any(|f| f.model == p.model);
        let samples = [s.cursor, end].map(|i| i.clamp(glass, regular) - glass);
        for sample in &s.probes[samples[0]..samples[1]] {
            let hit = contact(sample.ray());
            let Sample {
                at: [x, y],
                check,
                level,
                across,
            } = *sample;
            let floor_z = ORIGIN[2] + level as f32 * WALL_HEIGHT;
            let index = check as usize;
            let checks = &mut s.levels[level];
            checks.total[index] += 1;
            if hit.is_some_and(|(entity, point)| {
                let height = point[2] - floor_z;
                props.iter().filter(ours).any(|p| {
                    p.entity == entity
                        && match check {
                            // Its ray ends in the middle of the wall. The stone
                            // of a model may begin before the glass beside it.
                            Check::Wall if across.is_some() && !shells.is_empty() => {
                                whole(p) || p.role == Role::Glass
                            }
                            Check::Wall => {
                                // A guard of an outside wall spans several
                                // floors, at a scale and pose of its own.
                                let stands = p.role == Role::Structure && p.tilt == 0.
                                    || p.collision && sheet::stops(p.model)
                                    || p.tilt == 0.
                                        && p.model != mm3(luxe::GLASS)
                                        && p.model != mm3(finish::MODEL)
                                        && p.model != mm3(jamb::MODEL)
                                        && p.model != mm3(tread::MODEL)
                                        && (p.at[2] - floor_z).abs() < 0.01;
                                stands
                                    && match across {
                                        None => (height - 3.594).abs() < 0.06,
                                        Some((i, face)) => {
                                            (point[i] - ORIGIN[i] - sample.at[i] - face).abs()
                                                < luxe::slack(face)
                                        }
                                    }
                            }
                            _ => {
                                // The slab, or the floor which lies on it.
                                let slab = p.tilt == floor::TILT && p.model == mm3(floor::MODEL);
                                let laid = p.role == Role::Finish && p.collision;
                                (slab || laid || whole(p)) && height.abs() < 0.06
                            }
                        }
                })
            }) {
                checks.passed[index] += 1;
            } else {
                tracing::warn!(
                    "mansion trial: missed {check:?} at {x:.3} {y:.3} level {} hit {hit:?}",
                    level + 1
                );
            }
        }
        let steps = [s.cursor, end].map(|i| i.clamp(regular, edges) - regular);
        for probe in &s.stair_probes[steps[0]..steps[1]] {
            let hit = contact([world(probe.from), world(probe.to)]);
            // The stairs of a model have glass of their own. The boxes beside its
            // steps have level tops, which end up to 0.1 m under the slanted rail.
            let part = |down: f32| {
                let ray = [probe.from, probe.to].map(|[x, y, z]| world([x, y, z - down]));
                contact(ray).is_some_and(|(id, [x, y, z])| {
                    let at = [x, y, z + down];
                    let own = |p: &Prop| p.entity == id && (whole(p) || p.role == Role::Glass);
                    probe.accepts(std::array::from_fn(|i| at[i] - ORIGIN[i]))
                        && props.iter().filter(ours).any(own)
                })
            };
            let within = || {
                luxe::live(props, now, stair_piece(probe.owner)).is_none()
                    && !shells.is_empty()
                    && (part(0.) || probe.check == stair::Check::Guard && part(0.1))
            };
            if stair_hit(probe, hit, props, now) || within() {
                s.stair_passed[stair_index(probe.check)] += 1;
            } else {
                tracing::warn!(
                    "mansion trial: missed stair {:?} at {:?} owner {:?} hit {hit:?}",
                    probe.check,
                    probe.expected,
                    probe.owner
                );
            }
        }
        let rims = [s.cursor, end].map(|i| i.clamp(edges, ground) - edges);
        for k in &s.kerbs[rims[0]..rims[1]] {
            let owned = |id| props.iter().filter(ours).any(|p| p.entity == id);
            let good = |k: &kerb::Kerb| {
                let hit = contact(k.world());
                hit.is_some_and(|(id, at)| owned(id) && k.met(at, 0.01))
            };
            let ground = k.base.and_then(|_| strike(k.plumb()));
            let ground = ground.filter(|(id, _)| id[0] == 0).map(|(_, at)| at[2]);
            let looks = k.over(ground);
            if k.base.is_some() {
                let first = |k: &kerb::Kerb| k.said(strike(k.world()));
                let said: Vec<_> = looks.iter().chain(&k.lowest()).map(first).collect();
                let far = looks.first().map(|k| first(&k.long()));
                let ground = ground.map(|z| z - ORIGIN[2]);
                tracing::info!(
                    "mansion trial: base at {:.2?}: ground at {ground:.2?} m, {}, from 3 m away {}",
                    &k.seen[..2],
                    said.join(", "),
                    far.unwrap_or_default()
                );
            }
            match looks.iter().find(|k| !good(k)) {
                None => s.kerbs_passed += 1,
                Some(k) => {
                    tracing::warn!(
                        "mansion trial: missed edge {k:?} hit {:?}",
                        strike(k.world())
                    );
                }
            }
        }
        let feet = [s.cursor, end].map(|i| i.max(ground) - ground);
        for f in &s.feet[feet[0]..feet[1]] {
            let floor = |id| {
                let mut all = props.iter().filter(ours);
                all.any(|p| {
                    let laid = p.role == Role::Finish && p.collision;
                    p.entity == id && (laid || p.model == mm3(floor::MODEL) || whole(p))
                })
            };
            let hit = contact(f.world()).filter(|&(id, _)| floor(id));
            // Not the panel of a wall, which can be of the slab's model.
            let hit = hit.map(|(id, at)| (f.over(at), id));
            let hit = hit.filter(|(over, _)| over.abs() < 0.15);
            let model = |id| props.iter().find(|p| p.entity == id).map_or(0, |p| p.model);
            let hit = hit.map(|(over, id)| (over, model(id)));
            s.floors[f.deck].1.add(f, hit);
        }
        // The windows upstairs join the queue only after a clean survey.
        let waiting = s.front.as_ref().is_some_and(facade::Front::pending)
            && s.levels.iter().all(|c| c.passed == c.total);
        s.cursor = end;
        if finish && !waiting {
            // These pieces must be present at their requested pivots, but
            // never satisfy a floor, wall, door, guard or clearance ray.
            let base = if !self.stair_mode {
                s.bound_parts.len()
            } else if s.pair {
                stair::pair::TOTAL - stair::pair::REPLACEMENTS
            } else {
                tread::BASE
            };
            let mut glass = 0;
            for expected in s.bound_parts.iter().skip(base) {
                let measured = props
                    .iter()
                    .filter(ours)
                    .find(|p| p.model == expected.model && p.at == expected.at && p.nosnap)
                    .map(|p| position(p.entity));
                let tolerance = if expected.model == mm3(luxe::GLASS) {
                    glass += 1;
                    0.005
                } else {
                    0.025
                };
                if !measured.is_some_and(|at| super::dist(at, expected.at) <= tolerance) {
                    let surface = if s.pair { "paired" } else { "marble" };
                    tracing::warn!(
                        "mansion trial: missed {surface} finish at {:?} measured {measured:?}",
                        expected.at
                    );
                    self.survey = None;
                    return;
                }
            }
            if s.pair {
                if glass != luxe::GUARDS {
                    tracing::warn!("mansion trial: incomplete glass pivot check");
                    self.survey = None;
                    return;
                }
                tracing::info!("mansion trial: verified {glass} glass pivots on hidden guards");
            }
            // A successful spawn alone doesn't prove a prop stayed on this
            // deck. Read the actual pivot after the room has settled.
            for f in &s.furnishings {
                let expected = f.prop;
                let measured = props
                    .iter()
                    .filter(ours)
                    .find(|p| p.model == expected.model && p.at == expected.at && p.nosnap)
                    .map(|p| position(p.entity));
                let Some(at) = measured.filter(|&p| super::dist(p, expected.at) <= 0.025) else {
                    tracing::warn!(
                        "mansion trial: missed furnishing {} level {} at {measured:?}",
                        f.name,
                        f.level + 1
                    );
                    reopen(eyes, &mut s.front);
                    self.survey = None;
                    return;
                };
                tracing::info!(
                    "mansion trial: furniture level {} {} at {:.3} {:.3} {:.3} heading {:.0}",
                    f.level + 1,
                    f.name,
                    at[0] - ORIGIN[0],
                    at[1] - ORIGIN[1],
                    at[2] - ORIGIN[2],
                    expected.heading
                );
            }
            if self.stair_mode {
                let [g, u, r, b, m, h, a] = s.stair_passed;
                let [ng, nu, nr, nb, nm, nh, na] = if s.pair {
                    stair::pair::COUNTS
                } else {
                    STAIR_COUNTS
                };
                tracing::info!(
                    "mansion trial: stair checked ground {g}/{ng}, upper {u}/{nu}, ramps {r}/{nr}, bridge {b}/{nb}, seams {m}/{nm}, headroom {h}/{nh}, guards {a}/{na}"
                );
            }
            let mut all = Checks::default();
            for (i, checks) in s.levels.iter().enumerate() {
                let [f, d, w] = checks.passed;
                let [a, b, c] = checks.total;
                tracing::info!(
                    "mansion trial: level {} checked floors {f}/{a}, doors {d}/{b}, walls {w}/{c}",
                    i + 1
                );
                for j in 0..3 {
                    all.passed[j] += checks.passed[j];
                    all.total[j] += checks.total[j];
                }
            }
            let [f, d, w] = all.passed;
            let [a, b, c] = all.total;
            let climbed = s.stair_passed.iter().sum::<usize>() == s.stair_probes.len();
            if !self.stair_mode && !s.stair_probes.is_empty() {
                tracing::info!(
                    "mansion trial: stairs checked {}/{} contacts",
                    s.stair_passed.iter().sum::<usize>(),
                    s.stair_probes.len()
                );
            }
            if !self.stair_mode && all.passed == all.total {
                if let Some(front) = &s.front {
                    tracing::info!(
                        "mansion trial: verified {} window panes, {} piers, {} hidden wall contacts",
                        front.panes,
                        front.piers(),
                        front.contacts()
                    );
                }
                if climbed {
                    self.checked_levels = s.levels.len();
                }
            }
            tracing::info!("mansion trial: checked floors {f}/{a}, doors {d}/{b}, walls {w}/{c}");
            if !s.kerbs.is_empty() {
                let (hit, tried) = (s.kerbs_passed, s.kerbs.len());
                tracing::info!("mansion trial: deck edges {hit} of {tried} solid");
                for (i, (name, floor)) in s.floors.iter().enumerate() {
                    tracing::info!("mansion trial: floor {} ({name}) {}", i + 1, floor.line());
                }
            }
            if let Some(flight) = &mut self.flight {
                let complete = if s.pair {
                    pair_passed(&s.levels, s.stair_passed, s.furnishings.len(), s.count)
                } else {
                    flight_passed(&s.levels, s.stair_passed, s.furnishings.len(), s.count)
                };
                if flight.phase == Phase::Survey
                    && s.pair == flight.trip.is_some()
                    && complete
                    && unchanged(&s.bound_owners, props, now, s.count)
                    && let Some(probe) = entry_probe(&s.stair_probes, s.pair)
                {
                    flight.owners = std::mem::take(&mut s.bound_owners);
                    flight.foot = Some(probe);
                    flight.phase = Phase::Ready;
                } else {
                    flight.reject();
                }
            }
            self.survey = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::mansionplan::{
        Attachment, Design, Rect, RoomDoor,
        edit::{Edge, Layout},
    };
    use super::*;

    fn drawn() -> Layout {
        let design = Design::default();
        let source = Layout::from_design(&design).unwrap();
        let mut layout = Layout::blank(28, 18, design.garage);
        for (i, (x1, x2)) in [(-14., -8.), (-8., -4.)].into_iter().enumerate() {
            let mut room = source.rooms[i];
            room.room.floor = Rect::between([x1, 0.], [x2, 4.]);
            room.room.spec.door = RoomDoor::Single;
            room.door_edge = Edge::Right;
            room.offset_m = 0.;
            layout.rooms.push(room);
        }
        layout
    }

    #[test]
    fn drawn_rooms_and_each_opening_are_in_the_inspection() {
        let plan = drawn().plan().unwrap();
        let shell = build(std::slice::from_ref(&plan)).unwrap();
        assert!(shell.slabs > 0 && shell.slabs < shell.pieces.len());
        assert_eq!(shell.finishes, 14);
        assert_eq!(shell.lined, 15);
        assert_eq!(shell.caps, 16);
        let first_wall = shell.slabs + shell.finishes;
        let first_cap = shell.pieces.len() - shell.caps;
        let first_lining = first_cap - shell.lined;
        for (i, p) in shell.pieces.iter().enumerate() {
            assert!(p.nosnap && p.model != 0);
            assert_eq!(p.tilt == floor::TILT, i < shell.slabs);
            assert_eq!(p.at[2] < ORIGIN[2], i < first_wall);
            assert_eq!(
                p.model == mm3(finish::MODEL),
                (shell.slabs..first_wall).contains(&i) || (first_lining..first_cap).contains(&i)
            );
            assert_eq!(p.model == mm3(jamb::MODEL), i >= first_cap);
            if i >= first_lining {
                assert!(p.at[2] > ORIGIN[2]);
            }
        }
        for room in &plan.rooms {
            assert!(
                shell
                    .probes
                    .iter()
                    .any(|p| p.check == Check::Floor && p.at == room.floor.center())
            );
        }
        for door in &plan.doors {
            assert!(
                shell
                    .probes
                    .iter()
                    .any(|p| p.check == Check::Door && p.at == door.span.center())
            );
        }
        assert_eq!(
            shell
                .probes
                .iter()
                .filter(|p| p.check == Check::Door)
                .count(),
            plan.doors.len() * 3
        );
        assert_eq!(
            shell
                .probes
                .iter()
                .filter(|p| p.check == Check::Wall)
                .count(),
            first_lining - first_wall
        );
    }

    #[test]
    fn test_walk_requires_a_checked_stack_and_both_points_on_one_deck() {
        let a = world([-2., 5.75, 5.02]);
        let b = world([6., 10.75, 5.05]);
        let mut trial = Trial::default();
        assert!(!trial.can_walk(a, b));
        trial.checked_levels = 2;
        assert!(trial.can_walk(a, b) && trial.can_walk(b, a));
        assert!(!trial.can_walk(a, world([6., 10.75, 1.05])));
        assert!(!trial.can_walk(a, world([22., 10.75, 5.05])));
        assert!(!trial.can_walk([f32::NAN; 3], b));
        assert!(!trial.can_walk(world([1., 5., 9.02]), world([2., 5., 9.02])));
        // Between two floors only from one end of a flight to the other.
        let ends = [world([3., 7., 1.05]), world([3., -1.2, 5.05])];
        trial.climbs = vec![ends];
        assert!(trial.can_walk(ends[0], ends[1]) && trial.can_walk(ends[1], ends[0]));
        assert!(!trial.can_walk(ends[0], a) && !trial.can_walk(ends[0], [f32::NAN; 3]));
        trial.checked_levels = 0;
        assert!(!trial.can_walk(ends[0], ends[1]));
    }

    fn junction() -> [Plan; 2] {
        use super::super::mansionplan::RoomKind;
        let ground = Layout::blank(28, 18, Design::default().garage);
        let mut suite = drawn();
        suite.upstairs = true;
        let living = &mut suite.rooms[0];
        living.room.floor = Rect::between([-8., 4.], [-4., 8.]);
        living.room.spec.kind = RoomKind::Living;
        let theater = &mut suite.rooms[1];
        theater.room.floor = Rect::between([-8., 8.], [0., 14.]);
        theater.room.spec.kind = RoomKind::Cinema;
        theater.room.spec.door = RoomDoor::Double;
        theater.door_edge = Edge::Front;
        theater.offset_m = 1.5;
        [ground.plan().unwrap(), suite.plan().unwrap()]
    }

    #[test]
    fn upstairs_living_room_and_theater_preserve_both_offsets_and_sets() {
        let pair = junction();
        let shell = build(&pair).unwrap();
        assert_eq!(
            shell.furnishings.iter().map(Vec::len).collect::<Vec<_>>(),
            [2, 5]
        );
        for (item, expected) in shell.furnishings[0]
            .iter()
            .zip([[-6.5, 6.6, 4.025708], [-6.5, 5.4, 4.018]])
        {
            assert!(item.level == 1 && item.prop.nosnap);
            assert_eq!(item.prop.heading, 0.);
            assert!(
                item.prop
                    .at
                    .into_iter()
                    .zip(world(expected))
                    .all(|(a, b)| (a - b).abs() < 0.001)
            );
        }
        for (centre, axis) in [([-4., 6.], 1), ([-2.5, 8.], 0)] {
            for offset in [-0.35, 0., 0.35] {
                let mut at = centre;
                at[axis] += offset;
                assert!(
                    shell
                        .probes
                        .iter()
                        .any(|p| p.level == 1 && p.check == Check::Door && p.at == at)
                );
            }
        }
        let counts = [Check::Floor, Check::Door, Check::Wall]
            .map(|which| shell.probes.iter().filter(|p| p.check == which).count());
        assert_eq!(counts[1], 24);
        assert_eq!(shell.slabs, 20);
        // Four broad leaves on the ground floor and three upstairs.
        assert_eq!(shell.finishes, 7);
        assert_eq!(
            shell.pieces.len(),
            shell.slabs + shell.finishes + counts[2] + shell.lined + shell.caps + 7
        );
        println!(
            "Living/Theater junction: {counts:?} floor/door/wall checks, {} linings, {} jambs, {} total pieces",
            shell.lined,
            shell.caps,
            shell.pieces.len()
        );
        let trim = assemble(&pair, true).unwrap();
        assert_eq!((trim.caps, trim.pieces.len()), (24, 156));
        assert_eq!(
            trim.furnishings.iter().map(Vec::len).collect::<Vec<_>>(),
            [2, 5]
        );
        assert_eq!(trim.probes.len(), shell.probes.len());
        for (a, b) in shell.probes.iter().zip(&trim.probes) {
            assert_eq!((a.check, a.level), (b.check, b.level));
            if a.check != Check::Wall {
                assert_eq!(a.at, b.at);
            }
        }
        for (face, n) in [
            (jamb::Face::End, 12),
            (jamb::Face::Reveal, 6),
            (jamb::Face::Top, 6),
        ] {
            assert_eq!(
                trim.pieces
                    .iter()
                    .filter(|p| p.model == mm3(jamb::MODEL)
                        && jamb::Face::from_tilt(p.tilt) == Some(face)
                        && p.nosnap)
                    .count(),
                n
            );
        }
    }

    #[test]
    fn flight_walk_requires_its_own_exact_route_and_complete_living_theater_survey() {
        let request = |ignore: &str| {
            stair_requested(|k| {
                if k == ignore {
                    return None;
                }
                let setting = match k {
                    "LARP_MANSION_STAIR_WALK"
                    | "LARP_MANSION_STAIR"
                    | "LARP_TEST_DND"
                    | "LARP_MANSION_STACK"
                    | "LARP_MANSION_PREVIEW" => "1",
                    "LARP_STRETCH" => FLIGHT_CAMERA,
                    "LARP_PLACE_LOG" => "w12-w89",
                    "LARP_WALK_TO" => FLIGHT_ROUTE,
                    "LARP_SHOP_GOTO" => STAIR_TERRAIN,
                    _ => return None,
                };
                Some(setting.to_owned())
            })
        };
        assert_eq!(request(""), Ok(true));
        for k in [
            "LARP_MANSION_STAIR_WALK",
            "LARP_MANSION_STAIR",
            "LARP_TEST_DND",
            "LARP_MANSION_STACK",
            "LARP_MANSION_PREVIEW",
            "LARP_STRETCH",
            "LARP_WALK_TO",
            "LARP_SHOP_GOTO",
            "LARP_PLACE_LOG",
        ] {
            assert!(request(k).is_err(), "{k}");
        }
        let mut checks = [[53, 18, 33], [21, 6, 44]].map(|total| Checks {
            total,
            passed: total,
        });
        assert!(flight_passed(&checks, STAIR_COUNTS, 7, 198));
        assert!(!flight_passed(&checks, STAIR_COUNTS, 6, 198));
        for count in [171, 197, 199] {
            assert!(!flight_passed(&checks, STAIR_COUNTS, 7, count));
        }
        let mut missed = STAIR_COUNTS;
        missed[5] -= 1;
        assert!(!flight_passed(&checks, missed, 7, 198));
        checks[1].passed[0] -= 1;
        assert!(!flight_passed(&checks, STAIR_COUNTS, 7, 198));
    }

    #[test]
    fn flight_legs_are_ordered_once_each_and_require_a_live_dwell() {
        let mut f = Flight {
            phase: Phase::Foot,
            ..Flight::default()
        };
        for t in (39_000..=44_000).step_by(200) {
            f.observe(FOOT, t);
        }
        assert!(!f.permit("descend", FOOT, 44_000));
        assert!(!f.permit("ascend", FOOT, 44_000));
        assert!(f.permit("ascend", TOP, 44_000));
        assert!(!f.permit("ascend", TOP, 44_000));
        for i in 1..=75 {
            let y = FOOT[1] + (TOP[1] - FOOT[1]) * (i.min(50) as f32 / 50.);
            let z = 118.02 + ((5562.33689 - y) * (4. / 5.98689)).clamp(0., 4.);
            f.observe([TOP[0], y, z], 44_000 + 200 * i);
        }
        assert!(!f.permit("descend", FOOT, 60_000));
        assert!(f.permit("descend", FOOT, 59_000));
        assert!(!f.permit("descend", FOOT, 59_000));
    }

    #[test]
    fn flight_rejects_jumps_off_axis_motion_and_clock_gaps() {
        for (point, t) in [
            (TOP, 40_200),
            ([FOOT[0] + 0.4, FOOT[1], FOOT[2]], 40_200),
            ([FOOT[0], FOOT[1], FOOT[2] - 0.5], 40_200),
            (FOOT, 40_501),
        ] {
            let mut f = Flight {
                phase: Phase::Foot,
                ..Flight::default()
            };
            f.observe(FOOT, 40_000);
            f.observe(point, t);
            assert_eq!(f.phase, Phase::Rejected);
            assert!(!f.permit("ascend", TOP, 44_000));
        }
    }

    #[test]
    fn stair_visit_requires_terrain_only_and_never_enables_walking() {
        let request = |key: &str, value: Option<&str>| {
            stair_requested(|name| {
                if name == key {
                    return value.map(str::to_owned);
                }
                match name {
                    "LARP_MANSION_STAIR"
                    | "LARP_MANSION_STACK"
                    | "LARP_MANSION_PREVIEW"
                    | "LARP_TEST_DND" => Some("1".into()),
                    "LARP_SHOP_GOTO" => Some(STAIR_TERRAIN.into()),
                    "LARP_STRETCH" => Some("view:1,2,3:4,5,6@w34|".repeat(6) + "chaseoff@w70"),
                    _ => None,
                }
            })
        };
        assert_eq!(request("", None), Ok(true));
        assert_eq!(request("LARP_MANSION_STAIR", None), Ok(false));
        assert_eq!(request("LARP_MANSION_STAIR", Some("0")), Ok(false));
        for key in [
            "LARP_TEST_DND",
            "LARP_MANSION_PREVIEW",
            "LARP_MANSION_STACK",
            "LARP_SHOP_GOTO",
            "LARP_STRETCH",
        ] {
            assert!(request(key, None).is_err());
        }
        for key in [
            "LARP_WALK_TO",
            "LARP_MANSION_TRIM",
            "LARP_INPUT_LIVE",
            "LARP_PROPERTY_WALK",
        ] {
            assert!(request(key, Some("1")).is_err());
        }
        assert!(request("LARP_SHOP_GOTO", Some("-4250.4,5559,122.1,0@w37")).is_err());
        assert!(request("LARP_STRETCH", Some("move@w35|chaseoff@w70")).is_err());
        let trial = Trial {
            stair_mode: true,
            checked_levels: 2,
            ..Trial::default()
        };
        assert!(!trial.can_walk(world([-4., 6., 5.05]), world([-2.5, 6., 5.05])));
    }

    #[test]
    fn guarded_flight_keeps_the_actual_junction_doors_furniture_and_full_budget() {
        let pair = junction();
        let original = build(&pair).unwrap();
        let staged = assemble_stair(&pair).unwrap();
        assert!(original.stair.is_none());
        assert_eq!((original.finishes, original.pieces.len()), (7, 144));
        assert_eq!(
            (staged.slabs, staged.finishes, staged.lined, staged.caps),
            (20, 25, 21, 12)
        );
        assert_eq!(staged.pieces.len(), 198);
        let flight = staged.stair.as_ref().unwrap();
        assert_eq!(flight.probes.len(), 113);
        assert_eq!(staged.pieces[162..171], flight.parts.map(stair_piece));
        assert_eq!(
            staged.pieces[171..],
            tread::build(flight, 171, MAX_PIECES)
                .unwrap()
                .map(stair_piece)
        );
        let mut original_structure = assemble_decks(&pair, false, Some(&flight.upper)).unwrap();
        original_structure
            .pieces
            .extend(flight.parts.map(stair_piece));
        assert_eq!(&staged.pieces[..171], original_structure.pieces.as_slice());
        assert!(
            staged.pieces[171..]
                .iter()
                .all(|p| p.nosnap && (p.model == mm3(tread::MODEL) || p.model == mm3(jamb::MODEL)))
        );
        let furniture = |s: &Shell| {
            s.furnishings
                .iter()
                .flatten()
                .map(|f| f.prop)
                .collect::<Vec<_>>()
        };
        assert_eq!(furniture(&staged).len(), 7);
        assert_eq!(furniture(&staged), furniture(&original));
        let structure = |s: &Shell| {
            s.probes
                .iter()
                .filter(|p| p.check != Check::Floor)
                .map(|p| (p.level, p.check, p.ray()))
                .collect::<Vec<_>>()
        };
        assert_eq!(structure(&original), structure(&staged));
        for level in 0..2 {
            let checks = [Check::Floor, Check::Door, Check::Wall].map(|check| {
                staged
                    .probes
                    .iter()
                    .filter(|p| p.level == level && p.check == check)
                    .count()
            });
            println!(
                "JUNCTION stair level {} floor/door/wall checks {checks:?}",
                level + 1
            );
            assert!(checks.iter().all(|&count| count > 0));
        }
        assert!(assemble_stair(&pair[..1]).is_err());
        let mut changed = pair;
        changed[1].doors[0].span.low -= 0.25;
        assert!(assemble_stair(&changed).is_err());
    }

    #[test]
    fn paired_detail_exchanges_only_the_two_cut_floor_finishes() {
        use stair::pair;
        let plans = pair::suite().unwrap();
        let staged = assemble_pair(&plans).unwrap();
        let route = staged.pair.as_ref().unwrap();
        let mut previous = assemble_reserved(
            &plans,
            false,
            pair::PARTS,
            |level| {
                level
                    .checked_sub(1)
                    .and_then(|i| route.flights.get(i))
                    .map(|s| s.upper.as_slice())
            },
            budget::Terms::default(),
        )
        .unwrap();
        previous.pieces.extend(route.parts().map(stair_piece));
        assert_eq!(previous.pieces.len(), 199);
        assert_eq!(
            (staged.slabs, staged.finishes, staged.lined, staged.caps),
            (28, 36, 14, 0)
        );
        assert_eq!(staged.pieces.len(), previous.pieces.len());
        let (kept, changed) = staged.pieces.split_at(199 - pair::REPLACEMENTS);
        let original_tile = |p: &Extra| {
            p.model == mm3(finish::MODEL) && p.tilt == TILE_PITCH && p.at[2] > ORIGIN[2]
        };
        // Compare every unaffected instance including both complete
        // furniture sets, all 18 stair parts and all structural owners.
        assert!(
            previous
                .pieces
                .iter()
                .filter(|p| !original_tile(p))
                .eq(kept.iter())
        );
        assert_eq!(
            kept.iter()
                .filter(|p| p.tilt == TILE_PITCH && p.model == mm3(finish::MODEL))
                .count(),
            14
        );
        assert!(route.probes().all(|p| kept.contains(&stair_piece(p.owner))));
        assert!(
            previous
                .probes
                .iter()
                .map(Sample::ray)
                .eq(staged.probes.iter().map(Sample::ray))
        );
        assert_eq!(changed.len(), 22);
        for (i, flight) in route.flights.iter().enumerate() {
            let cover = &changed[i * 8..(i + 1) * 8];
            for (p, tile) in cover.iter().zip(pair::tiles(flight).unwrap()) {
                let [x, y, z] = tile.at;
                assert!(p.nosnap && p.model == mm3(finish::MODEL));
                assert_eq!(p.tilt, WIDE_TILE_PITCH);
                assert_eq!(p.heading, tile.heading);
                assert_eq!(p.at, world([x, y, z + flight.exit[2]]));
            }
        }
        assert_eq!(&changed[16..], &route.backing().unwrap().map(stair_piece));
        assert!(
            changed[16..]
                .iter()
                .all(|p| p.nosnap && p.model == mm3(tread::MODEL))
        );

        // An incomplete or changed original deck cannot receive a partial
        // exchange. Reapplying the exchange must fail too.
        let i = previous.pieces.iter().position(original_tile).unwrap();
        previous.pieces[i].heading += 90.;
        assert!(pair_finishes(route, &mut previous).is_err());
        previous.pieces[i].heading -= 90.;
        previous.pieces.push(previous.pieces[i]);
        assert!(pair_finishes(route, &mut previous).is_err());
        assert_eq!(previous.pieces.len(), 200);
        previous.pieces.pop();
        pair_finishes(route, &mut previous).unwrap();
        assert_eq!(previous.pieces, staged.pieces);
        assert!(pair_finishes(route, &mut previous).is_err());
    }

    #[test]
    fn paired_survey_requires_the_whole_three_level_build_and_a_separate_walk_gate() {
        let plans = stair::pair::suite().unwrap();
        let shell = assemble_pair(&plans).unwrap();
        assert_eq!(shell.pieces.len(), 199);
        assert!(shell.stair.is_none());
        assert!(assemble_pair(&plans[..2]).is_err());
        assert!(assemble_stair(&plans).is_err());
        let route = shell.pair.as_ref().unwrap();
        assert_eq!(route.probes().count(), 284);
        let mut checks = [[0; 3]; 3];
        for s in &shell.probes {
            checks[s.level][s.check as usize] += 1;
        }
        assert_eq!(checks, [[53, 18, 33], [24, 3, 26], [24, 3, 34]]);
        let props: Vec<_> = shell
            .pieces
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let mut p = Prop::new(q.model, q.at, q.heading, q.nosnap, None, 900, 0);
                p.entity = [1 + i as u64, 8];
                p.extra = Some(KEY);
                p.tilt = q.tilt;
                p.state = PropState::Made;
                p
            })
            .collect();
        let ids = assembly_owners(&shell.pieces, &props, 100, stair::pair::TOTAL).unwrap();
        assert!(!same_parts(&ids, &props, 100));
        assert!(unchanged(&ids, &props, 100, stair::pair::TOTAL));
        for probe in route.probes() {
            let i = shell
                .pieces
                .iter()
                .position(|p| *p == stair_piece(probe.owner))
                .unwrap();
            assert!(stair_hit(
                probe,
                Some((ids[i], world(probe.expected))),
                &props,
                100
            ));
            assert!(!stair_hit(
                probe,
                Some((ids[(i + 1) % ids.len()], world(probe.expected))),
                &props,
                100
            ));
        }
        assert!(!unchanged(&ids, &props[..198], 100, stair::pair::TOTAL));
        assert!(assembly_owners(&shell.pieces, &props[..198], 100, stair::pair::TOTAL).is_none());
        assert!(
            stair_requested(|key| match key {
                "LARP_MANSION_STAIR_PAIR" | "LARP_MANSION_STAIR" | "LARP_MANSION_STAIR_WALK" =>
                    Some("1".into()),
                _ => None,
            })
            .is_err()
        );
    }

    #[test]
    fn only_the_reviewed_round_trip_can_move_the_player_on_the_paired_design() {
        let request = |skip: &str| {
            stair_requested(|name| {
                if name == skip {
                    return None;
                }
                match name {
                    "LARP_MANSION_STAIR_WALK"
                    | "LARP_MANSION_STAIR_PAIR"
                    | "LARP_MANSION_STAIR_PAIR_WALK"
                    | "LARP_MANSION_STAIR"
                    | "LARP_TEST_DND"
                    | "LARP_MANSION_STACK"
                    | "LARP_MANSION_PREVIEW" => Some("1".into()),
                    "LARP_STRETCH" => Some(PAIR_CAMERA.into()),
                    "LARP_SHOP_GOTO" => Some(PAIR_TERRAIN.into()),
                    "LARP_PLACE_LOG" => Some("w12-w173".into()),
                    "LARP_WALK_TO" => Some(travel::route()),
                    _ => None,
                }
            })
        };
        assert_eq!(request(""), Ok(true));
        for setting in [
            "LARP_MANSION_STAIR_WALK",
            "LARP_MANSION_STAIR_PAIR",
            "LARP_MANSION_STAIR_PAIR_WALK",
            "LARP_MANSION_STAIR",
            "LARP_TEST_DND",
            "LARP_MANSION_STACK",
            "LARP_MANSION_PREVIEW",
            "LARP_STRETCH",
            "LARP_PLACE_LOG",
            "LARP_WALK_TO",
            "LARP_SHOP_GOTO",
        ] {
            assert!(request(setting).is_err(), "{setting}");
        }
        let pair = stair::pair::build(&stair::pair::suite().unwrap()).unwrap();
        let pins: Vec<_> = pair.probes().copied().collect();
        let entry = entry_probe(&pins, true).unwrap();
        let p = world(entry.expected);
        assert_eq!(p[..2], travel::ENTRY[..2]);
        assert_eq!(p[2], 117.);
        assert!(entry_probe(&pins, false).is_none());
        let mut checks = [[53, 18, 33], [24, 3, 26], [24, 3, 34]].map(|total| Checks {
            total,
            passed: total,
        });
        let ok = |levels: &[Checks], furniture, count| {
            pair_passed(levels, stair::pair::COUNTS, furniture, count)
        };
        assert!(!ok(&checks, 10, stair::pair::TOTAL));
        assert!(ok(&checks, 10, style::TOTAL));
        assert!(!ok(&checks, 9, style::TOTAL));
        assert!(!ok(&checks, 10, style::TOTAL - 1));
        assert!(!ok(&checks[..2], 10, style::TOTAL));
        let mut bad = stair::pair::COUNTS;
        bad[4] -= 1;
        assert!(!pair_passed(&checks, bad, 10, style::TOTAL));
        checks[2].passed[2] -= 1;
        assert!(!ok(&checks, 10, style::TOTAL));
    }

    #[test]
    fn stair_survey_binds_all_198_owners_and_disallows_decorative_hits() {
        let staged = assemble_stair(&junction()).unwrap();
        let flight = staged.stair.as_ref().unwrap();
        let mut props: Vec<_> = staged
            .pieces
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let mut p = Prop::new(q.model, q.at, q.heading, q.nosnap, None, 900, 0);
                p.entity = [1 + i as u64, 8];
                p.extra = Some(KEY);
                p.tilt = q.tilt;
                p.state = PropState::Made;
                p
            })
            .collect();
        let ids = stair_owners(&staged.pieces, &props, 100).unwrap();
        assert_eq!(ids.len(), 198);
        assert!(same_parts(&ids, &props, 100));
        assert!(!same_parts(&ids, &props, 900));
        assert!(stair_owners(&staged.pieces, &props[..171], 100).is_none());
        for probe in &flight.probes {
            for p in &props[171..] {
                assert!(!stair_hit(
                    probe,
                    Some((p.entity, world(probe.expected))),
                    &props,
                    100
                ));
            }
        }
        props[197].entity = props[171].entity;
        assert!(!same_parts(&ids, &props, 100));
        assert!(stair_owners(&staged.pieces, &props, 100).is_none());
        props[197].entity = ids[197];
        props[197].at = props[196].at;
        assert!(stair_owners(&staged.pieces, &props, 100).is_none());
    }

    #[test]
    fn ground_seam_samples_start_below_the_ramp() {
        let staged = assemble_stair(&junction()).unwrap();
        let flight = staged.stair.as_ref().unwrap();
        // The attached garage projects 0.50 m beyond the street wall.
        // The deck seam is therefore at y=8.75, not at the house midpoint.
        let slope_thickness = 0.219726 / flight.parts[0].tilt.to_radians().sin();
        for y in [8.71, 8.79] {
            let p = staged
                .probes
                .iter()
                .find(|p| {
                    p.check == Check::Floor
                        && p.level == 0
                        && (p.at[0] - 2.256).abs() < 0.001
                        && (p.at[1] - y).abs() < 0.001
                })
                .unwrap();
            let underside = flight.height(p.at[1]) - slope_thickness;
            assert!(p.ray()[0][2] - ORIGIN[2] + 0.06 < underside);
        }
    }

    #[test]
    fn stair_contacts_require_the_specific_live_owner_and_predicted_point() {
        let shell = assemble_stair(&junction()).unwrap();
        let flight = shell.stair.unwrap();
        let mut totals = [0; 7];
        for probe in &flight.probes {
            let owner = stair_piece(probe.owner);
            let mut p = Prop::new(owner.model, owner.at, owner.heading, true, None, 900, 0);
            p.entity = [34, 8];
            p.extra = Some(KEY);
            p.tilt = owner.tilt;
            p.state = PropState::Made;
            let at = world(probe.expected);
            let hit = Some((p.entity, at));
            let accepts = |p: &Prop, hit, now| stair_hit(probe, hit, std::slice::from_ref(p), now);
            assert!(accepts(&p, hit, 100));
            totals[stair_index(probe.check)] += 1;
            assert!(!accepts(&p, None, 100));
            assert!(!accepts(&p, hit, 900));
            assert!(!accepts(&p, Some(([34, 9], at)), 100));
            assert!(!accepts(
                &p,
                Some((p.entity, [at[0], at[1], at[2] + 0.1])),
                100
            ));
            p.state = PropState::Asked;
            assert!(!accepts(&p, hit, 100));
            p.state = PropState::Made;
            p.extra = None;
            assert!(!accepts(&p, hit, 100));
            p.extra = Some(KEY);
            p.tilt = owner.tilt + 0.5;
            assert!(!accepts(&p, hit, 100));
            p.tilt = owner.tilt;
            p.at[2] += 4.;
            assert!(!accepts(&p, hit, 100));
        }
        assert_eq!(totals, STAIR_COUNTS);
    }

    #[test]
    fn wood_lifts_only_the_matching_upstairs_bedroom_set() {
        use super::super::mansionplan::{Finish, RoomKind};
        let blank = Layout::blank(28, 18, Design::default().garage);
        let mut suite = drawn();
        suite.upstairs = true;
        let cinema = &mut suite.rooms[0];
        cinema.room.floor = Rect::between([-8., 4.], [0., 10.]);
        cinema.room.spec.kind = RoomKind::Cinema;
        cinema.room.spec.door = RoomDoor::Double;
        let bed = &mut suite.rooms[1];
        bed.room.floor = Rect::between([4., 7.], [10., 12.]);
        bed.room.spec.kind = RoomKind::Bedroom;
        bed.room.spec.finish = Finish::Oak;
        bed.door_edge = Edge::Left;
        let oak = build(&[blank.plan().unwrap(), suite.plan().unwrap()]).unwrap();
        suite.rooms[1].room.spec.finish = Finish::Limestone;
        let stone = build(&[blank.plan().unwrap(), suite.plan().unwrap()]).unwrap();
        assert_eq!((oak.finishes, stone.finishes), (22, 7));
        assert_eq!((oak.pieces.len(), stone.pieces.len()), (144, 129));
        assert_eq!(oak.probes.len(), stone.probes.len());
        assert_eq!(
            oak.furnishings.iter().map(Vec::len).collect::<Vec<_>>(),
            [5, 3]
        );
        for (i, (a, b)) in oak
            .furnishings
            .iter()
            .flatten()
            .zip(stone.furnishings.iter().flatten())
            .enumerate()
        {
            assert_eq!(oak.pieces[136 + i], a.prop);
            let delta = if i < 5 { 0. } else { 0.016 };
            assert!((a.prop.at[2] - b.prop.at[2] - delta).abs() < 0.0001);
        }
    }

    #[test]
    fn upstairs_aquarium_and_dining_room_include_both_complete_sets() {
        use super::super::mansionplan::RoomKind;
        let blank = Layout::blank(28, 18, Design::default().garage);
        let mut suite = drawn();
        suite.upstairs = true;
        let aquarium = &mut suite.rooms[0];
        aquarium.room.floor = Rect::between([-8., 4.], [-2., 8.]);
        aquarium.room.spec.kind = RoomKind::Aquarium;
        let dining = &mut suite.rooms[1];
        dining.room.floor = Rect::between([3., 6.], [9., 11.]);
        dining.room.spec.kind = RoomKind::Dining;
        dining.room.spec.door = RoomDoor::Double;
        dining.door_edge = Edge::Left;
        let plans = [blank.plan().unwrap(), suite.plan().unwrap()];
        let shell = build(&plans).unwrap();
        assert_eq!(
            shell.furnishings.iter().map(Vec::len).collect::<Vec<_>>(),
            [5, 6]
        );
        assert_eq!(
            [
                shell.slabs,
                shell.finishes,
                shell.lined,
                shell.caps,
                shell.pieces.len()
            ],
            [20, 7, 22, 16, 161]
        );
        assert_eq!(
            shell.furnishings[1][5].name,
            "prop_am_decor_bowl_shells_01a"
        );
        let tight = assemble_reserved(
            &plans,
            false,
            MAX_PIECES - 160,
            |_| None,
            Default::default(),
        )
        .unwrap();
        assert_eq!(
            tight.furnishings.iter().map(Vec::len).collect::<Vec<_>>(),
            [5, 5]
        );
        assert_eq!(tight.pieces, shell.pieces[..160]);
    }

    #[test]
    fn upper_suite_has_its_own_deck_and_probes_without_a_second_garage() {
        use super::super::mansionplan::RoomKind;
        let blank = Layout::blank(28, 18, Design::default().garage);
        let mut suite = drawn();
        suite.upstairs = true;
        let theater = &mut suite.rooms[0];
        theater.room.floor = Rect::between([-8., 4.], [0., 10.]);
        theater.room.spec.kind = RoomKind::Cinema;
        theater.room.spec.door = RoomDoor::Double;
        let library = &mut suite.rooms[1];
        library.room.floor = Rect::between([4., 7.], [10., 12.]);
        library.room.spec.kind = RoomKind::Library;
        library.door_edge = Edge::Left;
        let plans = [blank.plan().unwrap(), suite.plan().unwrap()];
        let shell = build(&plans).unwrap();
        assert_eq!(
            shell.furnishings.iter().map(Vec::len).collect::<Vec<_>>(),
            [5, 21]
        );
        assert!(
            shell
                .furnishings
                .iter()
                .flatten()
                .all(|p| p.level == 1 && p.prop.nosnap && p.prop.at[2] >= ORIGIN[2] + WALL_HEIGHT)
        );
        assert!(shell.pieces.len() <= MAX_PIECES);
        let upper = floor::upper(plans[1].house).unwrap();
        let garage = plans[0].garage.floor.center();
        assert!(upper.iter().all(|s| s.floor.max[0] < garage[0]));
        assert_eq!(
            shell.slabs,
            floor::build(&plans[0]).unwrap().len() + upper.len()
        );
        for level in 0..2 {
            let checks: Vec<_> = shell.probes.iter().filter(|p| p.level == level).collect();
            assert_eq!(
                checks.iter().filter(|p| p.check == Check::Door).count(),
                [18, 6][level]
            );
            assert!(
                checks
                    .iter()
                    .any(|p| p.check == Check::Floor && p.at == LANDING.center())
            );
            let z = ORIGIN[2] + level as f32 * WALL_HEIGHT;
            assert!(
                shell
                    .pieces
                    .iter()
                    .any(|p| p.tilt == BROAD_TILE_PITCH && p.at[2] < z && p.at[2] > z - 0.2)
            );
            for probe in checks {
                let [start, end] = probe.ray();
                assert!(end[2] >= z - 0.31);
                if level == 0 {
                    assert!(start[2] < z + 3.55);
                    assert_eq!(probe.check == Check::Wall, probe.across.is_some());
                } else {
                    assert!(probe.across.is_none());
                }
            }
        }
        let mut too_many = vec![plans[0].clone()];
        too_many.extend(vec![plans[1].clone(); 8]);
        assert!(matches!(
            build(&too_many),
            Err("complete stack exceeds inspection budget")
        ));
        assert!(build(&[]).is_err());
    }

    #[test]
    fn detached_still_checks_path_and_rejects_partial_builds() {
        let mut layout = drawn();
        layout.garage.attachment = Attachment::Detached;
        let plan = layout.plan().unwrap();
        let shell = build(std::slice::from_ref(&plan)).unwrap();
        let path = plan.garage.path.unwrap();
        assert!(
            shell
                .probes
                .iter()
                .any(|p| p.check == Check::Floor && p.at == path.center())
        );
        let n = shell.pieces.len();
        let cap = n as u32 + super::super::RESERVE_FOR_GAME as u32 + 33;
        assert!(fits(Some((33, cap)), n));
        assert!(!fits(Some((34, cap)), n));
        assert!(!fits(None, n));
        assert!(!fits(Some((0, u32::MAX)), MAX_PIECES + 1));
        // The measured table holds 400. The closing pass still leaves the
        // game its 120 with as many entries in use as it has ever had.
        assert!(fits_closed(Some((34, 400)), MAX_CLOSED));
        assert!(!fits_closed(Some((41, 400)), MAX_CLOSED));
        assert!(!fits_closed(Some((0, u32::MAX)), MAX_CLOSED + 1));
        assert!(!fits_closed(None, 1));
        const { assert!(MAX_CLOSED < style::TOTAL) };
    }
}
