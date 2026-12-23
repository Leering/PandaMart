//! The looks of a floor as materials of a model of ours: read from stock
//! models in the running title, and put onto the floor. Then its two files.
//!
//! The title draws an effect for instances only right if all materials of an
//! object have one (`checkdraw::Drawn::one_way`). The plasterboard and the
//! timber have such effects, the other looks do not. One object never holds
//! both kinds. So a floor shows another white instead of the plaster, and the
//! timber has the pale marble's effect with the pictures of the gate. NOBODY
//! HAS SEEN THAT TIMBER YET: the first run of a drawn house has to show it. If
//! it looks wrong, one line in `shown` makes it walnut.

use super::checkdraw::Drawn;
use super::draw::{self, Covered, Marks, Material, Model, PALETTE};
use super::mesh::{Look, Storey};
use super::trial::archetype;
use super::types::{self, Definition, TypeFile};
use super::{Host, Memory, mm3, stock};
use crate::shop::joaat;

/// Another number, other files for the same floor and the same materials.
const VERSION: u64 = 5;
/// From this distance on a floor is not drawn, and from this one on in less
/// detail (m), as the stock sheets of a house.
pub(super) const FAR: [f32; 2] = [80., 12.];
/// Those of the stock grill's definition. They were the same in all five runs
/// which loaded a model of ours (22 December 2026).
pub(super) const FLAGS: u32 = 0x0100_0000;

/// The stock model of each look, in the order of `Look::ALL`.
pub(super) const SHEETS: [&str; Look::ALL.len()] = [
    "prop_am_bk04_marble_03a_1m186x3",
    "prop_am_bk04_stonepanel_08a_1_186x3m",
    "prop_am_bk04_wood_01a",
    "prop_am_gate_res_57a",
    "prop_am_drywall_sheet_01a",
    "prop_am_blinds_roller_01a",
    "prop_am_ld_mission_ds13_marble_01a",
    "mint_rt_pillar_low_01a",
];

/// What a look of the drawing shows in a model. The white of the pillar is for
/// inner walls and ceilings: in the run of 22:50 on 22 December 2026 the
/// pictures of the plasterboard on the marble's effect had stains and light
/// specks, and the pillar's white had none.
pub(super) fn shown(look: Look) -> Look {
    match look {
        Look::Plaster => Look::White,
        own => own,
    }
}

/// The part of a stock model that a look goes by.
#[derive(Clone)]
pub(super) struct Usable {
    pub material: Material,
    pub shader: stock::Shader,
    /// What one picture covers.
    pub fit: Option<stock::Fit>,
    /// Of the whole part (m2).
    pub area: f64,
    /// It has a picture whose key was not found.
    lost: bool,
    /// The stock model's own effect, only for instances. The material has the
    /// marble's.
    own: Option<u32>,
}

impl Usable {
    /// The material of `under` with the pictures of this one.
    fn on(&self, under: &Self) -> Result<Self, String> {
        Ok(Self {
            material: under.material.with_pictures(&self.material)?,
            shader: under.shader.with_pictures(&self.shader),
            own: Some(self.material.effect),
            ..self.clone()
        })
    }

    fn check(self) -> Result<Self, String> {
        let why = if self.material.instanced() {
            "its effect is only for instances"
        } else if self.lost {
            "a picture without a key"
        } else if self.fit.is_none() {
            "the size of its picture is not known"
        } else {
            return Ok(self);
        };
        Err(why.into())
    }
}

/// The largest part that we can use of each of these stock models. Goes once
/// through the title's lists of textures, which took 36 and 57 ms in the runs.
pub(super) fn read(
    memory: &Memory<impl Host>,
    names: &[&str],
    say: impl Fn(String),
) -> Vec<Result<Usable, String>> {
    let look = |name: &str| {
        let key = mm3(name);
        let at = stock::drawable(memory, key)?;
        let a = archetype(memory, key).ok_or("not known")?;
        let size = [a.floats(0x30), a.floats(0x40)];
        let tables = stock::covered(memory, at);
        let mut out = Vec::new();
        for (i, (part, number)) in stock::parts(memory, at)?.into_iter().enumerate() {
            let mesh = stock::mesh(memory, part)?;
            let tried = stock::try_out(&mesh, size);
            let ours = tried.as_ref().map_or([None; 2], |t| t.covers);
            let covers = against(tables.as_ref().map(|t| t.get(i).copied().flatten()), ours);
            out.push((stock::shader(memory, at, number)?, tried, covers));
        }
        Ok::<_, String>((size, out))
    };
    let sheets: Vec<_> = names.iter().map(|n| (*n, look(n))).collect();
    let parts = sheets.iter().filter_map(|s| s.1.as_ref().ok());
    let places = parts.flat_map(|s| s.1.iter().flat_map(|p| p.0.places()));
    let keys = stock::keys(memory, &places.collect::<Vec<_>>());
    let mut rest = &keys[..];
    let mut all = Vec::new();
    for (name, sheet) in sheets {
        let ([min, max], parts) = match sheet {
            Ok(sheet) => sheet,
            Err(why) => {
                say(format!("sheet {name}: {why}"));
                all.push(Err(why));
                continue;
            }
        };
        let mut best: Option<Usable> = None;
        for (shader, tried, covers) in parts {
            let (keys, more) = rest.split_at(shader.places().len());
            rest = more;
            let shown = tried.as_ref().map_or_else(|e| e, |t| &t.shown);
            say(format!(
                "sheet {name}: box {min:?} {max:?}, {}; {covers}; {}; shows {shown}",
                shader.line(keys),
                tried
                    .as_ref()
                    .map_or_else(|_| "corners not read".into(), |t| corners(&t.form))
            ));
            if let Ok(tried) = tried
                && shader.solid_and_in_rays()
                && best.as_ref().is_none_or(|b| b.area < tried.area)
            {
                best = Some(Usable {
                    material: shader.material(keys, tried.form),
                    lost: shader.lost(keys),
                    shader,
                    fit: tried.fit,
                    area: tried.area,
                    own: None,
                });
            }
        }
        all.push(best.ok_or_else(|| "it has no part that we can use".into()));
    }
    all
}

/// How the corners of a part are laid out: number, format, bytes, code and word
/// of the head of each element. The tests have the same (`draw::tests::LAYOUTS`).
fn corners(form: &draw::Form) -> String {
    let one = |e: &draw::Element| {
        let place = format!("{}/{}", e.code, e.place);
        format!(" {}/{}/{}/{place}", e.slot, e.kind, e.size)
    };
    let all: String = form.elements.iter().map(one).collect();
    format!("corners{all}")
}

/// How many square metres one picture covers: by the title's own table for a
/// stock part, and by our sums from its triangles. Our files have a number of
/// that kind for each part, so the two have to agree.
fn against(table: Result<Option<Covered>, &String>, ours: [Option<f64>; 2]) -> String {
    let ours_line = ours.map(|m| m.map_or("none".into(), |m| format!("{m:.3}")));
    let ours_line = ours_line.join(" ");
    let own = match table {
        Ok(Some(own)) => own,
        Ok(None) => return format!("a picture covers {ours_line} m2, its table has no such part"),
        Err(why) => return format!("a picture covers {ours_line} m2, its table: {why}"),
    };
    let part = ours[0].map_or("none".into(), |m| format!("{:.3}", f64::from(own[0]) / m));
    format!(
        "a picture covers {ours_line} m2, by its table {}, {part} of ours",
        own.map(|m| format!("{m:.3}")).join(" ")
    )
}

/// The materials of a house.
#[derive(Clone)]
pub(super) struct Looks(Vec<(Look, Result<Usable, String>)>);

impl Looks {
    /// The looks that a model can show, with their stock models.
    pub(super) fn wanted() -> impl Iterator<Item = (Look, &'static str)> {
        let all = Look::ALL.into_iter().zip(SHEETS);
        all.filter(|(look, _)| shown(*look) == *look)
    }

    /// From what was read of the stock model of each look.
    pub(super) fn of(found: impl IntoIterator<Item = (Look, Result<Usable, String>)>) -> Self {
        let found: Vec<_> = found.into_iter().collect();
        let pale = found.iter().find(|l| l.0 == Look::Pale);
        let good = |found: &Result<Usable, String>| {
            let own = found.clone()?;
            match pale {
                Some((_, Ok(pale))) if own.material.instanced() => own.on(pale)?.check(),
                _ => own.check(),
            }
        };
        let used = found.iter().filter(|(look, _)| shown(*look) == *look);
        Self(used.map(|(look, own)| (*look, good(own))).collect())
    }

    /// The stock model that a look goes by.
    pub(super) fn get(&self, look: Look) -> Result<&Usable, String> {
        let look = shown(look);
        let found = self.0.iter().find(|l| l.0 == look);
        let (_, found) = found.ok_or_else(|| format!("{look:?} was not read"))?;
        found.as_ref().map_err(|why| format!("{look:?}: {why}"))
    }

    /// The first look that cannot be shown.
    pub(super) fn check(&self) -> Result<(), String> {
        let mut all = Self::wanted().map(|(look, _)| self.get(look));
        all.find_map(Result::err).map_or(Ok(()), Err)
    }

    /// One line for each look of the drawing.
    pub(super) fn lines(&self) -> Vec<String> {
        let line = |look| match self.get(look) {
            Err(why) => format!("look {look:?}: not known, {why}"),
            Ok(u) => {
                let [a, b] = u.fit.map_or([0.; 2], |f| f.size);
                let turned = ["", ", turned"][usize::from(u.fit.is_some_and(|f| f.turned))];
                let own = u.own.map_or(String::new(), |own| {
                    format!(", its own {own:08X} is only for instances")
                });
                format!(
                    "look {look:?}: shows {:?}, effect {:08X}, +38 {:04X}{own}; a part of {:.2} m2, one picture {a:.2} x {b:.2} m{turned}",
                    shown(look),
                    u.material.effect,
                    u.material.marks.0,
                    u.area,
                )
            }
        };
        Look::ALL.into_iter().map(line).collect()
    }

    /// The floor with the looks that it shows, each picture as large as on the
    /// leaf of the drawing. One that stands for another is as large as on its
    /// own stock model.
    pub(super) fn dress(&self, floor: &Storey) -> Result<Storey, String> {
        let mut out = floor.clone();
        for (look, model) in &mut out.meshes {
            let fit = self.get(*look)?.fit;
            if shown(*look) != *look {
                natural(model, *look);
            }
            lay(model, *look, &fit.ok_or("no size of a picture")?);
            *look = shown(*look);
        }
        Ok(out)
    }

    /// The model file and the type file of a floor, both through all checks.
    pub(super) fn pack(&self, name: &str, floor: &Storey) -> Result<([Vec<u8>; 2], Drawn), String> {
        let floor = self.dress(floor)?;
        let own = |(look, u): &(Look, Result<Usable, String>)| {
            Some((*look, u.as_ref().ok()?.material.clone()))
        };
        let whole = floor.whole(&self.0.iter().filter_map(own).collect::<Vec<_>>())?;
        let (model, drawn) = draw::checked_with(&whole, Marks::Definition)?;
        Ok(([model, kinds(name, whole.size(), FLAGS)?], drawn))
    }

    /// For the names of the files.
    pub(super) fn version(&self) -> u64 {
        let mut out = VERSION;
        let all = self.0.iter().map(|(look, u)| {
            let own = u.as_ref().map(|u| (&u.material, u.fit));
            format!("{look:?} {own:?}")
        });
        for b in all.collect::<String>().bytes() {
            out = (out ^ u64::from(b)).wrapping_mul(0x100_0000_01B3);
        }
        out
    }
}

/// Bytes of the files of a floor in made-up materials, or why there are none.
#[cfg(test)]
pub(in super::super) fn packed(floor: &Storey) -> Result<usize, String> {
    let (files, _) = tests::made_up().pack("pm_test", floor)?;
    Ok(files.iter().map(Vec::len).sum())
}

/// The type file for one model file of ours.
pub(super) fn kinds(name: &str, size: draw::Solid, flags: u32) -> Result<Vec<u8>, String> {
    types::checked(&TypeFile {
        name: joaat(name.as_bytes()),
        models: vec![Definition::own(name, size, flags, FAR)],
    })
}

/// Gives the picture its natural size, wherever it began. The plasterboard of a
/// ceiling is a leaf up to 12 times as large as its stock model, and its picture
/// grows with it. The white of the pillar was only ever seen at natural size.
fn natural(model: &mut Model, look: Look) {
    for v in &mut model.vertices {
        let ([x, y, z], [p, q, r, w]) = (v.normal, v.tangent);
        let up = [y * r - z * q, z * p - x * r, x * q - y * p].map(|a| a * w);
        let along = |way: [f32; 3]| (0..3).map(|i| v.at[i] * way[i]).sum::<f32>();
        let size = look.size();
        v.texture = [along([p, q, r]) / size[0], along(up) / size[1]];
    }
}

/// Lays the picture as the stock sheet has it. The mesh was made with the size
/// from `Look::size`.
pub(super) fn lay(model: &mut Model, look: Look, fit: &stock::Fit) {
    let was = look.size();
    for v in &mut model.vertices {
        // How far along and up, in m.
        let [along, up] = [0, 1].map(|i| v.texture[i] * was[i]);
        let [a, b] = [along / fit.size[0] as f32, up / fit.size[1] as f32];
        v.texture = if fit.turned { [b, a] } else { [a, b] };
        if fit.turned {
            // Along the picture is now what was up, and the other way round.
            let ([x, y, z], [p, q, r, w]) = (v.normal, v.tangent);
            let up = [y * r - z * q, z * p - x * r, x * q - y * p];
            v.tangent = [w * up[0], w * up[1], w * up[2], -w];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::draw::tests::{laid_out, material};
    use super::super::floor::storey;
    use super::*;

    /// All looks with the made-up material, each with a number of its own, on
    /// the pictures of the stock models as they were measured, and with their
    /// corners laid out as in the title. Timber and Plaster have effects of
    /// their own that are only for instances. No floor is written with them,
    /// so their layout is made up.
    pub(in super::super) fn made_up() -> Looks {
        let sizes = [
            [2.48, 2.39],
            [1.19, 2.95],
            [1.25, 2.95],
            [2.44, 1.9],
            [1.05; 2],
            [1.78; 2],
            [2.84, 2.71],
            [2.83; 2],
        ];
        Looks::of(Look::ALL.into_iter().zip(sizes).map(|(look, size)| {
            let mut material = match look {
                Look::Pale | Look::Grey | Look::Veined => laid_out(0xBCF0_3FC1),
                Look::Walnut => laid_out(0x75D0_99A3),
                Look::Cloth => laid_out(0x8402_7B84),
                Look::White => laid_out(0x77D8_AB27),
                Look::Timber | Look::Plaster => material(true),
            };
            material.buffers[0][0x30] = look as u8;
            material.textures[0].1 += look as u64;
            if [Look::Timber, Look::Plaster].contains(&look) {
                material.marks.0 = 0x8000;
            }
            let own = Usable {
                material,
                shader: stock::Shader::default(),
                fit: Some(stock::Fit {
                    size,
                    turned: false,
                }),
                area: 1.,
                lost: false,
                own: None,
            };
            (look, Ok(own))
        }))
    }

    #[test]
    fn a_floor_shows_the_white_of_the_pillar_and_one_kind_of_effect() {
        let looks = made_up();
        looks.check().unwrap();
        let mut floor = storey().unwrap();
        // The hand rail in the look of the posts.
        let rail = floor.meshes.iter_mut().find(|m| m.0 == Look::Walnut);
        rail.unwrap().0 = Look::Timber;
        // The plasterboard is as large as over a hall.
        let plaster = floor.meshes.iter().position(|m| m.0 == Look::Plaster);
        for v in &mut floor.meshes[plaster.unwrap()].1.vertices {
            v.texture = v.texture.map(|t| t / 12.);
        }
        let (files, drawn) = looks.pack("pm_test", &floor).unwrap();
        assert_eq!(drawn.instanced, [false; 4]);
        let textures = |look: Look| &looks.get(look).unwrap().material.textures;
        let mut seen = floor.meshes.iter().map(|m| m.0).zip(&drawn.materials);
        assert!(seen.all(|(look, m)| m.1 == *textures(look)), "{drawn:X?}");
        // The timber has the marble's numbers under its own pictures.
        let [pale, timber] = [Look::Pale, Look::Timber].map(|l| looks.get(l).unwrap());
        assert_ne!(pale.material.textures, timber.material.textures);
        assert_eq!(pale.material.buffers, timber.material.buffers);
        // One picture of the white covers 2.83 m on every side.
        let dressed = looks.dress(&floor).unwrap();
        let (look, white) = &dressed.meshes[plaster.unwrap()];
        assert_eq!(*look, Look::White);
        white.check().unwrap();
        for t in white.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| white.vertices[usize::from(t[i])]);
            for [a, b] in [[a, b], [b, c], [c, a]] {
                let long = |d: &[f32]| d.iter().map(|v| v * v).sum::<f32>().sqrt();
                let world: [f32; 3] = std::array::from_fn(|i| a.at[i] - b.at[i]);
                let picture: [f32; 2] = std::array::from_fn(|i| a.texture[i] - b.texture[i]);
                assert!((long(&world) - long(&picture) * 2.83).abs() < 1e-3);
            }
        }
        // White beside the plaster is the same material.
        floor.meshes[0].0 = Look::White;
        let (_, drawn) = looks.pack("pm_test", &floor).unwrap();
        assert_eq!((drawn.parts.len(), drawn.materials.len()), (4, 3));
        assert!(files.iter().all(|f| f.len() > 100));
    }

    /// The name of a file comes from its floor, its materials and `VERSION`,
    /// not from its bytes. So whoever changes what is written has to raise the
    /// number, or a house would go by an old name with other contents.
    #[test]
    fn another_file_for_the_same_floor_has_another_name() {
        let whole = draw::tests::floors();
        let model = draw::checked(&whole).unwrap().0;
        // One whose number for the pictures is not the average, and that has a
        // place in them that we do not know.
        let mut other = draw::tests::stretched();
        other.materials = vec![laid_out(0x77D8_AB27)];
        let other = draw::checked(&other).unwrap().0;
        let kinds = kinds("pm_test", whole.size(), FLAGS).unwrap();
        let sum = [&model, &other, &kinds]
            .into_iter()
            .flatten()
            .fold(0xCBF2_9CE4_8422_2325, |sum: u64, b| {
                (sum ^ u64::from(*b)).wrapping_mul(0x100_0000_01B3)
            });
        assert_eq!(
            (VERSION, format!("{sum:016X}")),
            (5, "3F5CED392177786B".into())
        );
    }

    #[test]
    fn a_look_that_cannot_be_shown_refuses_the_floor() {
        let floor = storey().unwrap();
        let good = made_up();
        let with = |change: fn(&mut Result<Usable, String>)| {
            let all = good.0.iter().cloned().map(|(look, mut own)| {
                if look == Look::White {
                    change(&mut own);
                }
                (look, own)
            });
            let looks = Looks::of(all);
            assert_ne!(looks.version(), good.version());
            let why = looks.check().unwrap_err();
            assert_eq!(looks.pack("pm_test", &floor).unwrap_err(), why);
            why
        };
        assert_eq!(with(|u| *u = Err("not loaded".into())), "White: not loaded");
        assert!(with(|u| u.as_mut().unwrap().lost = true).contains("without a key"));
        assert!(with(|u| u.as_mut().unwrap().fit = None).contains("not known"));
        assert_eq!(Looks::of(good.0.clone()).version(), good.version());
        // The plasterboard is never asked for.
        let names: Vec<_> = Looks::wanted().map(|w| w.1).collect();
        assert_eq!(names.len(), 7);
        assert!(!names.contains(&"prop_am_drywall_sheet_01a"));
    }

    /// The picture grows along the tangent and to its other side as before,
    /// and as fast as on the stock sheet.
    #[test]
    fn the_picture_lies_as_on_the_stock_sheet() {
        for turned in [false, true] {
            let mut s = storey().unwrap();
            let fit = stock::Fit {
                size: [2.4, 1.5],
                turned,
            };
            let (look, model) = &mut s.meshes[0];
            lay(model, *look, &fit);
            model.check().unwrap();
            let (mut all, mut upright) = (0, 0);
            for t in model.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| model.vertices[usize::from(t[i])]);
                let sub =
                    |p: [f32; 3], q: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| p[i] - q[i]) };
                let (p, q) = (sub(b.at, a.at), sub(c.at, a.at));
                let [du, dv] =
                    [0, 1].map(|i| [b.texture[i] - a.texture[i], c.texture[i] - a.texture[i]]);
                let turn = du[0] * dv[1] - du[1] * dv[0];
                // Metres for each picture, along and up.
                let u: [f32; 3] = std::array::from_fn(|i| (p[i] * dv[1] - q[i] * dv[0]) / turn);
                let v: [f32; 3] = std::array::from_fn(|i| (q[i] * du[0] - p[i] * du[1]) / turn);
                let long = |a: [f32; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
                let [across, high] = if turned { [1.5, 2.4] } else { [2.4, 1.5] };
                assert!((long(u) - across).abs() < 0.01, "{u:?}");
                assert!((long(v) - high).abs() < 0.01, "{v:?}");
                let ([x, y, z], [tx, ty, tz, w]) = (a.normal, a.tangent);
                let other = [y * tz - z * ty, z * tx - x * tz, x * ty - y * tx];
                let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                assert!((dot(u, [tx, ty, tz]) - across).abs() < 0.01);
                assert!((w * dot(v, other) - high).abs() < 0.01);
                all += 1;
                // On a wall the height of the picture stands upright, or its
                // width if it is turned.
                if z.abs() < 0.5 {
                    let standing = if turned { u } else { v };
                    assert!(standing[2].abs() > 0.99 * long(standing));
                    upright += 1;
                }
            }
            assert!(all > 20 && upright > 10);
        }
    }
}
