//! The same builder for a player's house instead of a test: from a drawing to
//! a counted house on its plot, and from there to the objects and the
//! inspection of the test house.
use super::super::house::state::Work;
use super::super::plots::{Plot, Point, Stance, want_hidden};
use super::super::{Prop, architect, mansionplan::{RoomKind, edit::Layout}};
use super::house::{self, Caps, House};
use super::models::{self, Fail, Floor, Title};
use super::plot::{self, Lot};
use super::{COLLISION, Missing, Plan, Trial, WALL_HEIGHT, active_part, choice::Style, fits_closed, interior::Furniture, lights, luxe, preview};
use std::collections::{BTreeMap, BTreeSet};

/// Until every piece stands and is inspected. Each pass of the maker, ten a
/// second, makes one or two objects. The 235 of the control house took 24 s.
const PATIENCE: u64 = 60_000;
/// The test houses were inspected with the player up to 70 m away.
const INSPECTED: f32 = 70.;

/// A house that is ready to be made.
pub(in super::super) struct Ready {
    house: House,
    lot: Lot,
    /// What the drawing has and the house does not.
    pub without: Vec<String>,
    pub size: Size,
    /// What it takes up in the drawn frame with its marble and steps.
    pub ground: ([f32; 2], [f32; 2]),
    /// The highest point over the ground floor.
    pub top: f32,
    /// The models in place of its shell. None for a house of single parts.
    floors: Vec<Floor>,
    /// When the title was asked for them first and last.
    asked: Option<[u64; 2]>,
}

impl Ready {
    pub(in super::super) fn stance(&self) -> &Stance {
        &self.lot.stance
    }

    #[cfg(test)]
    pub(in super::super) fn pieces(&self) -> &[super::Extra] {
        &self.house.shell.pieces
    }

    /// How many of them stay when each floor is a model.
    #[cfg(test)]
    pub(in super::super) fn beside_floors(&self) -> usize {
        self.house.shell.fabric.rest(&self.house.shell).count()
    }

    /// The steps before the front door, from the top: their noses in metres
    /// inside the door, and the height of their surfaces on the plot.
    #[cfg(test)]
    pub(in super::super) fn front_steps(&self) -> Vec<[f32; 2]> {
        use super::super::mansionplan::Entrance;
        use super::{ORIGIN, facade, jamb, mm3};
        let h = &self.house;
        let front = h.plans[0].doors.iter().find(|d| matches!(d.entrance, Entrance::Front(_)));
        let [x, y] = front.map_or([0.; 2], |d| d.span.center());
        let slabs = h.shell.pieces.iter().filter(|p| p.model == mm3(jamb::MODEL));
        let mut out: Vec<_> = slabs
            .filter_map(|p| {
                let (_, [a, b]) = facade::bounds(p)?;
                let [u, v] = [(a[0] + b[0]) * 0.5 - x, a[1] - y];
                let top = h.stand.point([p.at[0], p.at[1], b[2] + ORIGIN[2]])[2];
                (u.abs() < 0.1 && (-7. ..0.).contains(&v) && b[2] - a[2] < 0.5 && b[2] < -0.03).then_some([v, top])
            })
            .collect();
        out.sort_by(|a, b| b[1].total_cmp(&a[1]));
        out
    }

    /// Where they stand on the plot.
    #[cfg(test)]
    pub(in super::super) fn places(&self) -> impl Iterator<Item = Point> {
        self.pieces().iter().map(|p| self.house.stand.point(p.at))
    }

    /// Writes a model for each floor, which then stand in place of the shell.
    /// The house keeps its single parts if one of them cannot be written. `bare`
    /// is for floors without built-in furniture.
    pub(in super::super) fn write_floors(&mut self, title: &dyn Title, bare: bool) -> Result<(), Fail> {
        self.floors = models::write(&self.house, title, bare)?;
        Ok(())
    }

    /// Whether the title has the models of the floors, or why it will not. A
    /// house of single parts has nothing to wait for.
    pub(in super::super) fn known(&mut self, title: Option<&dyn Title>, now: u64) -> Option<Result<(), Fail>> {
        if self.floors.is_empty() {
            return Some(Ok(()));
        }
        let Some(title) = title else { return Some(Err("no model is wanted any more".into())) };
        if self.asked.is_none()
            && let Err(why) = models::room(&self.floors, title)
        {
            return Some(Err(why));
        }
        // The player turned away in the meantime. The wait starts anew.
        let left = |t: &[u64; 2]| now > t[1] + 1_000;
        let since = self.asked.filter(|t| !left(t)).map_or(now, |t| t[0]);
        self.asked = Some([since, now]);
        models::known(&self.floors, title, since, now)
    }

    fn count(&self) -> usize {
        self.house.objects(self.of_models())
    }

    /// Whether its floors are models.
    pub(in super::super) fn of_models(&self) -> bool {
        !self.floors.is_empty()
    }

    /// Whether the table of the game has room for its objects now.
    pub(in super::super) fn has_room(&self, pool: Option<(i32, u32)>) -> bool {
        fits_closed(pool, self.count())
    }

    /// The walls behind its windows, in the drawn frame.
    pub(in super::super) fn walls(&self) -> Vec<super::Extra> {
        self.house.front.iter().flat_map(|f| f.hidden_parts()).collect()
    }

    #[cfg(test)]
    pub(in super::super) fn hidden(&self) -> &[super::super::plots::Hide] {
        &self.lot.clear
    }
}

/// Why there is no house.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(in super::super) struct No {
    /// What the player reads.
    pub why: String,
    /// Only the objects do not reach for the shell with its stairs. The plot and
    /// the drawing are right.
    pub full: bool,
}

impl From<String> for No {
    fn from(why: String) -> Self {
        Self { why, full: false }
    }
}

impl From<&str> for No {
    fn from(why: &str) -> Self {
        why.to_owned().into()
    }
}

impl From<No> for String {
    fn from(no: No) -> Self {
        no.why
    }
}

/// What the price is made of.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(in super::super) struct Size {
    pub floors: usize,
    /// Square metres of all floors with the garage.
    pub house: f32,
    /// And of the rooms with a small and with a full set.
    pub small: f32,
    pub full: f32,
    /// The whole house in light marble.
    pub marble: bool,
}

/// `place` is where a bought house already stands. Takes 20 to 80 ms, so not
/// on the game's thread. `pool` are the script objects in use and the size of
/// their table. With `models` its floors are to be models of ours, and it is
/// counted like that.
pub(in super::super) fn ready(
    plot: &Plot,
    layouts: &[Layout],
    place: Option<&Stance>,
    pool: (i32, u32),
    models: bool,
) -> Result<Ready, No> {
    let drawn: Result<Vec<Plan>, _> = layouts.iter().map(Layout::plan).collect();
    let drawn = drawn.map_err(|_| "Check the walls and doors for conflicts.")?;
    let lot = match place {
        Some(s) => plot::again(plot, &drawn, s)?,
        None => plot::on(plot, &drawn)?,
    };
    let choices = preview::choices(layouts);
    let caps = Caps { pool: Some(pool), glazing: true, models, alone: false, down: 0, most: models::Most::USUAL };
    let house = house::resolve(&lot.plans, choices, lot.site, caps).map_err(|why| {
        tracing::info!("house: not built: {why}");
        let full = house::is_full(&why);
        let why = preview::Refusal::of(&lot.plans, layouts, why).sentence(lot.plans.len());
        No { why, full }
    })?;
    let mut without = Vec::new();
    if !lot.garage && !drawn[0].garage.bays.is_empty() {
        without.push("the garage".into());
    }
    without.extend(left_out(layouts, &preview::missing(&lot.plans, &house, choices.interior)));
    let size = size(layouts, &lot.plans);
    // The steepest roof the desk draws rises 4 m.
    let top = lot.plans.len() as f32 * WALL_HEIGHT + 4.;
    let mut ground = plot::reach(&lot.plans[0]);
    if let Some(track) = &house.shell.drive {
        // The builder draws a garage on the left on the right.
        let r = track.area();
        let x = if house.stand.mirrored { [-r.max[0], -r.min[0]] } else { [r.min[0], r.max[0]] };
        let (near, far) = (&mut ground.0, &mut ground.1);
        *near = [near[0].min(x[0]), near[1].min(r.min[1])];
        *far = [far[0].max(x[1]), far[1].max(r.max[1])];
    }
    Ok(Ready { house, lot, without, size, ground, top, floors: Vec::new(), asked: None })
}

pub(in super::super) fn size(layouts: &[Layout], plans: &[Plan]) -> Size {
    let area = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (b[1] - a[1]);
    let mut out = Size { floors: plans.len(), ..Size::default() };
    for p in plans {
        out.house += area(p.house.min, p.house.max);
        if !p.garage.bays.is_empty() {
            out.house += area(p.garage.floor.min, p.garage.floor.max);
        }
    }
    for p in layouts.iter().flat_map(|l| &l.rooms) {
        let f = area(p.room.floor.min, p.room.floor.max);
        match p.choice.furniture {
            Furniture::None => {}
            Furniture::Small => out.small += f,
            Furniture::Auto if p.room.spec.kind == RoomKind::Empty => {}
            // The full one where it fits.
            Furniture::Auto | Furniture::Full => out.full += f,
        }
    }
    out.marble = layouts.first().is_some_and(|l| l.choice.style == Some(Style::LightMarble));
    out
}

/// One phrase for each kind of thing, with the rooms it is missing from.
fn left_out(layouts: &[Layout], missing: &[Missing]) -> Vec<String> {
    let name = |level: usize, i: usize| {
        let kind = layouts.get(level)?.rooms.get(i)?.room.spec.kind;
        Some(architect::room_name(kind).to_lowercase())
    };
    // In a fixed order, and each room once with how many there are of it.
    let whats = ["the furniture of the", "the large set of the", "the floor of the", "the chosen wall of the", "the wall tank of the", "the lamp of the"];
    let mut lists = whats.map(|what| (what, BTreeMap::<String, BTreeSet<(usize, usize)>>::new()));
    let mut others = [("the furniture of the entrance hall", false), ("some furniture of the hall", false), ("the garden", false)];
    for m in missing {
        let mut other = |i: usize| others[i].1 = true;
        let (list, level, i) = match *m {
            Missing::Room(l, i) | Missing::Space(l, i) => (0, l, i),
            Missing::Upgrade(l, i) | Missing::Tight(l, i) => (1, l, i),
            Missing::Floor(l, i) | Missing::Wide(l, i) => (2, l, i),
            Missing::Wall(l, i) => (3, l, i),
            Missing::Tank { level, room, .. } => (4, level, room),
            Missing::Lamp(l, i) => (5, l, i),
            Missing::Entrance { .. } => {
                other(0);
                continue;
            }
            Missing::Hall => {
                other(1);
                continue;
            }
            Missing::Garden { .. } => {
                other(2);
                continue;
            }
            // `ready` says it from the lot.
            Missing::Garage => continue,
        };
        if let Some(name) = name(level, i) {
            lists[list].1.entry(name).or_default().insert((level, i));
        }
    }
    let mut out = Vec::new();
    for (what, rooms) in lists {
        for (room, rooms) in rooms {
            let n = rooms.len();
            out.push(if n > 1 { format!("{what} {room} ({n} rooms)") } else { format!("{what} {room}") });
        }
    }
    out.extend(others.iter().filter(|o| o.1).map(|o| o.0.into()));
    out
}

impl Trial {
    /// Whether this version of the game has all the calls a house needs.
    pub(in super::super) fn able(image: usize) -> bool {
        use super::super::{GET_ENTITY_COORDS, LOS_PROBE, SET_ENTITY_ROTATION, SET_ENTITY_VISIBLE, SET_OBJECT_SCALE, SHAPE_RESULT};
        let needed = [SET_OBJECT_SCALE, GET_ENTITY_COORDS, COLLISION, SET_ENTITY_ROTATION, LOS_PROBE, SHAPE_RESULT];
        needed.iter().all(|&a| image + a != 0) && image + SET_ENTITY_VISIBLE != 0 && image + luxe::INVINCIBLE != 0
    }

    /// Whether nothing is left of the house before. Its objects are deleted a
    /// few at a time, after they were given up.
    pub(in super::super) fn cleared(props: &[Prop]) -> bool {
        use super::super::PropState::{Asked, Late, Made, Making};
        !props.iter().any(|p| p.extra == Some(super::KEY) && matches!(p.state, Asked | Making | Late | Made))
    }

    /// Has the objects of the house made, or says that the table of the game
    /// has no room for them now. They are kept while the player is within
    /// `reach`. Only a preview is inspected (`trusted` is false). A car or a
    /// person in a ray would take a bought house away. The inspection knows only
    /// single parts, so for models `inspect` looks at the floors alone.
    pub(in super::super) fn raise(&mut self, pool: Option<(i32, u32)>, ready: Ready, reach: f32, trusted: bool, now: u64) -> bool {
        self.leave();
        if !ready.has_room(pool) {
            tracing::info!("house: {} objects do not fit the table {pool:?}", ready.count());
            return false;
        }
        self.generation = Some(crate::modsave::generation());
        want_hidden(&ready.lot.clear);
        self.trusted = trusted || !ready.floors.is_empty();
        let walls = ready.walls();
        self.stage(ready.house, ready.floors, false, reach, PATIENCE, now);
        self.walls = walls.iter().filter_map(|p| self.staged.asked_as(p)).collect();
        self.veiled.clear();
        true
    }

    /// Hides the walls behind the windows. An inspection does it for its own
    /// house, but a piece can be lost and made again at any time.
    ///
    /// # Safety
    /// As `inspect`.
    pub(in super::super) unsafe fn veil(&mut self, image: usize, props: &[Prop], now: u64) {
        if self.generation.is_none() || self.survey.is_some() && !self.trusted {
            return;
        }
        for wall in &self.walls {
            let Some(id) = luxe::live(props, now, *wall).filter(|id| !self.veiled.contains(id)) else { continue };
            // SAFETY: by contract, on an object the game still has.
            unsafe {
                if super::super::call(image + super::super::DOES_ENTITY_EXIST, &id)[0] & 255 != 0 {
                    super::show_part(image, id, false);
                    self.veiled.push(id);
                }
            }
        }
    }

    /// Once a pass, while there is a house. The lights follow the player, and
    /// the inspection waits for them to come near.
    pub(in super::super) fn attend(&mut self, pos: Point, now: u64) {
        self.player = pos;
        if self.generation.is_none() {
            return;
        }
        lights::refresh(pos);
        let near = super::super::dist(pos, self.staged.stand().site.floor) <= INSPECTED;
        if near {
            return;
        }
        if let Some(s) = &mut self.survey {
            s.deadline = now + PATIENCE;
        }
        if let Some(f) = &mut self.floors {
            f.wait(now);
        }
    }

    /// Looks at the models of the floors, first until they stand and carry the
    /// player, and then whether one is lost and does not come back. `strike`
    /// gives the object which a ray meets first, and where.
    pub(in super::super) fn look_at_floors(
        &mut self,
        props: &[Prop],
        now: u64,
        strike: impl Fn([Point; 2]) -> Option<([u64; 2], Point)>,
    ) {
        let Some(floors) = &mut self.floors else { return };
        let before = floors.carry();
        match floors.look(props, now, strike) {
            None => {}
            Some(Ok(())) if before => {}
            Some(Ok(())) => tracing::info!("house: its floors stand and carry"),
            Some(Err(why)) => {
                tracing::warn!("house: {why}");
                self.fault = Some((why, floors.amiss(props, now)));
                self.refused = true;
                self.floors = None;
            }
        }
    }

    /// Why the floors were refused, and the models which are the reason. Once.
    pub(in super::super) fn fault(&mut self) -> Option<(String, Vec<u64>)> {
        self.fault.take()
    }

    /// Whether all models of its floors stand. None without a house of models.
    pub(in super::super) fn floors_stand(&self, props: &[Prop], now: u64) -> Option<bool> {
        self.floors.as_ref().map(|f| f.stand(props, now))
    }

    /// For a survey, as `Own::watch`. Once a pass, after `visit`.
    pub(in super::super) fn watch(&self, props: &[Prop], now: u64) {
        let Some(title) = self.title.iter().flatten().next() else { return };
        if let Err(why) = title.pass(self.floors_stand(props, now), crate::modsave::ready(), now) {
            tracing::warn!("mansion trial: {why}");
        }
    }

    /// Everything that was asked for, as if it stood, but for the pieces of
    /// which `gone` is true.
    #[cfg(test)]
    pub(in super::super) fn standing(&self, now: u64, gone: impl Fn(&super::Extra) -> bool) -> Vec<Prop> {
        let made = |(i, p): (usize, super::Extra)| {
            let mut q = Prop::new(p.model, p.at, p.heading, p.nosnap, None, u64::MAX, now);
            q.dress(&p);
            q.extra = Some(super::KEY);
            q.entity = [i as u64 + 1, 0];
            q.state = super::super::PropState::Made;
            q
        };
        let asked = self.staged.asked().into_iter().enumerate();
        asked.filter(|(_, p)| !gone(p)).map(made).collect()
    }

    /// The inspection of a trusted house of which every object stands.
    #[cfg(test)]
    pub(in super::super) fn inspect_whole(&mut self, props: &[Prop], now: u64) {
        let made = props.iter().filter(|p| active_part(p, now)).count();
        if self.trusted && made == self.count && self.survey.is_some() {
            // It only looks whether they are all there, for 0.75 s.
            self.examine(&super::inspect_tests::Blind, props, now);
        }
    }

    /// Percent of the objects that stand, or how the inspection ended.
    pub(in super::super) fn progress(&self, props: &[Prop], now: u64) -> Work {
        if self.refused {
            return Work::Again;
        }
        let made = props.iter().filter(|p| active_part(p, now)).count();
        match &self.survey {
            None if self.floors.as_ref().is_some_and(|f| !f.carry()) => Work::Making(99),
            Some(s) => Work::Making((made * 99 / s.count.max(1)).min(99) as u8),
            None if self.checked_levels == 0 => Work::Failed,
            None if made < self.count => Work::Making(99),
            None => Work::Done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::plots::PLOTS;
    use super::super::site::Staged;
    use super::*;

    #[test]
    fn everything_left_out_has_its_words() {
        let layouts = [Layout::from_design(&super::super::super::mansionplan::Design::default()).unwrap()];
        let room = architect::room_name(layouts[0].rooms[0].room.spec.kind).to_lowercase();
        let all = [
            Missing::Garden { full: true },
            Missing::Hall,
            Missing::Entrance { full: false },
            Missing::Garage,
            Missing::Lamp(0, 0),
            Missing::Tank { level: 0, room: 0, why: None },
            Missing::Wall(0, 0),
            Missing::Wide(0, 0),
            Missing::Tight(0, 0),
            Missing::Space(0, 0),
            Missing::Upgrade(0, 0),
        ];
        let said = left_out(&layouts, &all);
        let wanted = [
            format!("the furniture of the {room}"),
            format!("the large set of the {room}"),
            format!("the floor of the {room}"),
            format!("the chosen wall of the {room}"),
            format!("the wall tank of the {room}"),
            format!("the lamp of the {room}"),
            "the furniture of the entrance hall".into(),
            "some furniture of the hall".into(),
            "the garden".into(),
        ];
        assert_eq!(said, wanted);
    }

    /// The desk, a preview, a purchase and a load plan the same house and count
    /// what the game is then asked for, a house of models as one.
    #[test]
    fn everybody_counts_a_house_as_it_is_made() {
        use super::super::inspect_tests::Willing;
        let plot = &PLOTS[0];
        let street = super::super::EMPTY_STREET;
        for models in [true, false] {
            let mut houses = 0;
            for (seed, layouts) in super::super::generated().into_iter().step_by(5) {
                let of = |place: Option<&Stance>| {
                    let mut r = ready(plot, &layouts, place, street, models)?;
                    if models {
                        r.write_floors(&Willing, false).map_err(|e| e.to_string())?;
                    }
                    Ok::<_, No>(r)
                };
                let Ok(bought) = of(None) else { continue };
                let desk = preview::shown_as(&layouts, Some(plot.id), models);
                let what = format!("seed {seed}, models {models}");
                assert_eq!(desk.objects, bought.count(), "{what}");
                assert_eq!(desk.space.left, bought.house.spare(), "{what}");
                let told = left_out(&layouts, &desk.missing);
                assert!(bought.without.ends_with(&told), "{what}: {told:?} {:?}", bought.without);
                // Every object belongs to one line of the account.
                let sum: usize = bought.house.features.iter().map(|f| f.objects).sum();
                assert_eq!(sum, bought.count(), "{what}");
                let loaded = of(Some(bought.stance())).unwrap();
                assert_eq!(loaded.pieces(), bought.pieces(), "{what}");
                assert_eq!((&loaded.without, loaded.size), (&bought.without, bought.size), "{what}");
                let mut trial = Trial::default();
                assert!(trial.raise(Some(street), loaded, 120., true, 0), "{what}");
                assert_eq!(trial.staged.asked().len(), desk.objects, "{what}");
                trial.leave();
                houses += 1;
            }
            assert!(houses > 5, "{houses}");
        }
    }

    /// Only a drawing whose shell takes too many objects is `full`.
    #[test]
    fn a_house_too_large_for_its_objects_says_so() {
        use super::super::super::mansionplan::Design;
        let of = |w, d, floors, pool, models| {
            let mut l = Layout::blank(w, d, Design::default().garage).with_bays(0);
            let mut all = vec![l.clone()];
            l.upstairs = true;
            all.resize(floors, l);
            ready(&PLOTS[0], &all, None, pool, models).map(|r| r.house.plans.len())
        };
        let street = super::super::EMPTY_STREET;
        let full = |r: Result<usize, No>| r.unwrap_err().full;
        // Five floors stand as models and not of single parts, never with fewer.
        assert_eq!(of(28, 18, 5, street, true), Ok(5));
        assert!(full(of(28, 18, 5, street, false)));
        assert!(full(of(28, 18, 2, (270, 400), true)));
        // No stairs, and no place on the plot.
        assert!(!full(of(6, 6, 2, street, true)));
        assert!(!full(of(150, 80, 1, street, true)));
        let why = of(28, 18, 5, street, false).unwrap_err();
        assert_eq!(String::from(why), "Floor 4 cannot be built. Remove it or make the house smaller.");
    }

    /// `veil` looks a wall up by its place. Few drawings have such walls, so
    /// this takes every piece.
    #[test]
    fn each_piece_of_a_house_is_one_object_of_the_plot() {
        for plot in PLOTS {
            for (seed, layouts) in super::super::generated().into_iter().step_by(9) {
                let Ok(r) = ready(plot, &layouts, None, super::super::EMPTY_STREET, false) else { continue };
                let staged = Staged::new(r.house.stand, r.pieces(), &[]);
                let asked = staged.asked();
                assert!(r.walls().iter().all(|w| r.pieces().contains(w)), "{} seed {seed}", plot.id);
                for piece in r.pieces() {
                    let w = staged.asked_as(piece).unwrap();
                    let same = |p: &&super::super::Extra| (p.model, p.at, p.heading, p.tilt) == (w.model, w.at, w.heading, w.tilt);
                    assert_eq!(asked.iter().filter(same).count(), 1, "{} seed {seed}: {piece:?}", plot.id);
                }
            }
        }
    }
}
