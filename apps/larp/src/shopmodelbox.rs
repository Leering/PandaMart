//! Loading test (b) of the study in shoponemodel.rs: does the title draw a
//! mesh of ours, does it look like the stock thing, and is it solid? Beside a
//! stock grill the test puts a row of six boxes of 1 x 1 x 1 m whose meshes,
//! collisions and type files the mod has written itself. Each has files of its
//! own and differs from the first one in one thing (`items`). Their materials
//! are those of a stock rug in the same hall and of a stock marble sheet,
//! referred to by number.
//!
//! Steps B0 to B9, one or more lines each in the log. B0, B1 and B9 are for
//! all, and if B0 or B1 fails the test ends. B2 to B8 are for each box, and
//! what fails for one box does not stop the others. A box that is not solid
//! stays until its pictures are taken.
//!
//! The marble box is the first model of ours with another material than the
//! rug's. It comes after the first two pictures, so that these are there if it
//! stops the title. When the last picture of the row is taken, one more model comes for a last
//! one: two boxes in one, solid by a list of two. Its steps have a C.
//!
//! With `PANDAMART_ONE_MODEL=floor` the same steps are done with one model, the
//! first floor of a house (shopmodelfloor.rs). Its steps have an F. When it
//! stands and is solid, the player walks on it: W1 to W5. Three boxes stand on
//! it, with an I: one of materials that the title draws only as instances, one
//! of both kinds, and one in another white.
//!
//! Off unless `PANDAMART_ONE_MODEL=box` or `floor` and `LARP_TEST_DND=1` are
//! both set.
//!
//! Before it writes a file, the test takes the mesh of the rug out of the
//! title's memory, unpacks it, packs it again and compares (shopmodelstock.rs).
//! If shopmodelpack.rs is wrong about one word, there is no file. Nothing of
//! the rug's mesh is written: only how such a mesh is laid out, and the
//! numbers of its material: the effect, what it is set to, and the names of
//! its textures.
//!
//! How and when the title gets the files is said in shopmodeltrial.rs.

use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use super::draw::{self, Marks, Material, Model, PALETTE, Solid, Whole};
use super::floor::{self, Ray};
use super::looks::{self, Looks, SHEETS, Usable};
use super::mesh::{Look as Sheet, Storey};
use super::rays;
use super::stock;
use super::trial::{
    CLOSE, Checked, FOLDER, LOAD, Loader, Look, RESTLESS, STAND, Scene, Spot, Stage, TYPES, Watch,
    archetype, model_file, not_ours, of_a_test_copy, put_file, register, title_path, type_file,
    words,
};
use super::{
    Block, DRAWABLE, DRAWABLES, FRAME, FRAME_END, Host, IMAGE_SIZE, Memory, NO_SLOT, PHYSICS, RUG,
    STAMP, Title, asked, mm3,
};
use crate::shop::joaat;

const GRILL: &str = "mint_grill_commercial_01a";
/// Where the grill and our models stand in the drawing (m): in one row across
/// the hall, seen from the entrance from left to right.
const GRILL_AT: [f32; 3] = [-5.5, 6.9, 0.];
const ROW: [f32; 6] = [-3.75, -2.25, -0.75, 0.75, 2.25, 3.75];
const SECOND_AT: f32 = 5.5;
/// How often the pattern repeats (m).
const REPEAT: f32 = 1.;
/// How far a ray may miss the side of a box (m).
const MISS: f32 = 0.02;
/// How long after its object the body of a model may come (ms).
const BODY: u64 = 3_000;
/// The house's checks end at about second 23 of a survey. The second picture of
/// the row comes at 51.9 s, its last at 65.1 s, that of the second model at 73.6 s, and from
/// 74.4 s on the camera is on the floor above (ms after the checks).
const MARBLE: u64 = 29_500;
const SECOND: u64 = 44_000;
const UNTIL: u64 = 52_000;
/// The same for the floor of a house. The player is home again 61 s after the
/// checks, and the house of the survey goes after 78 s.
const FLOOR_UNTIL: u64 = 65_000;
/// The boxes on it come after the first picture, at second 47, which shows the
/// house from inside: whatever they do, that one is there.
const BOXES: u64 = 25_500;
/// The ray tracing is asked for the floor this long after it stands, and once
/// more this long before all is taken away.
const RAYS: [u64; 2] = [10_000, 1_500];
/// Kinds that the title gives a model like ours: those it is one of, and those
/// it meets (0x17CA3AA).
const LIKE_OURS: [u64; 2] = [0x3E, 0x20_07F3_3E40];
/// The version of a model file that its store takes (+0x2C, 0x258E2A6).
const VERSION: u32 = draw::VERSION as u32;
/// How often the title had no room for the structure of a model for rays.
const NO_ROOM: usize = 0x840_DB20;

/// What a model of ours is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stuff {
    /// As the title has it for the rug, but with its own white palette.
    Rug,
    /// Without the numbers that the rug sets.
    NoNumbers,
    /// Without the name of the palette, as our first box.
    NoPalette,
    Marble,
    /// Each look as a house has it.
    Sheets,
    /// These looks, each as its stock sheet has it.
    Raw(&'static [Sheet]),
}

/// A stock material: ours after it, and as the title has it.
type Stock = (Vec<Material>, stock::Shader);

/// A model of ours.
struct Item {
    letter: char,
    /// Which box it is, and what is different about it.
    number: usize,
    what: &'static str,
    name: &'static str,
    drawn: [f32; 3],
    stuff: Stuff,
    /// Of materials that are only for instances and others, on purpose.
    mixed: bool,
    marks: Marks,
    /// When its turn may come (ms after the house's checks).
    start: u64,
    solids: Vec<Solid>,
    /// Instead of boxes.
    storey: Option<Storey>,
    /// Seen from `drawn`.
    rays: Vec<Ray>,
    /// Where it stands, once the floor there is known.
    spot: Option<Spot>,
    size: Solid,
    /// The model file and the type file, and their slots.
    paths: Vec<CString>,
    slots: [u32; 2],
    entity: [u64; 2],
    /// Since when it stands (ms).
    stood: Option<u64>,
    /// The step that failed, or none. Not set before it is done.
    done: Option<Option<u8>>,
}

fn items() -> Vec<Item> {
    let down = |x: f32, z: f32| ("", [x, 0., 1.5], [x, 0., -0.2], Some([x, 0., z]));
    let side = |x: f32, y: f32, z: f32| {
        let end = Some([0.5 * x, 0.5 * y, z]);
        ("", [0.9 * x, 0.9 * y, z], [0., 0., z], end)
    };
    let around = |z| [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].map(|(x, y)| side(x, y, z));
    let item = |number: usize, name, what, stuff, marks| Item {
        marks,
        solids: vec![[[-0.5, -0.5, 0.], [0.5, 0.5, 1.]]],
        rays: [down(0., 1.)].into_iter().chain(around(0.5)).collect(),
        ..Item::new('B', number, name, what, [ROW[number - 1], 6.9, 0.], stuff)
    };
    let own = Marks::Definition;
    vec![
        item(1, "pm_test_b1", "rug", Stuff::Rug, own),
        item(
            2,
            "pm_test_b2",
            "rug, a collision without marks: rays should go through it",
            Stuff::Rug,
            Marks::Missing,
        ),
        item(
            3,
            "pm_test_b3",
            "rug, a collision with the marks written out",
            Stuff::Rug,
            Marks::Written(LIKE_OURS),
        ),
        item(
            4,
            "pm_test_b4",
            "rug without its numbers",
            Stuff::NoNumbers,
            own,
        ),
        item(
            5,
            "pm_test_b5",
            "rug without the palette",
            Stuff::NoPalette,
            own,
        ),
        Item {
            start: MARBLE,
            ..item(6, "pm_test_b6", "marble", Stuff::Marble, own)
        },
        Item {
            letter: 'C',
            start: SECOND,
            drawn: [SECOND_AT, 6.9, 0.],
            solids: vec![
                [[-0.5, -0.5, 0.], [0.5, 0.5, 0.5]],
                [[-0.5, -0.5, 0.5], [0., 0.5, 1.]],
            ],
            // On the high half, on the low one, and around it.
            rays: [down(-0.25, 1.), down(0.25, 0.5)]
                .into_iter()
                .chain(around(0.25))
                .collect(),
            ..item(1, "pm_test_c", "rug, two boxes in one", Stuff::Rug, own)
        },
    ]
}

/// The floor of a house instead of the row, and three boxes on it.
fn one_floor() -> Result<Vec<Item>, String> {
    let house = "one floor of a house";
    let floor = Item {
        storey: Some(floor::storey()?),
        rays: floor::RAYS.to_vec(),
        ..Item::new('F', 1, floor::NAME, house, floor::CORNER, Stuff::Sheets)
    };
    // Down on its top, and on two sides: the others are close to its
    // neighbours.
    let item = |number: usize, name, what, looks, solids: Vec<Solid>| {
        let [x, y, _] = floor::BOXES[number - 1];
        let [u, v, w] = floor::CORNER;
        let top = solids.iter().fold(0f32, |z, s| z.max(s[1][2]));
        let side = |x: f32| {
            let end = Some([0.5 * x, 0., 0.25]);
            ("", [0.9 * x, 0., 0.25], [0., 0., 0.25], end)
        };
        Item {
            mixed: number == 2,
            start: BOXES,
            solids,
            rays: vec![
                ("", [0., 0., 1.5], [0., 0., 0.1], Some([0., 0., top])),
                side(1.),
                side(-1.),
            ],
            ..Item::new(
                'I',
                number,
                name,
                what,
                [u + x, v + y, w],
                Stuff::Raw(looks),
            )
        }
    };
    let low = [[-0.5, -0.5, 0.], [0.5, 0.5, 0.5]];
    Ok(vec![
        floor,
        item(
            1,
            "pm_test_i1",
            "only looks for instances, plaster below and timber above",
            &[Sheet::Plaster, Sheet::Timber],
            vec![low, [[-0.5, -0.5, 0.5], [0.5, 0.5, 1.]]],
        ),
        // Its upper part is narrow and high, to be known in another place.
        item(
            2,
            "pm_test_i2",
            "mixed, marble below and plaster above: that part should be in another place",
            &[Sheet::Pale, Sheet::Plaster],
            vec![low, [[-0.25, -0.25, 0.5], [0.25, 0.25, 1.3]]],
        ),
        item(
            3,
            "pm_test_i3",
            "the white of the pillar",
            &[Sheet::White],
            vec![[[-0.5, -0.5, 0.], [0.5, 0.5, 1.]]],
        ),
    ])
}

impl Item {
    fn new(
        letter: char,
        number: usize,
        name: &'static str,
        what: &'static str,
        drawn: [f32; 3],
        stuff: Stuff,
    ) -> Self {
        Self {
            letter,
            number,
            what,
            name,
            drawn,
            stuff,
            mixed: false,
            marks: Marks::Definition,
            start: 0,
            solids: Vec::new(),
            storey: None,
            rays: Vec::new(),
            spot: None,
            size: Solid::default(),
            paths: Vec::new(),
            slots: [0; 2],
            entity: [0; 2],
            stood: None,
            done: None,
        }
    }

    /// Of a step in the log.
    fn label(&self, step: u8) -> String {
        match self.letter {
            letter @ ('B' | 'I') => format!("{letter}{step} box {}", self.number),
            other => format!("{other}{step}"),
        }
    }

    /// The looks of a floor, in the order of its materials.
    fn looks(&self) -> Vec<Sheet> {
        let mut out = Vec::new();
        for (look, _) in self.storey.iter().flat_map(|s| &s.meshes) {
            if !out.contains(look) {
                out.push(*look);
            }
        }
        out
    }

    /// Where the model stands, seen from `drawn`.
    fn origin(&self) -> [f32; 3] {
        self.storey.as_ref().map_or([0.; 3], |s| s.origin)
    }

    /// Each box is a part of its own, in the next material.
    fn whole(&self, materials: &[Material]) -> Result<Whole, String> {
        if let Some(storey) = &self.storey {
            let own = self.looks().into_iter().zip(materials.iter().cloned());
            return storey.whole(&own.collect::<Vec<_>>());
        }
        let own = &materials[..materials.len().min(self.solids.len())];
        let part = |(i, s): (usize, &Solid)| (Model::slab(s[0], s[1], REPEAT), i % own.len());
        Ok(Whole {
            parts: self.solids.iter().enumerate().map(part).collect(),
            materials: own.to_vec(),
            solids: self.solids.clone(),
        })
    }

    /// Writes both files. Gives a line for the log.
    fn write(&mut self, dir: &Path, materials: &[Material], flags: u32) -> Result<String, String> {
        let whole = self.whole(materials)?;
        self.size = whole.size();
        let (model, _) = if self.mixed {
            draw::maybe_mixed(&whole, self.marks)?
        } else {
            draw::checked_with(&whole, self.marks)?
        };
        let kinds = looks::kinds(self.name, self.size, flags)?;
        self.paths.clear();
        let mut lines = Vec::new();
        for (kind, bytes) in [("zdr", model), ("ztyp", kinds)] {
            let name = format!("{}.{kind}", self.name);
            let path = title_path(&put_file(dir, &name, &bytes)?, false)?;
            let (_, passed) = Checked::look(&path)?;
            lines.push(format!("{name}: {} bytes, {passed:X?}", bytes.len()));
            self.paths.push(path);
        }
        let shape = match self.storey {
            None => String::new(),
            Some(_) => format!(
                "{} parts, {} materials, {} vertices, {} triangles, {} boxes; ",
                whole.parts.len(),
                whole.materials.len(),
                whole
                    .parts
                    .iter()
                    .map(|p| p.0.vertices.len())
                    .sum::<usize>(),
                whole
                    .parts
                    .iter()
                    .map(|p| p.0.indices.len() / 3)
                    .sum::<usize>(),
                whole.solids.len()
            ),
        };
        Ok(format!(
            "{shape}the check lets both through, {}",
            lines.join("; ")
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Until the house stands and nothing registers files any more.
    Quiet,
    /// B0: the grill has been asked for.
    Stock,
    /// B1: reads the rug and the sheets.
    Read,
    /// Waits until it is time for the next model.
    Turn,
    /// B2.
    Write,
    /// B3, then B4 in two parts, in the title's frame step.
    Model,
    Types,
    Mount,
    Loading,
    /// B5 and B6.
    Archetype,
    /// B7 and B8.
    Own,
    /// All go, for B9.
    Away,
    Over,
}

impl Step {
    fn number(self) -> u8 {
        match self {
            Self::Quiet | Self::Stock => 0,
            Self::Read => 1,
            Self::Turn | Self::Write => 2,
            Self::Model => 3,
            Self::Types | Self::Mount | Self::Loading => 4,
            Self::Archetype => 5,
            Self::Own => 7,
            Self::Away | Self::Over => 9,
        }
    }
}

struct Trial {
    image: usize,
    dir: PathBuf,
    step: Step,
    /// When this step began, as the script thread knows it.
    since: Option<u64>,
    /// When there was a checked house for the first time.
    house: Option<u64>,
    /// Of the model files and of the type files.
    watches: [Watch; 2],
    grill: Option<Spot>,
    grill_entity: [u64; 2],
    flags: u32,
    rug: Result<Stock, String>,
    /// As in `SHEETS`.
    sheets: Vec<Result<Usable, String>>,
    items: Vec<Item>,
    /// Where the floor of a house stands, instead of the row.
    frame: Option<floor::Frame>,
    /// Stock things beside it.
    beside: Vec<(&'static str, Spot, [u64; 2])>,
    walk: Option<floor::Walk>,
    /// The player is home again, or did not walk.
    walked: bool,
    /// How often the ray tracing was asked.
    asked: usize,
    /// Which of them it is about.
    turn: usize,
    rooms: Option<[u64; 2]>,
}

/// What the body of a loaded model says about who may meet it (0xE44EA8,
/// 0x376A3F5).
fn marks(memory: &Memory<impl Host>, key: u64) -> Option<[u64; 2]> {
    let body = archetype(memory, key)?.pointer(8);
    let b = memory.block(body, 0x28, 16)?;
    Some([b.long(0), b.long(8)])
}

fn no_room(memory: &Memory<impl Host>) -> Option<[u64; 2]> {
    let b = memory.block(memory.image, NO_ROOM, 16)?;
    Some([b.long(0), b.long(8)])
}

/// Whether a ray down to the floor meets this object.
fn met(scene: &impl Scene, spot: Option<Spot>, entity: [u64; 2]) -> bool {
    let hit = spot.and_then(|s| {
        let [x, y, z] = s.at;
        scene.hit([x, y, z + 1.5], [x, y, z - 0.2])
    });
    entity[0] != 0 && hit.is_some_and(|h| h.0 == entity)
}

impl Trial {
    /// None if nobody asked for it.
    fn begin(host: &impl Host, image: usize) -> Option<Result<Self, String>> {
        let one = asked(host, "floor");
        (one || asked(host, "box")).then(|| {
            let other = ["measure", "load"].iter().any(|t| asked(host, t));
            if other || one && asked(host, "box") {
                return Err("the other tests need runs of their own".into());
            }
            let items = if one { one_floor()? } else { items() };
            let memory = Memory { host, image };
            let build = memory.build();
            if build != Some((STAMP, IMAGE_SIZE)) {
                return Err(format!("another build of the title: {build:X?}"));
            }
            let dir = host
                .var("LARP_DATA_DIR")
                .ok_or("LARP_DATA_DIR, the test copy's own folder, is not set")?;
            let dir = PathBuf::from(dir);
            if !of_a_test_copy(&dir) {
                return Err(format!(
                    "LARP_DATA_DIR is no test copy's folder: {}",
                    dir.display()
                ));
            }
            host.say(&format!(
                "{}: on, title calls in the frame step at title+{FRAME:x}; files go to {}",
                if one { "floor" } else { "box" },
                dir.join(FOLDER).display()
            ));
            Ok(Self {
                image,
                dir,
                step: Step::Quiet,
                since: None,
                house: None,
                watches: [DRAWABLES, TYPES].map(Watch::new),
                grill: None,
                grill_entity: [0; 2],
                flags: 0,
                rug: Err(String::new()),
                sheets: Vec::new(),
                items,
                frame: None,
                beside: Vec::new(),
                walk: None,
                walked: false,
                asked: 0,
                turn: 0,
                rooms: None,
            })
        })
    }

    fn next(&mut self, step: Step) {
        self.step = step;
        self.since = None;
    }

    fn is_floor(&self) -> bool {
        self.items[0].storey.is_some()
    }

    fn until(&self) -> u64 {
        if self.is_floor() { FLOOR_UNTIL } else { UNTIL }
    }

    /// The model that a step is about. Steps 0, 1 and 9 are about none.
    fn label(&self, step: u8) -> String {
        match self.items.get(self.turn) {
            Some(item) if (2..=8).contains(&step) => item.label(step),
            _ => format!("{}{step}", self.items[0].letter),
        }
    }

    /// `step`: only its number.
    fn fail(&mut self, host: &impl Host, step: u8, why: &str) {
        let label = self.label(step);
        if (2..=8).contains(&step) {
            host.say(&format!("{label} FAILED: {why}"));
            self.done(Some(step));
        } else {
            host.say(&format!("{label} FAILED: {why}; stopped"));
            self.next(Step::Away);
        }
    }

    fn passed(&self, host: &impl Host, step: u8, line: &str) {
        host.say(&format!("{} passed: {line}", self.label(step)));
    }

    /// With this model, and on to the next one.
    fn done(&mut self, failed: Option<u8>) {
        if let Some(item) = self.items.get_mut(self.turn) {
            item.done = Some(failed);
        }
        self.turn += 1;
        self.next(Step::Turn);
    }

    /// What became of each model.
    fn verdict(&self) -> String {
        let one = |i: &Item| {
            let name = match i.letter {
                'B' | 'I' => format!("box {}", i.number),
                'C' => "two boxes in one".into(),
                _ => floor::NAME.into(),
            };
            let end = match (i.done, i.marks) {
                (None, _) => "not tried".into(),
                (Some(None), Marks::Missing) => "passed, but should not be solid".into(),
                (Some(None), _) => "passed".into(),
                (Some(Some(8)), Marks::Missing) => "failed at 8 as it should".into(),
                (Some(Some(step)), _) => format!("FAILED at {step}"),
            };
            format!("{name} ({}) {end}", i.what)
        };
        let mut all: Vec<_> = self.items.iter().map(one).collect();
        if self.is_floor() {
            all.push(match &self.walk {
                None => "the player did not walk".into(),
                Some(w) if w.failed > 0 => format!("{} looks at the player FAILED", w.failed),
                Some(w) if w.done() => "the player walked as wanted".into(),
                Some(_) => "the player's walk was cut short".into(),
            });
        }
        all.join("; ")
    }

    /// The sheet of a look, as it is.
    fn sheet(&self, look: Sheet) -> Result<&Usable, String> {
        let at = Sheet::ALL.iter().position(|l| *l == look);
        let own = at.and_then(|at| self.sheets.get(at));
        own.ok_or("no sheet was read")?
            .as_ref()
            .map_err(Clone::clone)
    }

    /// What a model is made of, and the stock materials it goes by.
    fn stuff(&self, item: &Item) -> Result<(Vec<Material>, Vec<stock::Shader>), String> {
        let stuff = item.stuff;
        let looks = match stuff {
            Stuff::Sheets => item.looks(),
            Stuff::Raw(looks) => looks.to_vec(),
            _ => Vec::new(),
        };
        if !looks.is_empty() {
            let found = looks.into_iter().map(|l| {
                let own = self.sheet(l);
                own.cloned().map_err(|e| format!("no {l:?}: {e}"))
            });
            let found = found.collect::<Result<Vec<_>, _>>()?;
            return Ok(found.into_iter().map(|u| (u.material, u.shader)).unzip());
        }
        if stuff == Stuff::Marble {
            let marble = self.sheet(Sheet::Pale);
            let marble = marble.map_err(|e| format!("no marble: {e}"))?.clone();
            return Ok((vec![marble.material], vec![marble.shader]));
        }
        let (all, shader) = self.rug.as_ref().map_err(Clone::clone)?;
        let mut all = all.clone();
        for m in &mut all {
            let before = (m.textures.len(), m.values.len());
            match stuff {
                Stuff::Rug | Stuff::Marble | Stuff::Sheets | Stuff::Raw(_) => continue,
                Stuff::NoNumbers => {
                    m.values.clear();
                    m.buffers.clear();
                }
                Stuff::NoPalette => m.textures.retain(|t| t.0 != PALETTE),
            }
            if before == (m.textures.len(), m.values.len()) {
                return Err(format!("{stuff:?}: the material has nothing to leave out"));
            }
        }
        Ok((all, vec![shader.clone()]))
    }

    /// Steps 3 and 4: the calls that change something in the title. Only from
    /// its frame step.
    fn load(&mut self, host: &impl Host, loader: &impl Loader) {
        let memory = Memory {
            host,
            image: self.image,
        };
        let (kind, step) = match self.step {
            Step::Model => (0, 3),
            Step::Types | Step::Mount => (1, 4),
            _ => return,
        };
        let item = &self.items[self.turn];
        let path = &item.paths[kind];
        if self.step == Step::Mount {
            let file = match Checked::look(path) {
                Ok((file, _)) => file,
                Err(why) => return self.fail(host, step, &why),
            };
            host.say(&format!(
                "{} asks for the file now, on thread {}",
                item.label(step),
                host.thread()
            ));
            loader.mount(self.image, &file);
            return self.next(Step::Loading);
        }
        let watch = &mut self.watches[kind];
        // Else the script thread goes on waiting, or gives up.
        if !watch.still(&memory) {
            return;
        }
        let (name, key) = (item.name, mm3(item.name));
        let find = || match kind {
            0 => model_file(&memory, key),
            _ => type_file(&memory, name),
        };
        let label = item.label(step);
        match register(&memory, loader, watch, path, [&label; 2], find) {
            Ok(slot) => {
                self.items[self.turn].slots[kind] = slot;
                self.next(if kind == 0 { Step::Types } else { Step::Mount });
            }
            Err((_, why)) => self.fail(host, step, &why),
        }
    }

    /// The floor at a point of the drawing. `Err` as long as there is no house.
    fn floor(scene: &impl Scene, drawn: [f32; 3]) -> Option<Result<Spot, String>> {
        let Spot { at, heading } = scene.place(drawn)?;
        let [x, y, z] = at;
        let hit = scene.hit([x, y, z + 1.5], [x, y, z - 0.7]);
        Some(match hit {
            // Else something stands there.
            Some((_, [_, _, floor])) if (floor - z).abs() < 0.1 => Ok(Spot {
                at: [x, y, floor],
                heading,
            }),
            _ => Err(format!(
                "no free floor at {at:?}, a ray down meets {hit:X?}"
            )),
        })
    }

    /// B1: what our mesh has to look like, from the rug.
    fn read(&mut self, host: &impl Host) -> Result<(), String> {
        let b1 = self.label(1);
        let memory = Memory {
            host,
            image: self.image,
        };
        let key = mm3(RUG);
        let a = archetype(&memory, key).ok_or("the title does not know the rug")?;
        let size = [a.floats(0x30), a.floats(0x40)];
        let at = stock::drawable(&memory, key).map_err(|e| format!("the rug: {e}"))?;
        let parts = stock::parts(&memory, at)?;
        let mut found = Vec::new();
        for (part, number) in &parts {
            let shader = stock::shader(&memory, at, *number)?;
            let mesh = stock::mesh(&memory, *part)?;
            let tried = stock::try_out(&mesh, size)
                .map_err(|e| format!("part {} of the rug: {e}", found.len()))?;
            for line in &tried.lines {
                host.say(&format!("{b1} rug part {}: {line}", found.len()));
            }
            found.push((shader, tried));
        }
        let places: Vec<_> = found.iter().flat_map(|f| f.0.places()).collect();
        let keys = stock::keys(&memory, &places);
        let mut rest = &keys[..];
        let mut own = |shader: &stock::Shader| {
            let (own, more) = rest.split_at(shader.places().len());
            rest = more;
            own
        };

        let mut form: Option<super::draw::Form> = None;
        let mut materials = Vec::new();
        for (i, (shader, tried)) in found.iter().enumerate() {
            let keys = own(shader);
            host.say(&format!("{b1} rug part {i}: {}", shader.line(keys)));
            if shader.effect() != found[0].0.effect() {
                continue;
            }
            if let Some(why) = shader.not_in_rays() {
                return Err(why.into());
            }
            let both = match &form {
                None => tried.form.clone(),
                Some(form) => {
                    let (both, line) = stock::common(form, &tried.form)?;
                    host.say(&format!("{b1} rug: {line}"));
                    both
                }
            };
            form = Some(both);
            materials.push(shader.material(keys, tried.form.clone()));
        }
        let form = form.ok_or("the rug has no part")?;
        for m in &mut materials {
            m.form = form.clone();
        }
        self.sheets = looks::read(&memory, &SHEETS, |l| host.say(&format!("{b1} {l}")));
        let version = memory.block(self.image, DRAWABLES + 0x2C, 4);
        let version = version.map(|b| b.word(0));
        if version != Some(VERSION) {
            return Err(format!(
                "the store of the models wants version {version:X?}"
            ));
        }
        self.passed(
            host,
            1,
            &format!(
                "all {} parts of the rug come back out of our packer, {} materials with {:?} textures",
                found.len(),
                materials.len(),
                materials.iter().map(|m| m.textures.len()).collect::<Vec<_>>()
            ),
        );
        self.rug = Ok((materials, found[0].0.clone()));
        self.lay(host)
    }

    /// The floor gets its looks as every drawn house does, with a line for each.
    fn lay(&mut self, host: &impl Host) -> Result<(), String> {
        let Some(storey) = &mut self.items[0].storey else {
            return Ok(());
        };
        let sheets = self.sheets.iter().cloned();
        let looks = Looks::of(Sheet::ALL.into_iter().zip(sheets));
        for line in looks.lines() {
            host.say(&format!("F1 {line}"));
        }
        *storey = looks.dress(storey)?;
        Ok(())
    }

    /// B7: what the title has made of our materials, against the stock ones.
    fn became(&self, memory: &Memory<impl Host>) -> Vec<String> {
        let item = &self.items[self.turn];
        let bad = |why: String| format!("our material cannot be read: {why}");
        let stock = match self.stuff(item) {
            Ok((_, stock)) => stock,
            Err(why) => return vec![bad(why)],
        };
        let one = |(n, stock): (usize, &stock::Shader)| {
            let ours = stock::drawable(memory, mm3(item.name));
            let ours = ours.and_then(|at| stock::shader(memory, at, n));
            let line = ours.map_or_else(bad, |o| o.against(stock));
            match item.looks().get(n) {
                Some(look) => format!("look {look:?}: {line}"),
                None => line,
            }
        };
        stock.iter().enumerate().map(one).collect()
    }

    /// B8.
    fn solid(&self, scene: &impl Scene) -> Result<String, String> {
        let item = &self.items[self.turn];
        let size = scene.size(mm3(item.name));
        let close = size.is_some_and(|(min, max)| {
            (0..3).all(|i| {
                (min[i] - item.size[0][i]).abs() <= CLOSE
                    && (max[i] - item.size[1][i]).abs() <= CLOSE
            })
        });
        let foot = item.spot.ok_or("no place")?.at[2] - item.origin()[2];
        let world = |p: [f32; 3]| {
            let drawn = [item.drawn[0] + p[0], item.drawn[1] + p[1], 0.];
            let [x, y, _] = scene.place(drawn)?.at;
            Some([x, y, foot + p[2]])
        };
        let mut far = Vec::new();
        let mut good = close;
        for (what, from, to, end) in &item.rays {
            let (Some(from), Some(to)) = (world(*from), world(*to)) else {
                return Err("the house is gone".into());
            };
            let hit = scene.hit(from, to);
            let name = |line: String| match *what {
                "" => line,
                what => format!("{what} {line}"),
            };
            let Some(end) = end.and_then(world) else {
                // A door.
                good &= hit.is_none();
                far.push(name(match hit {
                    None => "is open".into(),
                    Some(_) => format!("is NOT open, {hit:X?}"),
                }));
                continue;
            };
            let miss = hit.map(|(entity, p)| {
                let d: f32 = (0..3).map(|i| (p[i] - end[i]).powi(2)).sum();
                (entity == item.entity, d.sqrt())
            });
            good &= miss.is_some_and(|m| m.0 && m.1 <= MISS);
            far.push(name(match miss {
                Some((true, d)) => format!("{:.1} mm", d * 1000.),
                Some((false, _)) => format!("another object, {hit:X?}"),
                None => "nothing".into(),
            }));
        }
        // If it is not, the rays say nothing about ours.
        let grill = match met(scene, self.grill, self.grill_entity) {
            true => "is",
            false => "is NOT",
        };
        let line = format!(
            "size {size:?}; {} rays miss the sides by {}; the stock grill {grill} solid",
            far.len(),
            far.join(", ")
        );
        if good { Ok(line) } else { Err(line) }
    }

    /// F0: whether there is free ground for the floor, and its place there.
    fn settle(&mut self, host: &impl Host, scene: &mut impl Scene) -> Result<(), String> {
        let frame = floor::Frame::of(scene).ok_or("the house is gone")?;
        let line = floor::ground(scene, &frame)?;
        host.say(&format!("F0 ground: {line}"));
        let item = &mut self.items[0];
        let spot = frame.spot(item.origin(), 0.);
        item.spot = Some(spot);
        host.say(&format!(
            "F0: {}, its corner at {:?}, its middle at {:?}",
            item.what,
            frame.world([0.; 3]),
            spot.at
        ));
        for (name, at, turn) in floor::BESIDE {
            let spot = frame.spot(at, turn);
            scene.make(mm3(name), spot);
            self.beside.push((name, spot, [0; 2]));
        }
        for (item, at) in self.items[1..].iter_mut().zip(floor::BOXES) {
            let spot = frame.spot(at, 0.);
            item.spot = Some(spot);
            host.say(&format!(
                "{}: {}, at {:?}",
                item.label(0),
                item.what,
                spot.at
            ));
        }
        self.frame = Some(frame);
        Ok(())
    }

    /// Step 7: what the title goes by for the places of our parts.
    fn placed(&self, memory: &Memory<impl Host>) -> String {
        let item = &self.items[self.turn];
        let label = self.label(7);
        match stock::placed(memory, mm3(item.name)) {
            Ok(line) => format!("{label}: {line}"),
            Err(line) if item.mixed => format!("{label}: {line}, as wanted here"),
            Err(line) => format!("{label} FAILED: {line}; goes on"),
        }
    }

    /// Whether all things beside the floor stand, or do not come.
    fn all_there(&mut self, host: &impl Host, scene: &impl Scene, late: bool) -> bool {
        let looks = self.beside.iter().map(|b| scene.look(mm3(b.0), b.1.at));
        let looks: Vec<_> = looks.collect();
        if looks.contains(&Look::Waiting) && !late {
            return false;
        }
        for (thing, look) in self.beside.iter_mut().zip(looks) {
            match look {
                Look::Stands(entity) => thing.2 = entity,
                other => host.say(&format!("F0 FAILED: no {}: {other:?}; goes on", thing.0)),
            }
        }
        true
    }

    /// R4 to R6: whether the ray tracing has the floor. The stock grill is the
    /// control: without a record of it, the lines say nothing about ours.
    fn rays(&mut self, host: &impl Host, now: u64) {
        let house = self.house.unwrap_or(now);
        let stood = self.items[0].stood.unwrap_or(house);
        let times = [stood + RAYS[0], house + self.until() - RAYS[1]];
        if !self.is_floor() || times.get(self.asked).is_none_or(|t| now < *t) {
            return;
        }
        self.asked += 1;
        let memory = Memory {
            host,
            image: self.image,
        };
        let models = [
            ("grill", mm3(GRILL)),
            ("marble sheet", mm3(SHEETS[0])),
            (floor::NAME, mm3(floor::NAME)),
        ];
        for line in rays::lines(&memory, &models) {
            host.say(&line);
        }
    }

    /// W1 to W5, when the floor stands and nothing else is to be done.
    fn walk(&mut self, host: &impl Host, scene: &mut impl Scene, now: u64) {
        let house = self.house.unwrap_or(now);
        let Some(frame) = self
            .frame
            .filter(|_| !self.walked && now >= house + floor::WALK)
        else {
            return;
        };
        if self.walk.is_none() {
            // Nobody is sent onto a floor that is not there.
            let [from, to] = [1.5, -0.4].map(|z| frame.world([2.2, 1.5, z]));
            let hit = scene.hit(from, to);
            let entity = self.items[0].entity;
            let solid = hit.is_some_and(|(e, at)| {
                e == entity && (at[2] - frame.world([0.; 3])[2]).abs() <= MISS
            });
            self.walk = floor::Walk::begin(scene, now).filter(|_| solid);
            if self.walk.is_none() {
                host.say(&format!(
                    "W1 to W5 are left out: no player, or no floor under their place, {hit:X?}"
                ));
                self.walked = true;
                return;
            }
        }
        if let Some(walk) = &mut self.walk {
            for line in walk.step(scene, &frame, now) {
                host.say(&line);
            }
            self.walked = walk.done();
        }
    }

    /// On the mod's script thread.
    fn script(&mut self, host: &impl Host, scene: &mut impl Scene, now: u64) {
        if self.step == Step::Over {
            return;
        }
        let since = *self.since.get_or_insert(now);
        let memory = Memory {
            host,
            image: self.image,
        };
        let late = self.house.is_some_and(|house| now >= house + self.until());
        if late && self.step != Step::Away {
            if let Some(item) = self.items.get_mut(self.turn) {
                let step = self.step.number();
                item.done = Some(Some(step));
                host.say(&format!("{} FAILED: no time left", item.label(step)));
            }
            return self.next(Step::Away);
        }
        // Until the last file is registered.
        if !matches!(self.step, Step::Away) {
            for watch in &mut self.watches {
                watch.look(&memory, now);
            }
        }
        let grill = mm3(GRILL);
        let own = self.items.get(self.turn).map_or(0, |i| mm3(i.name));
        match self.step {
            Step::Quiet => {
                if scene.place(GRILL_AT).is_none() {
                    self.since = None;
                    return;
                }
                if let Some(w) = self.watches.iter().find(|w| !w.rested) {
                    if now >= since + RESTLESS {
                        let why = w.restless();
                        self.fail(host, 0, &why);
                    }
                    return;
                }
                match Self::floor(scene, GRILL_AT) {
                    Some(Ok(spot)) => self.grill = Some(spot),
                    Some(Err(why)) => return self.fail(host, 0, &why),
                    None => return self.fail(host, 0, "the house is gone"),
                }
                self.house = Some(since);
                if self.is_floor()
                    && let Err(why) = self.settle(host, scene)
                {
                    return self.fail(host, 0, &why);
                }
                for item in self.items.iter_mut().filter(|i| i.spot.is_none()) {
                    match Self::floor(scene, item.drawn) {
                        Some(Ok(spot)) => {
                            item.spot = Some(spot);
                            let (label, at) = (item.label(0), spot.at);
                            host.say(&format!("{label}: {}, at {at:?}", item.what));
                        }
                        other => {
                            let why = other.and_then(Result::err);
                            let why = why.unwrap_or_else(|| "the house is gone".into());
                            item.done = Some(Some(0));
                            host.say(&format!("{} FAILED: {why}; left out", item.label(0)));
                        }
                    }
                }
                if let Some(spot) = self.grill {
                    scene.make(grill, spot);
                }
                self.next(Step::Stock);
            }
            Step::Stock => match self.grill.map(|s| scene.look(grill, s.at)) {
                Some(Look::Stands(_)) if !self.all_there(host, scene, now >= since + STAND) => {}
                Some(Look::Stands(entity)) => {
                    self.grill_entity = entity;
                    let a = archetype(&memory, grill);
                    let kind = a.as_ref().map(|a| a.byte(0x84) & (7 | PHYSICS));
                    let line = a.as_ref().map_or_else(|| "not found".into(), words);
                    if kind != Some(DRAWABLE | PHYSICS) {
                        return self.fail(host, 0, &format!("the grill's archetype: {line}"));
                    }
                    self.flags = a.map_or(0, |a| a.word(0x50));
                    let line = format!(
                        "the grill stands at {:?}, {entity:X?}; {line}; marks of its body {:X?}",
                        self.grill.map(|s| s.at),
                        marks(&memory, grill)
                    );
                    self.passed(host, 0, &line);
                    self.next(Step::Read);
                }
                Some(Look::Waiting) if now < since + STAND => {}
                other => self.fail(host, 0, &format!("no grill: {other:?}")),
            },
            Step::Read => match self.read(host) {
                Ok(()) => {
                    self.rooms = no_room(&memory);
                    self.next(Step::Turn);
                }
                Err(why) => self.fail(host, 1, &why),
            },
            Step::Turn => {
                let house = self.house.unwrap_or(now);
                match self.items.get(self.turn) {
                    // Until the pictures are taken.
                    None => {
                        self.rays(host, now);
                        self.walk(host, scene, now);
                    }
                    Some(item) if now < house + item.start => {}
                    Some(item) => {
                        if item.letter == 'C'
                            && let Some(before) = self.rooms.take()
                        {
                            let now = no_room(&memory);
                            host.say(&format!(
                                "B8 no room for rays: {before:?} before, {now:?} now"
                            ));
                        }
                        // There is no floor for it.
                        if item.done.is_some() {
                            self.turn += 1;
                        } else {
                            self.next(Step::Write);
                        }
                    }
                }
            }
            Step::Write => {
                let stuff = self.stuff(&self.items[self.turn]);
                let materials = stuff.map(|s| s.0);
                let (item, flags) = (&mut self.items[self.turn], self.flags);
                match materials.and_then(|m| item.write(&self.dir, &m, flags)) {
                    Ok(line) => {
                        self.passed(host, 2, &line);
                        self.next(Step::Model);
                    }
                    Err(why) => self.fail(host, 2, &why),
                }
            }
            Step::Model | Step::Types | Step::Mount => {
                let kind = usize::from(self.step != Step::Model);
                let watch = &self.watches[kind];
                if !watch.rested && now < since + RESTLESS {
                    return;
                }
                let step = 3 + kind as u8;
                if !watch.rested {
                    let why = watch.restless();
                    self.fail(host, step, &why);
                } else if now >= since.max(watch.same + super::trial::QUIET) + LOAD {
                    self.fail(host, step, "the title's frame step did not run");
                }
            }
            Step::Loading => {
                if memory
                    .object(TYPES, self.items[self.turn].slots[1])
                    .is_some()
                {
                    self.passed(host, 4, &format!("loaded within {} ms", now - since));
                    self.next(Step::Archetype);
                } else if now >= since + LOAD {
                    self.fail(host, 4, "the file is not loaded");
                }
            }
            Step::Archetype => {
                let Some(a) = archetype(&memory, own) else {
                    if now >= since + LOAD {
                        self.fail(host, 5, "the title does not know the model");
                    }
                    return;
                };
                let line = format!("{}, +78 {:08X}", words(&a), a.word(0x78));
                let item = &self.items[self.turn];
                if let Some(why) = not_ours(&memory, item.name, item.slots[0], &a) {
                    return self.fail(host, 5, &format!("{line}; {why}"));
                }
                self.passed(host, 5, &line);
                let known = scene.known(own);
                if known != [true; 2] {
                    return self.fail(host, 6, &format!("in the image, an object: {known:?}"));
                }
                self.passed(host, 6, "both natives say yes");
                if let Some(spot) = self.items[self.turn].spot {
                    scene.make(own, spot);
                }
                self.next(Step::Own);
            }
            Step::Own => {
                let at = self.items[self.turn].spot.map(|s| s.at);
                match at.map(|at| scene.look(own, at)) {
                    Some(Look::Stands(entity)) => {
                        let ms = now - since;
                        if self.items[self.turn].stood.is_none() {
                            let item = &mut self.items[self.turn];
                            (item.entity, item.stood) = (entity, Some(now));
                            let passes = stock::passes(&memory, own);
                            let mut line = format!(
                                "ours stands at {at:?} after {ms} ms, {entity:X?}; passes {passes:X?}"
                            );
                            if let Some(frame) = self.frame {
                                let ours = self.items.iter().filter(|i| i.entity[0] != 0);
                                let lamp = scene.lamp(Some(frame.world(floor::LIGHT)));
                                line += &format!(
                                    "; objects of ours: {}; a lamp of the house shines in it: {lamp}",
                                    ours.count()
                                );
                            }
                            self.passed(host, 7, &line);
                            for line in self.became(&memory) {
                                host.say(&format!("{}: {line}", self.label(7)));
                            }
                            host.say(&self.placed(&memory));
                        }
                        let (good, line) = match self.solid(scene) {
                            Ok(line) => (true, line),
                            Err(line) => (false, line),
                        };
                        // Its body may come later than the object.
                        let stood = self.items[self.turn].stood.unwrap_or(now);
                        if !good && now < stood + BODY {
                            return;
                        }
                        let marks = marks(&memory, own);
                        let line = format!("{line}; marks of the body {marks:X?}, after {ms} ms");
                        if good {
                            self.passed(host, 8, &line);
                            self.done(None);
                        } else {
                            // It can still be seen, and that is half the test.
                            self.fail(host, 8, &format!("{line}; stays for its pictures"));
                        }
                    }
                    Some(Look::Waiting) if now < since + STAND => {}
                    other => self.fail(host, 7, &format!("no object: {other:?}")),
                }
            }
            Step::Away => {
                let ours = self.items.iter();
                let ours = ours.filter_map(|i| Some((mm3(i.name), i.spot?, i.entity)));
                let stood = self.grill.map(|s| (grill, s, self.grill_entity));
                let beside = self.beside.iter().map(|b| (mm3(b.0), b.1, b.2));
                let all: Vec<_> = stood.into_iter().chain(beside).chain(ours).collect();
                if since == now {
                    if let Some(walk) = &mut self.walk {
                        walk.home(scene);
                    }
                    if self.is_floor() {
                        scene.lamp(None);
                        let (before, now) = (self.rooms.take(), no_room(&memory));
                        host.say(&format!(
                            "F9 no room for rays: {before:?} before, {now:?} now"
                        ));
                    }
                    for (model, spot, _) in &all {
                        scene.remove(*model, spot.at);
                    }
                    return;
                }
                let gone = |a: &&(u64, Spot, [u64; 2])| scene.look(a.0, a.1.at) == Look::Gone;
                let left = all.len() - all.iter().filter(gone).count();
                let entities: Vec<_> = all.iter().map(|a| a.2).filter(|e| e[0] != 0).collect();
                let solid = all.iter().filter(|a| met(scene, Some(a.1), a.2));
                let solid = solid.count();
                let line = format!("{left} objects left, {solid} still solid");
                let good = left == 0 && solid == 0 && scene.settled(&entities);
                if good || now >= since + STAND {
                    let end = if good { "passed" } else { "FAILED" };
                    host.say(&format!("{} {end}: {line}", self.label(9)));
                    let test = if self.is_floor() { "floor" } else { "(b)" };
                    host.say(&format!("test {test} is over: {}", self.verdict()));
                    self.next(Step::Over);
                }
            }
            Step::Over => {}
        }
    }
}

static ON: AtomicBool = AtomicBool::new(false);
static TRIAL: Mutex<Option<Trial>> = Mutex::new(None);

/// Once, with the title mapped at `image`.
pub(super) fn install(image: usize) {
    match Trial::begin(&Title, image) {
        None => {}
        Some(Err(why)) => Title.say(&format!("box or floor: refused, {why}")),
        Some(Ok(trial)) => {
            if let Err(e) = Title.hook(image + FRAME, image + FRAME_END) {
                Title.say(&format!("box: refused, the title's frame step: {e}"));
                return;
            }
            *TRIAL.lock().unwrap_or_else(|e| e.into_inner()) = Some(trial);
            ON.store(true, Ordering::Release);
        }
    }
}

/// In front of the title's frame step. Never waits.
pub(super) fn on_frame() {
    if ON.load(Ordering::Acquire)
        && let Ok(mut guard) = TRIAL.try_lock()
        && let Some(trial) = guard.as_mut()
    {
        trial.load(&Title, &Title);
    }
}

/// From the rooms' work.
///
/// # Safety
/// As of shopmodeltrial.rs's `tick`, which calls it.
pub(super) unsafe fn tick(image: usize, handler: usize, rooms: &mut super::super::Rooms, now: u64) {
    if !ON.load(Ordering::Acquire) {
        return;
    }
    let Ok(mut guard) = TRIAL.try_lock() else {
        return;
    };
    if let Some(trial) = guard.as_mut() {
        let mut stage = Stage {
            image,
            handler,
            rooms,
            now,
        };
        trial.script(&Title, &mut stage, now);
        if trial.step == Step::Over {
            ON.store(false, Ordering::Release);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::stock::tests::{IMAGE, Parts, made_up_rug};
    use super::super::trial::{NO_INDEX, RESOURCES, SCRIPTS, tests::Folder};
    use super::super::{Calls, TASKS, checkdraw, types};
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::sync::atomic::AtomicUsize;

    const HEAP: usize = 0x2_0000_0000;
    const TABLES: usize = 0x2_4000_0000;
    const RUG_AT: usize = 0x3_0000_0000;
    const MARBLE_AT: usize = 0x6_0000_0000;
    const STORE: u32 = 3;
    const FIRST: [u32; 2] = [0x100, 0x200];
    const STORES: [usize; 2] = [DRAWABLES, TYPES];
    const FLOOR: f32 = 30.018;
    /// The ground beside the house, for the floor of a house.
    const MEADOW: f32 = 31.72;

    /// What goes wrong in the made-up title.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(in super::super) enum Break {
        Nothing,
        Restless,
        /// Something stands in the place of the grill, of box 3, or of the
        /// second model.
        NoFloor,
        NoFloorThree,
        NoSecondFloor,
        NoGrill,
        OtherGrill,
        NoRug,
        OtherRug,
        Hidden,
        ByIndex,
        NoMarble,
        NoView,
        OtherVersion,
        ModelTaken,
        NotRegistered,
        OtherIndex,
        NoResource,
        TasksRun,
        ScriptsRun,
        Full,
        TypeTaken,
        NoFrame,
        NotLoaded,
        NoArchetype,
        OtherAsset,
        RaysFile,
        NotAnObject,
        NotMade,
        OtherSize,
        OtherSolid,
        /// Our objects have no body in their first 1.5 s.
        LateBody,
        /// The title takes no notice of the marks.
        AllSolid,
        NotRemoved,
        StillSolid,
        /// The same for the second model.
        SecondTaken,
        SecondNotMade,
        SecondOtherSolid,
        /// For the floor of a house: another ground, no stone panel, no
        /// player, or one who falls through all of it or only walks through
        /// its walls.
        NoGround,
        NoGrey,
        NoPlayer,
        Ghost,
        ThinWalls,
        /// The ray tracing has no record of the floor, or none of the grill.
        NotInRays,
        GrillNotInRays,
        /// No stock effect is only for instances, or all are, or the title does
        /// not notice that all of ours are.
        NoInstances,
        OnlyInstances,
        NoBit,
    }

    pub(in super::super) struct World {
        pub wrong: Break,
        pub vars: Vec<(&'static str, String)>,
        pub parts: Parts,
        pub lines: RefCell<Vec<String>>,
        pub calls: RefCell<Vec<String>>,
        pub thread: Cell<u32>,
        /// Solid boxes by model, and the marks of its body.
        solids: RefCell<Vec<(u64, Vec<Solid>, [u64; 2])>>,
    }

    impl World {
        fn new(wrong: Break, dir: &Path) -> Self {
            Self::with(wrong, dir, [[21, 32], [29, 32]])
        }

        /// No task and no script runs any more.
        pub(in super::super) fn rest(&self) {
            for (i, (_, flag)) in TASKS.into_iter().enumerate() {
                self.parts.write(HEAP + 0x80_0000 + 0x1000 * i + flag, &[0]);
            }
            self.parts.write(IMAGE + SCRIPTS, &[0]);
        }

        /// `free`: places for files and for names, in each store.
        pub(in super::super) fn with(wrong: Break, dir: &Path, free: [[u32; 2]; 2]) -> Self {
            let p = Parts::default();
            p.put(IMAGE + 0x3C, &0x100u32.to_le_bytes());
            let mut head = vec![0; 0x54];
            head[..4].copy_from_slice(b"PE\0\0");
            head[8..12].copy_from_slice(&STAMP.to_le_bytes());
            head[0x50..].copy_from_slice(&IMAGE_SIZE.to_le_bytes());
            p.put(IMAGE + 0x100, &head);
            for (i, (group, flag)) in TASKS.into_iter().enumerate() {
                let at = HEAP + 0x80_0000 + 0x1000 * i;
                p.put(IMAGE + group, &at.to_le_bytes());
                p.put(at, &vec![0; flag + 1]);
                p.write(at + flag, &[u8::from(wrong == Break::TasksRun)]);
            }
            p.put(IMAGE + SCRIPTS, &[u8::from(wrong == Break::ScriptsRun)]);
            p.put(IMAGE + RESOURCES, &(HEAP + 0x90_0000).to_le_bytes());
            p.put(HEAP + 0x90_0000, &[0; 0x100]);
            p.put(IMAGE + NO_ROOM, &[0; 16]);
            // Both stores: names in three buckets, no name yet. The rug, the
            // grill and the sheets have slots of the first one.
            for (i, store) in STORES.into_iter().enumerate() {
                let (heap, [files, names]) = (TABLES + 0x1000_0000 * i, free[i]);
                let taken: Vec<u32> = match i {
                    0 => (0..3).chain(0x18..0x20).collect(),
                    _ => (0..3).collect(),
                };
                let used = taken.len() as u32;
                p.put(IMAGE + store, &[0; 0xA8]);
                p.long(IMAGE + store + 0x38, heap);
                p.word(IMAGE + store + 0x40, 16);
                p.long(IMAGE + store + 0x60, heap + 0x80_0000);
                p.put(heap, &vec![0; 16 * (used + files).max(32) as usize]);
                p.put(heap + 0x80_0000, &vec![0; (used + files) as usize / 8 + 4]);
                let mut end = IMAGE + store + 0x58;
                for n in (0..used + files).filter(|n| !taken.contains(n)) {
                    p.word(end, n);
                    end = heap + 16 * n as usize;
                }
                p.word(end, u32::MAX - 1);
                p.word(IMAGE + store + 8, FIRST[i]);
                p.word(IMAGE + store + 0xC, STORE);
                p.word(IMAGE + store + 0x48, used);
                let (size, next) = if i == 0 { (16, 12) } else { (12, 8) };
                let list = heap + 0x100_0000;
                p.long(IMAGE + store + 0x80, list);
                p.long(IMAGE + store + 0x90, heap + 0x200_0000);
                p.word(IMAGE + store + 0x98, 3);
                p.put(list, &vec![0; size * names as usize + 4]);
                p.put(heap + 0x200_0000, &[0xFF; 12]);
                let mut end = IMAGE + store + 0x9C;
                for n in 0..names as usize {
                    p.word(end, n as u32);
                    end = list + size * n + next;
                }
                p.word(end, u32::MAX);
            }
            let version = VERSION + u32::from(wrong == Break::OtherVersion);
            p.word(IMAGE + DRAWABLES + 0x2C, version);
            if wrong == Break::Full {
                p.word(IMAGE + DRAWABLES + 0x58, u32::MAX - 1);
            }
            // The rug and the grill.
            let kind = if wrong == Break::ByIndex { 0x0E } else { 0x12 };
            p.effect(HEAP + 0x30_0000, wrong == Break::Hidden, kind);
            p.archetypes(HEAP + 0x40_0000);
            let rug = made_up_rug(true);
            if wrong != Break::NoRug {
                p.archetype(mm3(RUG), 0x2A, STORE << 22 | 1, rug.size());
            }
            let bytes = draw::checked(&rug).unwrap().0;
            p.loaded(&bytes, RUG_AT);
            p.fill(DRAWABLES, 1, RUG_AT);
            // The marble sheet, with the same mesh.
            let bytes_of = |own: &draw::Whole| draw::checked(own).unwrap().0;
            if wrong != Break::NoMarble {
                let mut own = rug.clone();
                if wrong == Break::OnlyInstances {
                    own.materials.iter_mut().for_each(|m| m.marks.0 = 0x8000);
                }
                let bytes = bytes_of(&own);
                p.archetype(mm3(SHEETS[0]), 0x2A, STORE << 22 | 0x18, rug.size());
                p.loaded(&bytes, MARBLE_AT);
                p.fill(DRAWABLES, 0x18, MARBLE_AT);
            }
            for (i, name) in SHEETS.iter().enumerate().skip(1) {
                if wrong == Break::NoGrey && i == 1 {
                    continue;
                }
                let (slot, at) = (0x18 + i, MARBLE_AT + 0x1000_0000 * i);
                p.archetype(mm3(name), 0x2A, STORE << 22 | slot as u32, rug.size());
                if [3, 4, 7].contains(&i) || wrong == Break::OnlyInstances {
                    // The gate, the plasterboard and the pillar, with other
                    // pictures and numbers.
                    let mut own = rug.clone();
                    for m in &mut own.materials {
                        let [a, b] = [m.textures[0].1, m.textures[1].1];
                        (m.textures[0].1, m.textures[1].1) = (b, a);
                        m.buffers[0][0x30] ^= 0xF0;
                        if wrong != Break::NoInstances && i != 7 {
                            m.marks.0 = 0x8000;
                        }
                    }
                    p.loaded(&bytes_of(&own), at);
                } else {
                    p.loaded(&bytes, at);
                }
                p.fill(DRAWABLES, slot as u32, at);
            }
            if wrong == Break::OtherRug {
                // Its first triangle says that it is in another group.
                let memory = Memory {
                    host: &p,
                    image: IMAGE,
                };
                let part = stock::parts(&memory, RUG_AT).unwrap()[0].0;
                let data = p.see(p.see(p.see(part + 0x40)) + 0x18);
                let groups = p.read(data, 1).unwrap()[0];
                let at = data + 12 + 16 * usize::from(groups) + 3;
                p.write(at, &[p.read(at, 1).unwrap()[0] ^ 0x80]);
            }
            if wrong == Break::NoView {
                let memory = Memory {
                    host: &p,
                    image: IMAGE,
                };
                let part = stock::parts(&memory, RUG_AT).unwrap()[0].0;
                p.long(p.see(p.see(part + 0x40)) + 0x28, 0);
            }
            let kind = if wrong == Break::OtherGrill {
                0x29
            } else {
                0x2A
            };
            let grill = [[-0.5, -0.4, 0.], [0.5, 0.4, 1.05]];
            let at = p.archetype(mm3(GRILL), kind, STORE << 22 | 2, grill);
            p.word(at + 0x50, 0x0900_0000);
            p.loaded(&bytes, RUG_AT + 0x2000_0000);
            p.fill(DRAWABLES, 2, RUG_AT + 0x2000_0000);
            rays::tests::table(&p, [4, 4]);
            let w = Self {
                wrong,
                vars: vec![
                    ("PANDAMART_ONE_MODEL", "box".into()),
                    ("LARP_TEST_DND", "1".into()),
                    ("LARP_DATA_DIR", dir.to_str().unwrap().into()),
                ],
                parts: p,
                lines: RefCell::default(),
                calls: RefCell::default(),
                thread: Cell::new(1),
                solids: RefCell::new(vec![(mm3(GRILL), vec![grill], LIKE_OURS)]),
            };
            match wrong {
                Break::ModelTaken => w.name(0, "pm_test_b1", 9),
                Break::TypeTaken => w.name(1, "pm_test_b1", 9),
                Break::SecondTaken => w.name(0, "pm_test_c", 9),
                _ => {}
            }
            w
        }
        fn count(&self, store: usize, at: usize) -> u32 {
            Block(self.parts.read(IMAGE + store + at, 4).unwrap()).word(0)
        }
        /// As 0x55AAA90 and 0x55AA720 do it.
        fn name(&self, kind: usize, name: &str, slot: u32) {
            let (p, store) = (&self.parts, IMAGE + STORES[kind]);
            let (list, buckets) = (p.see(store + 0x80), p.see(store + 0x90));
            let n = self.count(STORES[kind], 0x9C);
            p.word(store + 0xA0, self.count(STORES[kind], 0xA0) + 1);
            let key = mm3(name);
            let short = joaat(name.as_bytes());
            let bucket = if kind == 0 {
                (key % 3) as usize
            } else {
                short as usize % 3
            };
            let bucket = buckets + 4 * bucket;
            let next = Block(p.read(bucket, 4).unwrap()).word(0);
            if kind == 0 {
                let e = list + 16 * n as usize;
                p.word(store + 0x9C, Block(p.read(e + 12, 4).unwrap()).word(0));
                p.long(e, key as usize);
                p.word(e + 8, slot);
                p.word(e + 12, next);
            } else {
                let e = list + 12 * n as usize;
                p.word(store + 0x9C, Block(p.read(e + 8, 4).unwrap()).word(0));
                p.word(e, short);
                p.word(e + 4, slot);
                p.word(e + 8, next);
            }
            p.word(bucket, n);
        }
    }

    impl Host for World {
        fn var(&self, name: &str) -> Option<String> {
            let found = self.vars.iter().find(|v| v.0 == name);
            found.map(|v| v.1.clone())
        }
        fn read(&self, at: usize, len: usize) -> Option<Vec<u8>> {
            self.parts.read(at, len)
        }
        fn say(&self, line: &str) {
            self.lines.borrow_mut().push(line.to_owned());
        }
        fn hook(&self, at: usize, _: usize) -> Result<(), String> {
            self.calls.borrow_mut().push(format!("hook {at:x}"));
            Ok(())
        }
        fn thread(&self) -> u32 {
            self.thread.get()
        }
        fn calls(&self) -> Calls {
            Calls::default()
        }
    }

    impl Loader for World {
        fn register(&self, image: usize, file: &Checked) -> u32 {
            assert_eq!((image, self.thread.get()), (IMAGE, 2));
            let path = Path::new(file.path());
            let file = path.file_name().unwrap().to_str().unwrap();
            self.calls.borrow_mut().push(format!("register {file}"));
            if self.wrong == Break::NotRegistered {
                return NO_INDEX;
            }
            let (name, kind) = file.split_once('.').unwrap();
            let kind = usize::from(kind == "ztyp");
            let store = STORES[kind];
            let slot = self.count(store, 0x58);
            self.name(kind, name, slot);
            let p = &self.parts;
            let next = p.see(IMAGE + store + 0x38) + 16 * slot as usize;
            p.word(
                IMAGE + store + 0x58,
                Block(p.read(next, 4).unwrap()).word(0),
            );
            p.word(IMAGE + store + 0x48, self.count(store, 0x48) + 1);
            if kind == 0 {
                // As the title would: open the file at this very path.
                let bytes = std::fs::read(path).unwrap();
                let drawn = checkdraw::drawable(&bytes).unwrap();
                let mut solids = drawn.solids;
                // As 0xE44F10 fills them in.
                let marks = match drawn.marks {
                    None => [u64::MAX, LIKE_OURS[1]],
                    Some([0, 0]) => LIKE_OURS,
                    Some(own) => own,
                };
                let second = name == "pm_test_c";
                if self.wrong == Break::OtherSolid
                    || self.wrong == Break::SecondOtherSolid && second
                {
                    let all = !name.starts_with("pm_test_i");
                    // One side of a box, but all of a floor: its rays do not
                    // go to each box.
                    match name == floor::NAME {
                        true => solids.iter_mut().flatten().for_each(|p| p[0] += 0.05),
                        false if all => solids[0][1][0] -= 0.05,
                        false => {}
                    }
                }
                self.solids.borrow_mut().push((mm3(name), solids, marks));
                let at = RUG_AT + 0x1000_0000 * slot as usize;
                self.parts.loaded(&bytes, at);
                self.parts.fill(DRAWABLES, slot, at);
                if self.wrong == Break::NoBit {
                    self.parts.write(self.parts.see(at + 0x10) + 0x30, &[0]);
                }
            }
            let index = FIRST[kind] + slot;
            if self.wrong != Break::NoResource {
                let at = HEAP + 0x90_0000 + index as usize / 32 * 4;
                let bits = Block(self.parts.read(at, 4).unwrap()).word(0);
                self.parts.word(at, bits | 1 << (index & 31));
            }
            index + u32::from(self.wrong == Break::OtherIndex)
        }
        fn mount(&self, _: usize, file: &Checked) {
            let path = Path::new(file.path());
            let bytes = std::fs::read(path).unwrap();
            let name = path.file_stem().unwrap().to_str().unwrap();
            self.calls.borrow_mut().push(format!("mount {name}"));
            if self.wrong == Break::NotLoaded {
                return;
            }
            let d = types::read(&bytes).unwrap().models.remove(0);
            let flags = match name.starts_with("pm_test_") {
                true => 0x0900_0000,
                false => looks::FLAGS.into(),
            };
            assert_eq!((d.flags, d.more, d.file), (flags, 0x10, mm3(name)));
            let own = Memory {
                host: self,
                image: IMAGE,
            };
            let slot = type_file(&own, name).unwrap().unwrap();
            self.parts.fill(TYPES, slot, HEAP);
            if self.wrong == Break::NoArchetype {
                return;
            }
            // The title finds the model file by its key.
            let memory = Memory {
                host: self,
                image: IMAGE,
            };
            let mut asset = STORE << 22 | model_file(&memory, d.file).unwrap().unwrap();
            if self.wrong == Break::OtherAsset {
                asset = NO_SLOT;
            }
            let at = self.parts.archetype(d.key, 0x22, asset, [d.min, d.max]);
            if self.wrong == Break::RaysFile {
                self.parts.word(at + 0x78, 5);
            }
            let body = at + 0x800;
            self.parts.put(body, &[0; 0x38]);
            self.parts.long(at + 8, body);
            let marks = self
                .solids
                .borrow()
                .iter()
                .find(|s| s.0 == d.key)
                .unwrap()
                .2;
            self.parts.long(body + 0x28, marks[0] as usize);
            self.parts.long(body + 0x30, marks[1] as usize);
        }
    }

    /// A house whose drawing lies 100 and 200 m further on, turned by 90
    /// degrees.
    struct Stand<'a> {
        world: &'a World,
        props: Vec<(u64, [f32; 3])>,
        most: usize,
        settled: Option<Vec<[u64; 2]>>,
        now: u64,
        /// When which object was made, and when all were sent away.
        times: Vec<(u64, u64)>,
        away: u64,
        player: [f32; 3],
        goal: Option<[f32; 3]>,
        lamp: Option<[f32; 3]>,
        lit: bool,
    }

    const HOME: [f32; 3] = [140., 201., MEADOW + 1.02];

    impl<'a> Stand<'a> {
        fn new(world: &'a World) -> Self {
            Self {
                world,
                props: Vec::new(),
                most: 0,
                settled: None,
                now: 0,
                times: Vec::new(),
                away: 0,
                player: HOME,
                goal: None,
                lamp: None,
                lit: false,
            }
        }

        /// 0.1 s of the player's life: 1.4 m/s, stopped by what is 0.35 m
        /// before them, up a step of 0.45 m at most, and down to what is
        /// below.
        fn live(&mut self) {
            let wrong = self.world.wrong;
            let [x, y, z] = self.player;
            if let Some([a, b, _]) = self.goal {
                let far = (a - x).hypot(b - y);
                let way = [a - x, b - y].map(|v| v / far.max(0.01));
                let blocked = [-0.5, 0., 0.6].iter().any(|h| {
                    let to = [x + 0.49 * way[0], y + 0.49 * way[1], z + h];
                    self.hit([x, y, z + h], to).is_some()
                });
                if far < 0.15 {
                    self.goal = None;
                } else if !blocked || [Break::Ghost, Break::ThinWalls].contains(&wrong) {
                    self.player[0] += 0.14 * way[0];
                    self.player[1] += 0.14 * way[1];
                }
            }
            let [x, y, _] = self.player;
            let below = self.hit([x, y, z - 0.55], [x, y, z - 5.]);
            let below = below.filter(|_| wrong != Break::Ghost);
            let ground = below.map_or(MEADOW, |h| h.1[2].max(MEADOW));
            self.player[2] = (z - 0.5).max(ground + 1.02);
        }
    }

    impl Scene for Stand<'_> {
        fn place(&self, [x, y, z]: [f32; 3]) -> Option<Spot> {
            Some(Spot {
                at: [100. - y, 200. + x, 30. + z],
                heading: 90.,
            })
        }
        fn make(&mut self, model: u64, spot: Spot) {
            self.props.push((model, spot.at));
            let left_out = match self.world.wrong {
                Break::NotInRays => mm3(floor::NAME),
                Break::GrillNotInRays => mm3(GRILL),
                _ => 0,
            };
            if model != left_out {
                rays::tests::in_scene(&self.world.parts, model);
            }
            self.most = self.most.max(self.props.len());
            self.times.push((model, self.now));
        }
        fn look(&self, model: u64, at: [f32; 3]) -> Look {
            let missing = match self.world.wrong {
                Break::NoGrill => model == mm3(GRILL),
                Break::NotMade => NAMES.iter().chain([&floor::NAME]).any(|n| model == mm3(n)),
                Break::NoGrey => model == mm3(SHEETS[1]),
                Break::SecondNotMade => model == mm3("pm_test_c"),
                _ => false,
            };
            match self.props.iter().position(|p| *p == (model, at)) {
                Some(_) if missing => Look::Waiting,
                Some(i) => Look::Stands([i as u64 + 1, 9]),
                None => Look::Gone,
            }
        }
        fn remove(&mut self, model: u64, at: [f32; 3]) {
            self.away = self.now;
            if self.world.wrong != Break::NotRemoved {
                self.props.retain(|p| *p != (model, at));
            }
        }
        fn settled(&mut self, entities: &[[u64; 2]]) -> bool {
            assert!(self.props.is_empty());
            self.settled = Some(entities.to_vec());
            true
        }
        fn known(&self, _: u64) -> [bool; 2] {
            [true, self.world.wrong != Break::NotAnObject]
        }
        fn size(&self, model: u64) -> Option<([f32; 3], [f32; 3])> {
            let memory = Memory {
                host: self.world,
                image: IMAGE,
            };
            let a = archetype(&memory, model)?;
            let more = if self.world.wrong == Break::OtherSize {
                0.01
            } else {
                0.
            };
            Some((a.floats(0x30), a.floats::<3>(0x40).map(|v| v + more)))
        }
        /// The nearest box, of what stands and of the floor.
        fn hit(&self, from: [f32; 3], to: [f32; 3]) -> Option<([u64; 2], [f32; 3])> {
            let wrong = self.world.wrong;
            let blocked = wrong == Break::NoFloor && from[1] == 200. + GRILL_AT[0]
                || wrong == Break::NoFloorThree && from[1] == 200. + ROW[2]
                || wrong == Break::NoSecondFloor && from[1] == 200. + SECOND_AT;
            let floor = if blocked { 31. } else { FLOOR };
            let mut boxes = vec![([77, 9], [[0., 0., 29.], [300., 300., floor]])];
            let solids = self.world.solids.borrow();
            for (i, (model, at)) in self.props.iter().enumerate() {
                let made = self.times.iter().find(|t| t.0 == *model)?.1;
                if wrong == Break::LateBody && *model != mm3(GRILL) && self.now < made + 1_500 {
                    continue;
                }
                let Some((_, own, marks)) = solids.iter().find(|s| s.0 == *model) else {
                    continue;
                };
                // 0x95816: what a ray of the script leaves out.
                if marks[0] >> 46 & 1 == 1 && wrong != Break::AllSolid {
                    continue;
                }
                for [a, b] in own {
                    // Turned by 90 degrees, as the house.
                    let min = [at[0] - b[1], at[1] + a[0], at[2] + a[2]];
                    let max = [at[0] - a[1], at[1] + b[0], at[2] + b[2]];
                    boxes.push(([i as u64 + 1, 9], [min, max]));
                }
            }
            if wrong == Break::StillSolid && self.props.is_empty() && self.most > 0 {
                let y = 200. + ROW[0];
                boxes.push(([2, 9], [[93., y - 0.4, 30.], [94., y + 0.4, 31.]]));
            }
            let mut best: Option<(f32, [u64; 2])> = None;
            for (entity, [min, max]) in boxes {
                let (mut first, mut last) = (0f32, 1f32);
                for i in 0..3 {
                    let d = to[i] - from[i];
                    if d == 0. {
                        if from[i] < min[i] || from[i] > max[i] {
                            last = -1.;
                        }
                        continue;
                    }
                    let (a, b) = ((min[i] - from[i]) / d, (max[i] - from[i]) / d);
                    first = first.max(a.min(b));
                    last = last.min(a.max(b));
                }
                if first <= last && best.is_none_or(|b| first < b.0) {
                    best = Some((first, entity));
                }
            }
            let (t, entity) = best?;
            let end = std::array::from_fn(|i| from[i] + t * (to[i] - from[i]));
            Some((entity, end))
        }
        fn ground(&self, from: [f32; 3], to: [f32; 3]) -> Option<f32> {
            let more = if self.world.wrong == Break::NoGround {
                1.
            } else {
                0.
            };
            let z = MEADOW + more;
            (from[2] > z && to[2] < z).then_some(z)
        }
        fn player(&self) -> Option<Spot> {
            let there = self.world.wrong != Break::NoPlayer;
            there.then_some(Spot {
                at: self.player,
                heading: 7.,
            })
        }
        fn put(&mut self, on: Spot) {
            self.goal = None;
            self.player = [on.at[0], on.at[1], on.at[2] + 1.02];
        }
        fn go(&mut self, to: [f32; 3]) {
            self.goal = Some(to);
        }
        fn lamp(&mut self, at: Option<[f32; 3]>) -> bool {
            self.lamp = at;
            self.lit |= at.is_some();
            true
        }
    }

    fn run(wrong: Break, then: impl FnOnce(&World, &Stand)) {
        run_as("box", wrong, then);
    }

    fn run_as(what: &str, wrong: Break, then: impl FnOnce(&World, &Stand)) {
        // Two tests may ask for the same at the same time.
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let dir = Folder::new(&format!("{what}-{number}-{wrong:?}"));
        let mut world = World::new(wrong, &dir.0);
        world.vars[0].1 = what.into();
        let mut scene = Stand::new(&world);
        let mut trial = Trial::begin(&world, IMAGE).unwrap().unwrap();
        for now in (0..200_000).step_by(100) {
            scene.now = now;
            if wrong != Break::NoFrame {
                world.thread.set(2);
                trial.load(&world, &world);
                world.thread.set(1);
            }
            if wrong == Break::Restless {
                let files = 11 + now as u32 / 9_000;
                world.parts.word(IMAGE + DRAWABLES + 0x48, files);
            }
            trial.script(&world, &mut scene, now);
            scene.live();
            if trial.step == Step::Over {
                return then(&world, &scene);
            }
        }
        panic!("{wrong:?}: the trial never ends");
    }

    const NAMES: [&str; 7] = [
        "pm_test_b1",
        "pm_test_b2",
        "pm_test_b3",
        "pm_test_b4",
        "pm_test_b5",
        "pm_test_b6",
        "pm_test_c",
    ];

    #[test]
    fn all_steps_pass_in_their_order_in_the_frame_step() {
        run(Break::Nothing, |world, scene| {
            let lines = world.lines.borrow();
            let mut steps: Vec<_> = lines
                .iter()
                .map(|l| l.split([':', ' ']).next().unwrap())
                .collect();
            steps.dedup();
            let mut wanted = vec!["box", "B0", "C0", "B0", "B1"];
            for _ in ROW {
                wanted.extend(["B2", "B3", "B4", "B5", "B6", "B7", "B8"]);
            }
            wanted.extend(["C2", "C3", "C4", "C5", "C6", "C7", "C8", "B9", "test"]);
            assert_eq!(steps, wanted, "{lines:#?}");
            let calls = NAMES.map(|n| {
                [
                    format!("register {n}.zdr"),
                    format!("register {n}.ztyp"),
                    format!("mount {n}"),
                ]
            });
            assert_eq!(*world.calls.borrow(), calls.concat());
            let has = |start: &str, part: &str| {
                let found = |l: &String| l.starts_with(start) && l.contains(part);
                assert!(lines.iter().any(found), "{start} {part}: {lines:#?}");
            };
            has("B0 box 1: rug, at", "[93.1, 196.25, 30.0");
            has("C0: rug, two boxes in one, at", "[93.1, 205.5, 30.0");
            has("B1 passed", "all 2 parts of the rug");
            has("B1 passed", "2 materials with [3, 3] textures");
            has("B2 box 1 passed", "pm_test_b1.zdr: ");
            has("B2 box 1 passed", "pm_test_b1.ztyp: 1392 bytes");
            has("B7 box 1 passed", "passes Some([0, FF, 7F01])");
            let same = "2 of 2 textures as the stock material's; 0 of 2 numbers other";
            for n in [1, 2, 3, 6] {
                let start = format!("B7 box {n}: places of textures set 111,");
                has(&start, same);
            }
            has(
                "B7 box 4: places of textures set 111,",
                "2 of 2 numbers other: ",
            );
            has("B7 box 4", "000000CC 55555555 not 33323130");
            has(
                "B7 box 5: places of textures set 110, the palette's is number Some(2)",
                same,
            );
            let good = "5 rays miss the sides by 0.0 mm, 0.0 mm";
            for n in [1, 3, 4, 5, 6] {
                has(&format!("B8 box {n} passed"), good);
                has(
                    &format!("B8 box {n} passed"),
                    "marks of the body Some([3E, 2007F33E40])",
                );
            }
            has("B8 box 2 FAILED", "the stock grill is solid");
            has(
                "B8 box 2 FAILED",
                "marks of the body Some([FFFFFFFFFFFFFFFF, 2007F33E40])",
            );
            has("C8 passed", "6 rays miss the sides by 0.0 mm, 0.0 mm");
            has("B9 passed", "0 objects left, 0 still solid");
            let failed = lines.iter().filter(|l| l.contains("FAILED")).count();
            assert_eq!(failed, 1, "{lines:#?}");
            let last = lines.last().unwrap();
            assert!(last.starts_with("test (b) is over: box 1 (rug) passed; box 2 ("));
            assert!(last.contains("go through it) failed at 8 as it should; box 3"));
            assert!(last.ends_with("two boxes in one (rug, two boxes in one) passed"));
            // The row stands early, the second model only behind the last
            // picture of the row, and all are gone in time.
            let made: Vec<_> = scene.times.iter().map(|t| t.1).collect();
            assert_eq!(made.len(), 8);
            assert!(made[5] < made[0] + 10_000, "{made:?}");
            assert!((29_500..31_000).contains(&made[6]), "{made:?}");
            assert!((44_000..46_000).contains(&made[7]), "{made:?}");
            assert!((52_000..52_500).contains(&scene.away), "{}", scene.away);
            assert!(scene.props.is_empty());
            let all = [1, 2, 3, 4, 5, 6, 7, 8].map(|n| [n, 9]);
            assert_eq!(scene.settled, Some(all.to_vec()));
        });
    }

    /// Each file of the row has one thing that the first one has not.
    #[test]
    fn the_boxes_differ_in_one_thing_each() {
        run(Break::Nothing, |world, _| {
            let dir = Path::new(&world.vars[2].1).join(FOLDER);
            let drawn = NAMES.map(|n| {
                let bytes = std::fs::read(dir.join(format!("{n}.zdr"))).unwrap();
                checkdraw::drawable(&bytes).unwrap()
            });
            let marks = drawn.each_ref().map(|d| d.marks);
            let own = Some([0; 2]);
            assert_eq!(marks, [own, None, Some(LIKE_OURS), own, own, own, own]);
            let stuff = drawn.each_ref().map(|d| d.materials[0].clone());
            let (_, textures, numbers) = &stuff[0];
            assert_eq!((textures.len(), numbers.len()), (3, 2));
            for n in [1, 2, 5, 6] {
                assert_eq!(stuff[n], stuff[0], "{n}");
            }
            assert_eq!((&stuff[3].1, stuff[3].2.len()), (textures, 0));
            assert_eq!((&stuff[4].1[..], &stuff[4].2), (&textures[..2], numbers));
            assert!(drawn[..6].iter().all(|d| d.solids == drawn[0].solids));
        });
    }

    const OF_THE_FLOOR: [&str; 4] = [floor::NAME, "pm_test_i1", "pm_test_i2", "pm_test_i3"];

    /// Without the marble's effect under it a mixed floor would not be written.
    #[test]
    fn a_mixed_floor_never_becomes_a_file() {
        let dir = Folder::new("mixed-floor");
        let mut all = one_floor().unwrap();
        let mut materials = vec![draw::tests::material(true); 4];
        all[0].write(&dir.0, &materials, 0).unwrap();
        materials[3].marks.0 = 0x8000;
        let e = all[0].write(&dir.0, &materials, 0).unwrap_err();
        assert!(e.contains("1 of 4 materials are only for instances"), "{e}");
        // Only the one box may be so.
        let mixed: Vec<_> = all.iter().map(|i| i.mixed).collect();
        assert_eq!(mixed, [false, false, true, false]);
        for item in &mut all[1..] {
            let written = item.write(&dir.0, &materials[2..], 0);
            assert_eq!(written.is_ok(), item.name != "pm_test_i1", "{written:?}");
        }
    }

    #[test]
    fn one_floor_of_a_house_stands_and_the_player_walks_on_it() {
        run_as("floor", Break::Nothing, |world, scene| {
            let lines = world.lines.borrow();
            let steps = lines.iter().map(|l| l.split([':', ' ']).next().unwrap());
            let mut steps: Vec<_> = steps.collect();
            steps.dedup();
            let mut wanted = vec!["floor", "F0", "I0", "F0", "F1"];
            wanted.extend(["F2", "F3", "F4", "F5", "F6", "F7", "F8"]);
            for _ in floor::BOXES {
                wanted.extend(["I2", "I3", "I4", "I5", "I6", "I7", "I8"]);
            }
            wanted.extend(["rays,", "W1", "W2", "W3", "W4", "W5", "rays,", "F9", "test"]);
            assert_eq!(steps, wanted, "{lines:#?}");
            let calls = OF_THE_FLOOR.map(|n| {
                [
                    format!("register {n}.zdr"),
                    format!("register {n}.ztyp"),
                    format!("mount {n}"),
                ]
            });
            assert_eq!(*world.calls.borrow(), calls.concat());
            let has = |start: &str, part: &str| {
                let found = |l: &String| l.starts_with(start) && l.contains(part);
                assert!(lines.iter().any(found), "{start} {part}: {lines:#?}");
            };
            assert!(!lines.iter().any(|l| l.contains("FAILED")), "{lines:#?}");
            // The drawing's X is Y here: turned by 90 degrees.
            has("F0: one floor", "its corner at [142.0, 214.0, 32.37]");
            has(
                "F2 passed: 4 parts, 4 materials, ",
                "744 vertices, 564 triangles, 45 boxes; the check lets",
            );
            has(
                "F7 passed",
                "; objects of ours: 1; a lamp of the house shines in it: true",
            );
            has(
                "F8 passed",
                "8 rays miss the sides by floor 0.0 mm, ceiling 0.0 mm, front wall 2.0 mm, west wall 2.0 mm",
            );
            has(
                "F8 passed",
                "front door is open, inner door is open, garden door is open, step 0.0 mm",
            );
            let same = "2 of 2 textures as the stock material's; 0 of 2 numbers other";
            for look in ["Pale", "Grey", "Walnut", "White"] {
                has(&format!("F7: look {look}: "), same);
            }
            for look in ["Pale", "Grey", "Walnut", "Cloth", "Veined", "White"] {
                has(
                    &format!("F1 look {look}: shows {look}, effect 12345678, +38 0000; a part"),
                    "one picture ",
                );
            }
            has("F1 look Plaster: shows White, effect ", "one picture ");
            has(
                "F1 look Timber: shows Timber, effect 12345678, +38 0000, ",
                "its own 12345678 is only for instances; a part",
            );
            // By what each part is placed.
            has(
                "F7: +38 [0000, 0000, 0000, 0000], the group's bit 0: ",
                "all parts go by the object",
            );
            has(
                "I7 box 1: +38 [8000, 8000], the group's bit 1: ",
                "all parts go by a list",
            );
            has(
                "I7 box 2: +38 [0000, 8000], the group's bit 0: ",
                "1 parts have no place of their own, as wanted here",
            );
            has("I7 box 3: +38 [0000], ", "all parts go by the object");
            for n in 1..=3 {
                has(&format!("I7 box {n}: places of textures"), same);
                has(
                    &format!("I8 box {n} passed"),
                    "3 rays miss the sides by 0.0 mm, 0.0 mm, 0.0 mm",
                );
            }
            let dir = Path::new(&world.vars[2].1).join(FOLDER);
            let stuff = |name: &str| {
                let bytes = std::fs::read(dir.join(format!("{name}.zdr"))).unwrap();
                checkdraw::drawable(&bytes).unwrap().materials
            };
            // The plaster of the drawing is the white of the third box.
            let (floor, white) = (stuff(floor::NAME), stuff("pm_test_i3"));
            assert_eq!(floor[3], white[0]);
            assert_ne!(floor[3].1, floor[0].1);
            assert_ne!(floor[3].2, floor[0].2);
            let rays: Vec<_> = lines.iter().filter(|l| l.starts_with("rays, ")).collect();
            assert_eq!(rays.len(), 6);
            for (line, label) in rays
                .iter()
                .zip(["grill", "marble sheet", "pm_test_f"].repeat(2))
            {
                let start = format!("rays, {label}: R4 found, 1 in all: level 0, mesh 0, kind 0");
                assert!(line.starts_with(&start), "{line}");
            }
            let last = lines.last().unwrap();
            let start = "test floor is over: pm_test_f (one floor of a house) passed; box 1 (";
            assert!(last.starts_with(start), "{last}");
            assert_eq!(last.matches(") passed; ").count(), 4, "{last}");
            assert!(last.ends_with("; the player walked as wanted"), "{last}");
            // Early enough for the first picture, and gone before the house.
            let times = &scene.times;
            let ours = OF_THE_FLOOR.map(mm3);
            for (model, at) in times {
                let from = if ours[1..].contains(model) { BOXES } else { 0 };
                assert!((from..from + 15_000).contains(at), "{times:?}");
                assert!(*at < floor::WALK, "{times:?}");
            }
            assert!(ours.iter().all(|m| times.iter().any(|t| t.0 == *m)));
            assert!((65_000..65_500).contains(&scene.away), "{}", scene.away);
            assert!(scene.props.is_empty() && scene.lit && scene.lamp.is_none());
            let home = scene.player;
            assert!((0..3).all(|i| (home[i] - HOME[i]).abs() < 0.1), "{home:?}");
        });
    }

    #[test]
    fn what_fails_on_the_floor_is_said() {
        for (wrong, starts, walked) in [
            (Break::NoGround, &["F0 FAILED: nine rays"][..], false),
            (Break::NotMade, &["F7 FAILED: "], false),
            (Break::NoMarble, &["F1 FAILED: "], false),
            (Break::NoBit, &["I7 box 1 FAILED: +38 [8000, 8000], "], true),
            (Break::NoInstances, &[], true),
            (Break::OtherSolid, &["F8 FAILED: "], true),
            (Break::AllSolid, &[], true),
            (
                Break::NoGrey,
                &[
                    "F0 FAILED: no prop_am_bk04_stonepanel",
                    "F1 FAILED: Grey: not known to the title; stopped",
                ],
                false,
            ),
            (Break::NoPlayer, &[], false),
            (Break::Ghost, &["W1 FAILED: "], true),
            (Break::ThinWalls, &["W2 FAILED: "], true),
        ] {
            run_as("floor", wrong, |world, scene| {
                let lines = world.lines.borrow();
                let failed: Vec<_> = lines
                    .iter()
                    .filter(|l| l.contains("FAILED") && !l.starts_with("test "))
                    .collect();
                assert_eq!(failed.len(), starts.len(), "{wrong:?}: {lines:#?}");
                for (l, start) in failed.iter().zip(starts) {
                    assert!(l.starts_with(start), "{wrong:?}: {lines:#?}");
                }
                let home = lines.iter().any(|l| l.starts_with("W5 passed"));
                assert_eq!(home, walked, "{wrong:?}: {lines:#?}");
                let [.., away, last] = &lines[..] else {
                    panic!("{wrong:?}: {lines:#?}");
                };
                assert!(away.starts_with("F9 passed"), "{wrong:?}: {lines:#?}");
                assert!(last.starts_with("test floor is over: "), "{last}");
                assert!(scene.props.is_empty() && scene.lamp.is_none());
                let at = scene.player;
                assert!((0..2).all(|i| (at[i] - HOME[i]).abs() < 0.1), "{wrong:?}");
            });
        }
    }

    #[test]
    fn the_ray_tracing_without_a_record_is_no_failure() {
        for (wrong, line) in [
            (
                Break::NotInRays,
                "rays, pm_test_f: R4 no record; 1 of 1 meshes",
            ),
            (
                Break::GrillNotInRays,
                "rays, grill: R4 no record; 1 of 1 meshes",
            ),
        ] {
            run_as("floor", wrong, |world, _| {
                let lines = world.lines.borrow();
                let found = lines.iter().filter(|l| l.starts_with(line)).count();
                assert_eq!(found, 2, "{lines:#?}");
                assert!(!lines.iter().any(|l| l.contains("FAILED")), "{lines:#?}");
            });
        }
    }

    #[test]
    fn a_body_may_come_later_than_its_object() {
        run(Break::LateBody, |world, _| {
            let lines = world.lines.borrow();
            let said = |part: &str| lines.iter().filter(|l| l.contains(part)).count();
            assert_eq!([said("B7 box 1 passed"), said("B8 box 1 passed")], [1, 1]);
            assert_eq!([said("C7 passed"), said("C8 passed")], [1, 1]);
            assert_eq!(said("FAILED"), 1, "{lines:#?}");
        });
    }

    /// The box without marks shows whether these are the reason at all.
    #[test]
    fn a_solid_box_without_marks_is_not_what_we_expect() {
        run(Break::AllSolid, |world, _| {
            let lines = world.lines.borrow();
            assert!(!lines.iter().any(|l| l.contains("FAILED")), "{lines:#?}");
            assert!(
                lines
                    .last()
                    .unwrap()
                    .contains("passed, but should not be solid")
            );
        });
    }

    #[test]
    fn a_failed_step_for_all_ends_the_test() {
        for (wrong, step) in [
            (Break::Restless, "B0"),
            (Break::NoFloor, "B0"),
            (Break::NoGrill, "B0"),
            (Break::OtherGrill, "B0"),
            (Break::NoRug, "B1"),
            (Break::OtherRug, "B1"),
            (Break::Hidden, "B1"),
            (Break::ByIndex, "B1"),
            (Break::NoView, "B1"),
            (Break::OtherVersion, "B1"),
        ] {
            run(wrong, |world, scene| {
                let lines = world.lines.borrow();
                let failed: Vec<_> = lines.iter().filter(|l| l.contains("FAILED")).collect();
                assert_eq!(failed.len(), 1, "{wrong:?}: {lines:#?}");
                assert!(
                    failed[0].starts_with(&format!("{step} FAILED")),
                    "{failed:?}"
                );
                assert!(failed[0].ends_with("; stopped"), "{failed:?}");
                assert!(
                    lines[lines.len() - 2].starts_with("B9 passed"),
                    "{lines:#?}"
                );
                assert!(lines.last().unwrap().contains("box 1 (rug) not tried"));
                assert!(world.calls.borrow().is_empty(), "{wrong:?}");
                assert!(scene.props.is_empty() && scene.away < 60_000);
            });
        }
    }

    /// Then each has its own line, and all are tried.
    #[test]
    fn what_fails_for_every_model_is_said_for_each() {
        for (wrong, step, failures, calls) in [
            (Break::NotRegistered, 3, 7, 7),
            // The title then has a file more than we count, and the next one
            // waits for 10 s, until box 6 has no time left.
            (Break::OtherIndex, 3, 6, 5),
            (Break::NoResource, 3, 6, 5),
            (Break::TasksRun, 3, 7, 0),
            (Break::ScriptsRun, 3, 7, 0),
            (Break::Full, 3, 7, 0),
            (Break::NoFrame, 3, 7, 0),
            (Break::NotLoaded, 4, 7, 21),
            (Break::NoArchetype, 5, 7, 21),
            (Break::OtherAsset, 5, 7, 21),
            (Break::RaysFile, 5, 7, 21),
            (Break::NotAnObject, 6, 7, 21),
            // 9 s for each: no time left either.
            (Break::NotMade, 7, 5, 15),
            (Break::OtherSize, 8, 7, 21),
            (Break::OtherSolid, 8, 7, 21),
        ] {
            run(wrong, |world, scene| {
                let lines = world.lines.borrow();
                let failed: Vec<_> = lines.iter().filter(|l| l.contains("FAILED")).collect();
                // The last line names them all once more.
                let (last, failed) = failed.split_last().unwrap();
                for (n, l) in failed.iter().enumerate() {
                    let start = match n {
                        6 => format!("C{step} FAILED: "),
                        n => format!("B{step} box {} FAILED: ", n + 1),
                    };
                    assert!(l.starts_with(&start), "{wrong:?}: {lines:#?}");
                }
                assert_eq!(failed.len(), failures, "{wrong:?}: {lines:#?}");
                assert!(last.starts_with("test (b) is over: box 1 (rug) FAILED at "));
                assert_eq!(world.calls.borrow().len(), calls, "{wrong:?}");
                assert!(
                    lines[lines.len() - 2].starts_with("B9 passed"),
                    "{lines:#?}"
                );
                assert!(scene.props.is_empty());
                assert!((52_000..60_000).contains(&scene.away), "{wrong:?}");
            });
        }
    }

    #[test]
    fn what_fails_for_one_model_leaves_the_others() {
        for (wrong, start, n, calls) in [
            (Break::NoFloorThree, "B0 box 3 FAILED: no free floor", 2, 18),
            (Break::NoSecondFloor, "C0 FAILED: no free floor", 6, 18),
            (Break::NoMarble, "B2 box 6 FAILED: no marble: ", 5, 18),
            (
                Break::ModelTaken,
                "B3 box 1 FAILED: the title already",
                0,
                18,
            ),
            (
                Break::TypeTaken,
                "B4 box 1 FAILED: the title already",
                0,
                19,
            ),
            (Break::SecondTaken, "C3 FAILED: the title already", 6, 18),
            (Break::SecondNotMade, "C7 FAILED: ", 6, 21),
            (Break::SecondOtherSolid, "C8 FAILED: ", 6, 21),
        ] {
            run(wrong, |world, scene| {
                let lines = world.lines.borrow();
                let failed = lines.iter().filter(|l| {
                    l.contains("FAILED") && !l.starts_with("B8 box 2 ") && !l.starts_with("test")
                });
                let failed: Vec<_> = failed.collect();
                assert_eq!(failed.len(), 1, "{wrong:?}: {lines:#?}");
                assert!(failed[0].starts_with(start), "{wrong:?}: {lines:#?}");
                let last = lines.last().unwrap();
                let ends: Vec<_> = last.split("; ").map(|e| e.ends_with(" passed")).collect();
                let wanted: Vec<_> = (0..7).map(|i| i != 1 && i != n).collect();
                assert_eq!(ends, wanted, "{last}");
                assert_eq!(world.calls.borrow().len(), calls, "{wrong:?}");
                assert!(scene.props.is_empty());
            });
        }
    }

    #[test]
    fn what_stays_behind_is_said() {
        for wrong in [Break::NotRemoved, Break::StillSolid] {
            run(wrong, |world, scene| {
                let lines = world.lines.borrow();
                assert!(
                    lines[lines.len() - 2].starts_with("B9 FAILED"),
                    "{lines:#?}"
                );
                assert_eq!(scene.props.is_empty(), wrong != Break::NotRemoved);
                assert!(scene.away < 60_000);
            });
        }
    }

    /// The file is good when it is written and bad when its turn comes:
    /// neither of the title's functions may be called with it.
    #[test]
    fn a_file_that_does_not_pass_never_gets_to_the_title() {
        for (before, name, step) in [
            (Step::Model, "pm_test_b1.zdr", "B3"),
            (Step::Types, "pm_test_b1.ztyp", "B4"),
            (Step::Mount, "pm_test_b1.ztyp", "B4"),
        ] {
            let dir = Folder::new(&format!("box-bad-{before:?}"));
            let world = World::new(Break::Nothing, &dir.0);
            let mut scene = Stand::new(&world);
            let mut trial = Trial::begin(&world, IMAGE).unwrap().unwrap();
            let mut calls = None;
            for now in (0..60_000).step_by(100) {
                if trial.step == before && calls.is_none() {
                    let path = dir.0.join(FOLDER).join(name);
                    let mut bytes = std::fs::read(&path).unwrap();
                    // The list of pieces, which both kinds of file have.
                    bytes[0x18 + 3] ^= 0x80;
                    std::fs::write(&path, &bytes).unwrap();
                    calls = Some(world.calls.borrow().len());
                }
                world.thread.set(2);
                trial.load(&world, &world);
                world.thread.set(1);
                trial.script(&world, &mut scene, now);
                if trial.turn == 1 {
                    break;
                }
            }
            let lines = world.lines.borrow();
            let last = lines.last().unwrap();
            let wanted = format!("{step} box 1 FAILED: the title does not get the file: ");
            assert!(last.starts_with(&wanted), "{before:?}: {lines:#?}");
            assert_eq!(Some(world.calls.borrow().len()), calls, "{before:?}");
        }
    }

    #[test]
    fn it_needs_both_variables_the_build_and_the_folder() {
        let dir = Folder::new("box-needs");
        let begin = |change: fn(&mut World)| {
            let mut w = World::new(Break::Nothing, &dir.0);
            change(&mut w);
            Trial::begin(&w, IMAGE).map(|r| r.err().unwrap())
        };
        for both in [
            begin(|w| w.vars[0].1 = "box+load".into()),
            begin(|w| w.vars[0].1 = "measure+box".into()),
            begin(|w| w.vars[0].1 = "floor+box".into()),
            begin(|w| w.vars[0].1 = "load+floor".into()),
        ] {
            assert!(both.unwrap().contains("runs of their own"));
        }
        assert_eq!(begin(|w| w.vars[0].1 = "load".into()), None);
        assert_eq!(begin(|w| w.vars[0].1 = "BOX".into()), None);
        assert_eq!(begin(|w| w.vars[1].1 = "0".into()), None);
        assert_eq!(begin(|w| w.vars.clear()), None);
        let e = begin(|w| w.parts.word(IMAGE + 0x108, 1)).unwrap();
        assert!(e.contains("another build"));
        assert!(begin(|w| w.vars.truncate(2)).unwrap().contains("not set"));
        let e = begin(|w| w.vars[2].1 = "larp-data/vk-test".into()).unwrap();
        assert!(e.contains("is no test copy's folder"));
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 0);
    }

    #[test]
    fn the_rays_end_at_the_boxes_that_are_written() {
        let all = items();
        for (n, item) in all.iter().enumerate() {
            assert_eq!(item.name, NAMES[n]);
            // No ray begins in the box beside it.
            for other in all.iter().filter(|o| o.name != item.name) {
                assert!((other.drawn[0] - item.drawn[0]).abs() >= 0.9 + 0.5 + 0.05);
            }
            assert!(item.rays.len() >= 5);
            for (_, from, to, end) in &item.rays {
                let end = &end.unwrap();
                let inside = |p: &[f32; 3], s: &Solid, more: f32| {
                    (0..3).all(|i| p[i] >= s[0][i] - more && p[i] <= s[1][i] + more)
                };
                let on = |s: &&Solid| {
                    let side = (0..3).any(|i| end[i] == s[0][i] || end[i] == s[1][i]);
                    side && inside(end, s, 0.)
                };
                assert!(item.solids.iter().all(|s| !inside(from, s, 0.3)));
                assert!(item.solids.iter().any(|s| on(&s)), "{}: {end:?}", item.name);
                assert_ne!(from, to);
            }
        }
    }

    /// The three on the floor of a house: their rays end on them and begin in
    /// free room, and the player's way does not lead through them.
    #[test]
    fn the_boxes_on_the_floor_stand_free() {
        let all = one_floor().unwrap();
        let house = all[0].storey.as_ref().unwrap();
        let free = |p: [f32; 3], more: f32| {
            house.obstacles.iter().all(|o| {
                (0..3).any(|i| (p[i] - house.origin[i] - o.middle[i]).abs() >= o.half[i] + more)
            })
        };
        let place = |n: usize, p: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|i| floor::BOXES[n][i] + p[i])
        };
        for (n, item) in all[1..].iter().enumerate() {
            assert_eq!((item.number, item.name), (n + 1, OF_THE_FLOOR[n + 1]));
            for (_, from, _, end) in &item.rays {
                assert!(free(place(n, *from), 0.05), "{} {from:?}", item.name);
                let end = end.unwrap();
                let on = item.solids.iter().any(|s| {
                    (0..3).any(|i| end[i] == s[0][i] || end[i] == s[1][i])
                        && (0..3).all(|i| end[i] >= s[0][i] && end[i] <= s[1][i])
                });
                assert!(on, "{} {end:?}", item.name);
            }
            // 5 mm above the floor, so that only walls and steps count.
            for x in [-0.5, 0.5] {
                for y in [-0.5, 0.5] {
                    assert!(free(place(n, [x, y, 0.005]), 0.), "{} {x} {y}", item.name);
                }
            }
            // From behind the inner door to the foot of the stair.
            for t in 0..=20 {
                let t = t as f32 / 20.;
                let [x, y] = [8.54 + t * (11.1 - 8.54), 2.5 + t * (1.2 - 2.5)];
                let [u, v, _] = floor::BOXES[n];
                assert!((x - u).abs() > 1. || (y - v).abs() > 1.);
            }
        }
        for two in floor::BOXES.windows(2) {
            assert!(two[1][1] - two[0][1] > 1.3);
        }
    }

    #[test]
    fn the_real_entry_points_do_nothing_by_default() {
        install(IMAGE);
        assert!(!ON.load(Ordering::Acquire));
        on_frame();
        assert!(TRIAL.lock().unwrap().is_none());
    }
}
