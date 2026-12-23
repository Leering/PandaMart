//! Version 1 has a header and one record per occupied design slot. The mask
//! detects missing records even if the absent design was not the active one.
//! Version 2 adds a (count, active floor) pair per slot to the header and a
//! zero-based floor number after the slot in each layout record.
//! Version 3 is written only for a drawing with choices. It has the shape of
//! version 2, for single floors too. The choices follow the rooms of a floor,
//! and those of the whole house stand on its ground floor. What is absent is
//! automatic. The header ends with the number of choices, so a line which
//! lost its last words does not pass for one with fewer choices.
//! Version 4 is version 3 with the furniture of a room, `collection`. It is
//! written only for a drawing which has one.
//! Room order is part of a floor. Record order in the story save is irrelevant.
use super::super::mansionplan::{edit::*, *};
use super::super::mansiontrial::{Collection, DARK_TABLE};
use super::desk::{Draft, Levels, MAX_FLOORS};
use std::fmt::Write;
use std::str::{FromStr, SplitAsciiWhitespace};

const TAG: &str = "pm_architect";
const SLOTS: usize = 3;
const MAX_LINE: usize = 4096;

// Explicit spellings keep saved designs independent of Rust enum ordering.
trait Label: Sized {
    fn label(self) -> &'static str;
    fn decode(token: &str) -> Option<Self>;
}

macro_rules! labels {
    ($ty:ident { $($variant:ident => $word:literal),+ $(,)? }) => {
        impl Label for $ty {
            fn label(self) -> &'static str {
                match self { $(Self::$variant => $word,)+ }
            }
            fn decode(token: &str) -> Option<Self> {
                match token { $($word => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

labels!(FrontDoor { Pivot => "pivot", Double => "double", Sliding => "sliding" });
labels!(Finish { Oak => "oak", Limestone => "limestone", Terrazzo => "terrazzo", Walnut => "walnut" });
labels!(RoomKind {
    Living => "living", Dining => "dining", Kitchen => "kitchen", Bedroom => "bedroom",
    Bathroom => "bathroom", Dressing => "dressing", Study => "study", Library => "library",
    Cinema => "cinema", Gym => "gym", Bar => "bar", Vault => "vault", Empty => "empty",
    Aquarium => "aquarium",
});
labels!(RoomDoor { Single => "single", Double => "double", Open => "open" });
labels!(Side { Left => "left", Right => "right" });
labels!(Row { Front => "front", Rear => "rear" });
labels!(Attachment { Attached => "attached", Detached => "detached" });
labels!(Drive { Front => "front", OuterSide => "outer" });
labels!(Edge { Front => "front", Right => "right", Rear => "rear", Left => "left" });
labels!(Style {
    WarmModern => "warm_modern", LightMarble => "light_marble", DarkClub => "dark_club",
    Classic => "classic",
});

labels!(Material { Stone => "stone", Marble => "marble" });

// Automatic has no word. It is the absence of a choice.
const WINDOWS: [(Windows, &str); 3] = [
    (Windows::None, "none"),
    (Windows::Some, "some"),
    (Windows::Most, "most"),
];
const AMOUNTS: [(Furniture, &str); 3] = [
    (Furniture::Small, "small"),
    (Furniture::Full, "full"),
    (Furniture::None, "none"),
];
const WALLS: [(Feature, &str); 5] = [
    (Feature::On(Edge::Front), "front"),
    (Feature::On(Edge::Right), "right"),
    (Feature::On(Edge::Rear), "rear"),
    (Feature::On(Edge::Left), "left"),
    (Feature::Off, "off"),
];
/// Outside walls in the order of `Layout::windows`.
const FACES: [&str; 4] = ["street", "garden", "left", "right"];

fn word<T: PartialEq>(words: &[(T, &'static str)], value: T) -> Option<&'static str> {
    words.iter().find(|w| w.0 == value).map(|w| w.1)
}

fn meaning<T: Copy>(words: &[(T, &str)], word: &str) -> Option<T> {
    words.iter().find(|w| w.1 == word).map(|w| w.0)
}

/// Plots are named by whoever surveyed them. An id from a newer list stays in
/// the drawing.
fn is_plot(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
}

/// Everything on this floor which is not automatic, one phrase each.
fn choices(layout: &Layout) -> Option<Vec<String>> {
    let mut out = Vec::new();
    if !layout.upstairs {
        let HouseChoice {
            style,
            stair,
            floor,
            light,
            garden,
            plot,
        } = &layout.choice;
        out.extend(style.map(|s| format!("style {}", s.label())));
        out.extend(stair.map(|s| format!("stair {}", s.label())));
        out.extend(floor.map(|f| format!("floor {}", f.label())));
        out.extend(light.map(|m| format!("light {}", m.id())));
        out.extend(garden.map(|g| format!("garden {}", g.id())));
        if let Some(id) = plot {
            out.push(is_plot(id).then(|| format!("plot {id}"))?);
        }
    }
    for (face, amount) in FACES.iter().zip(layout.windows) {
        out.extend(word(&WINDOWS, amount).map(|w| format!("windows {face} {w}")));
    }
    for (i, p) in layout.rooms.iter().enumerate() {
        let RoomChoice {
            style,
            furniture,
            feature,
            floor,
            collection,
            second,
        } = p.choice;
        out.extend(style.map(|s| format!("room {i} style {}", s.label())));
        out.extend(word(&AMOUNTS, furniture).map(|w| format!("room {i} set {w}")));
        out.extend(word(&WALLS, feature).map(|w| format!("room {i} wall {w}")));
        out.extend(floor.map(|f| format!("room {i} floor {}", f.label())));
        let set = match (collection, second) {
            DARK_TABLE => Some(DARK),
            (c, _) => c.map(|c| c.0.label()),
        };
        out.extend(set.map(|w| format!("room {i} collection {w}")));
    }
    Some(out)
}

/// The long table in dark wood, where the style of a set stands.
const DARK: &str = "dark_table";

fn has_collection(l: &Layout) -> bool {
    l.rooms.iter().any(|p| p.choice.collection.is_some())
}

fn floor_line(index: usize, version: u8, level: usize, layout: &Layout) -> String {
    let g = layout.garage;
    let [x, y] = layout.house.min;
    let [u, v] = layout.house.max;
    let (roof, rise) = match layout.roof {
        Roof::Flat => ("flat", 0),
        Roof::Gable { rise_m } => ("gable", rise_m),
        Roof::Hip { rise_m } => ("hip", rise_m),
    };
    let mut line = format!("{TAG} {version} floor {index}");
    if version > 1 {
        write!(line, " {level}").expect("writing into a String");
    }
    write!(
        line,
        " {} {x} {y} {u} {v} {} {} {} {} {} {} {} {} {} {} {roof} {rise}",
        layout.rooms.len(),
        layout.front.label(),
        layout.front_x,
        layout.garden_x,
        layout.hall_finish.label(),
        g.side.label(),
        g.attachment.label(),
        g.drive.label(),
        g.bays,
        g.depth_m,
        layout.garage_y,
    )
    .expect("writing into a String");
    for p in &layout.rooms {
        let Room { id, floor, spec } = p.room;
        let [x, y] = floor.min;
        let [u, v] = floor.max;
        write!(
            line,
            " room {} {} {} {x} {y} {u} {v} {} {} {} {} {}",
            id.side.label(),
            id.pair,
            id.row.label(),
            spec.kind.label(),
            spec.finish.label(),
            spec.door.label(),
            p.door_edge.label(),
            p.offset_m,
        )
        .expect("writing into a String");
    }
    line
}

pub(super) fn lines(d: &Draft) -> Vec<String> {
    if d.index >= SLOTS || d.other[d.index].is_some() {
        return Vec::new();
    }
    let mut mask = 0u8;
    let mut counts = [0; SLOTS];
    for (i, levels) in d.levels.iter().enumerate() {
        let extra = levels.inactive.len();
        if extra >= MAX_FLOORS || levels.active > extra {
            return Vec::new();
        }
        if i == d.index || d.other[i].is_some() {
            counts[i] = 1 + extra;
            mask |= 1 << i;
        } else if extra != 0 {
            return Vec::new();
        }
    }
    let mut floors = Vec::new();
    for (i, slot) in d.other.iter().enumerate() {
        let active = if i == d.index {
            &d.current
        } else if let Some(l) = slot {
            l
        } else {
            continue;
        };
        let levels = &d.levels[i];
        let (below, above) = levels.inactive.split_at(levels.active);
        for (n, layout) in below.iter().chain([active]).chain(above).enumerate() {
            if layout.upstairs != (n > 0) || layout.rooms.len() > MAX_ROOMS {
                return Vec::new();
            }
            let Some(choices) = choices(layout) else {
                return Vec::new();
            };
            floors.push((i, n, layout, choices));
        }
    }
    let chosen: usize = floors.iter().map(|f| f.3.len()).sum();
    let version = if floors.iter().any(|f| has_collection(f.2)) {
        4
    } else if chosen > 0 {
        3
    } else if counts.iter().any(|&n| n > 1) {
        2
    } else {
        1
    };
    let mut header = format!("{TAG} {version} draft {} {mask}", d.index);
    if version > 1 {
        for (count, levels) in counts.iter().zip(&d.levels) {
            write!(header, " {count} {}", levels.active).expect("writing into a String");
        }
    }
    if version > 2 {
        write!(header, " {chosen}").expect("writing into a String");
    }
    let mut out = vec![header];
    for (index, level, layout, choices) in floors {
        let mut line = floor_line(index, version, level, layout);
        for c in choices {
            line.push(' ');
            line.push_str(&c);
        }
        if line.len() > MAX_LINE {
            return Vec::new();
        }
        out.push(line);
    }
    out
}

fn number<T: FromStr>(fields: &mut SplitAsciiWhitespace<'_>) -> Option<T> {
    fields.next()?.parse().ok()
}

fn metres(fields: &mut SplitAsciiWhitespace<'_>) -> Option<f32> {
    let value: f32 = number(fields)?;
    value.is_finite().then_some(value)
}

fn rect(fields: &mut SplitAsciiWhitespace<'_>) -> Option<Rect> {
    // Preserve min/max order so invalid, inverted coordinates fail validation.
    Some(Rect {
        min: [metres(fields)?, metres(fields)?],
        max: [metres(fields)?, metres(fields)?],
    })
}

fn room(fields: &mut SplitAsciiWhitespace<'_>) -> Option<Placement> {
    if fields.next()? != "room" {
        return None;
    }
    let id = RoomId {
        side: Side::decode(fields.next()?)?,
        pair: number(fields)?,
        row: Row::decode(fields.next()?)?,
    };
    let floor = rect(fields)?;
    let spec = RoomSpec {
        kind: RoomKind::decode(fields.next()?)?,
        finish: Finish::decode(fields.next()?)?,
        door: RoomDoor::decode(fields.next()?)?,
    };
    Some(Placement {
        room: Room { id, floor, spec },
        door_edge: Edge::decode(fields.next()?)?,
        offset_m: metres(fields)?,
        choice: RoomChoice::default(),
    })
}

/// Read the rest of a line and count its choices. A choice made twice is as
/// wrong as an unknown one.
fn chosen(fields: &mut SplitAsciiWhitespace<'_>, layout: &mut Layout) -> Option<usize> {
    fn once<T: Default + PartialEq>(place: &mut T, value: T) -> Option<()> {
        (*place == T::default()).then(|| *place = value)
    }
    let mut n = 0;
    while let Some(first) = fields.next() {
        let ground = !layout.upstairs;
        match first {
            "style" if ground => once(
                &mut layout.choice.style,
                Some(Style::decode(fields.next()?)?),
            )?,
            "stair" if ground => once(
                &mut layout.choice.stair,
                Some(Side::decode(fields.next()?)?),
            )?,
            "floor" if ground => once(
                &mut layout.choice.floor,
                Some(Material::decode(fields.next()?)?),
            )?,
            "light" if ground => once(
                &mut layout.choice.light,
                Some(Mood::from_id(fields.next()?)?),
            )?,
            "garden" if ground => once(
                &mut layout.choice.garden,
                Some(Garden::from_id(fields.next()?)?),
            )?,
            "plot" if ground => {
                let id = fields.next().filter(|id| is_plot(id))?;
                once(&mut layout.choice.plot, Some(id.to_owned()))?;
            }
            "windows" => {
                let face = fields.next()?;
                let i = FACES.iter().position(|f| *f == face)?;
                once(&mut layout.windows[i], meaning(&WINDOWS, fields.next()?)?)?;
            }
            "room" => {
                let i: usize = number(fields)?;
                let c = &mut layout.rooms.get_mut(i)?.choice;
                match (fields.next()?, fields.next()?) {
                    ("style", w) => once(&mut c.style, Some(Style::decode(w)?))?,
                    ("set", w) => once(&mut c.furniture, meaning(&AMOUNTS, w)?)?,
                    ("wall", w) => once(&mut c.feature, meaning(&WALLS, w)?)?,
                    ("floor", w) => once(&mut c.floor, Some(Material::decode(w)?))?,
                    ("collection", DARK) => {
                        once(&mut c.collection, DARK_TABLE.0)?;
                        c.second = true;
                    }
                    ("collection", w) => {
                        once(&mut c.collection, Some(Collection(Style::decode(w)?)))?;
                    }
                    _ => return None,
                }
            }
            _ => return None,
        }
        n += 1;
    }
    Some(n)
}

fn floor(fields: &mut SplitAsciiWhitespace<'_>, upstairs: bool) -> Option<Layout> {
    let count: usize = number(fields)?;
    if count > MAX_ROOMS {
        return None;
    }
    let mut layout = Layout {
        upstairs,
        house: rect(fields)?,
        front: FrontDoor::decode(fields.next()?)?,
        front_x: metres(fields)?,
        garden_x: metres(fields)?,
        hall_finish: Finish::decode(fields.next()?)?,
        garage: GarageSpec {
            side: Side::decode(fields.next()?)?,
            attachment: Attachment::decode(fields.next()?)?,
            drive: Drive::decode(fields.next()?)?,
            bays: number(fields)?,
            depth_m: number(fields)?,
        },
        garage_y: metres(fields)?,
        roof: match (fields.next()?, number::<u8>(fields)?) {
            ("flat", 0) => Roof::Flat,
            ("gable", rise_m) => Roof::Gable { rise_m },
            ("hip", rise_m) => Roof::Hip { rise_m },
            _ => return None,
        },
        rooms: Vec::with_capacity(count),
        choice: HouseChoice::default(),
        windows: Default::default(),
    };
    for _ in 0..count {
        layout.rooms.push(room(fields)?);
    }
    Some(layout)
}

pub(super) fn read(lines: &[String]) -> Option<Draft> {
    // Sort bounded references before decoding. A truncated stack must
    // never turn into a shorter design.
    let mut header = None;
    let mut floors = Vec::new();
    for line in lines {
        let mut fields = line.split_ascii_whitespace();
        if fields.next() != Some(TAG) {
            continue;
        }
        if line.len() > MAX_LINE {
            return None;
        }
        let version: u8 = match fields.next()? {
            "1" => 1,
            "2" => 2,
            "3" => 3,
            "4" => 4,
            _ => return None,
        };
        match fields.next()? {
            "draft" if header.is_none() => header = Some((version, fields)),
            "floor" if floors.len() < SLOTS * MAX_FLOORS => {
                let index: usize = number(&mut fields)?;
                let level: usize = if version > 1 { number(&mut fields)? } else { 0 };
                if index >= SLOTS || level >= MAX_FLOORS {
                    return None;
                }
                floors.push(((index, level), version, fields));
            }
            _ => return None,
        }
    }
    let (version, mut fields) = header?;
    let index: usize = number(&mut fields)?;
    let mask: u8 = number(&mut fields)?;
    if index >= SLOTS || mask >= 1 << SLOTS || mask & (1 << index) == 0 {
        return None;
    }
    // Consume each expected key exactly once, in bottom-to-top order.
    floors.sort_unstable_by_key(|row| row.0);
    let mut floors = floors.into_iter();
    let mut other: [Option<Layout>; SLOTS] = Default::default();
    let mut levels: [Levels; SLOTS] = Default::default();
    let mut choices = 0;
    for (i, slot) in levels.iter_mut().enumerate() {
        let mut house = HouseChoice::default();
        let present = mask & (1 << i) != 0;
        let count: usize = if version > 1 {
            let count = number(&mut fields)?;
            slot.active = number(&mut fields)?;
            count
        } else {
            present as usize
        };
        if count > MAX_FLOORS || (count != 0) != present || slot.active >= count.max(1) {
            return None;
        }
        for n in 0..count {
            let (key, same, mut row) = floors.next()?;
            if key != (i, n) || same != version {
                return None;
            }
            let mut layout = floor(&mut row, n > 0)?;
            choices += chosen(&mut row, &mut layout)?;
            if n == 0 {
                house = layout.choice.clone();
            } else {
                layout.choice = house.clone();
            }
            if n == slot.active {
                other[i] = Some(layout);
            } else {
                slot.inactive.push(layout);
            }
        }
    }
    let stacked = levels.iter().any(|s| !s.inactive.is_empty());
    let mut all = (other.iter().flatten()).chain(levels.iter().flat_map(|s| &s.inactive));
    let furnished = all.any(has_collection);
    let right = match version {
        1 => choices == 0,
        2 => choices == 0 && stacked,
        _ => choices > 0 && number(&mut fields) == Some(choices) && furnished == (version == 4),
    };
    if !right || fields.next().is_some() || floors.next().is_some() {
        return None;
    }
    let d = Draft {
        current: other[index].take()?,
        index,
        other,
        levels,
    };
    d.validate_levels().ok()?;
    Some(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom() -> Layout {
        let mut l = Draft::default().current;
        l.front = FrontDoor::Sliding;
        l.front_x = 1.5;
        l.garden_x = -2.;
        l.hall_finish = Finish::Walnut;
        l.garage = GarageSpec {
            side: Side::Left,
            attachment: Attachment::Detached,
            drive: Drive::OuterSide,
            bays: 4,
            depth_m: 12,
        };
        l.garage_y = 7.5;
        l.roof = Roof::Gable { rise_m: 4 };
        l.rooms.push(Placement {
            room: Room {
                id: RoomId {
                    side: Side::Right,
                    pair: 7,
                    row: Row::Rear,
                },
                floor: Rect::between([-10., 3.], [-3.5, 9.]),
                spec: RoomSpec {
                    kind: RoomKind::Vault,
                    finish: Finish::Terrazzo,
                    door: RoomDoor::Single,
                },
            },
            door_edge: Edge::Right,
            offset_m: 0.125,
            choice: RoomChoice::default(),
        });
        l
    }

    #[test]
    fn version_one_blank_record_can_be_read_with_other_owners() {
        let expected = Draft::default();
        let mut records = vec![
            "pm_architect 1 draft 0 1".to_string(),
            "pm_architect 1 floor 0 0 -14 0 14 18 double 0 0 limestone right attached front 3 11 9 flat 0".to_string(),
        ];
        assert_eq!(lines(&expected), records);
        records.extend([
            "layout ffffffff 00000000 0 0 0 0 0".to_string(),
            "pm_architect_extra 1 draft 2 6".to_string(),
            "@2 pm_architect 1 draft 1 2".to_string(),
        ]);
        assert_eq!(read(&records), Some(expected));
    }

    #[test]
    fn version_one_copied_and_rotated_rooms_stay_byte_exact() {
        let records = vec![
            "pm_architect 1 draft 0 1".to_string(),
            concat!(
                "pm_architect 1 floor 0 2 -14 0 14 18 double 0 0 limestone right attached front 3 11 9 flat 0",
                " room left 0 front -8 4 -4 8 living oak single right 0",
                " room left 1 front -4 4 0 8 living oak single front 0",
            )
            .to_string(),
        ];
        let loaded = read(&records).unwrap();
        assert!(!loaded.current.upstairs);
        assert_eq!(lines(&loaded), records);
    }

    #[test]
    fn every_slot_round_trips_in_any_record_order() {
        let mut guest = Layout::from_design(&Design::guest_wing()).unwrap();
        guest.rooms[0].room.spec.kind = RoomKind::Library;
        let standard = Layout::from_design(&Design::default()).unwrap();
        let mut d = Draft {
            current: guest,
            index: 1,
            other: [Some(custom()), None, Some(standard)],
            levels: Default::default(),
        };
        for index in [1, 0, 2] {
            if d.index != index {
                let next = d.other[index].take().unwrap();
                d.other[d.index] = Some(std::mem::replace(&mut d.current, next));
                d.index = index;
            }
            let mut records = lines(&d);
            assert_eq!(records.len(), 4);
            assert!(records.iter().all(|r| r.starts_with("pm_architect 1 ")));
            records.reverse();
            let loaded = read(&records).unwrap();
            assert_eq!(loaded, d);
            assert_eq!(lines(&loaded), lines(&d));
        }
    }

    fn stacked() -> Draft {
        let mut d = Draft {
            current: custom(),
            ..Draft::default()
        };
        d.current.upstairs = true;
        // Room IDs may recur on independent floors. The selected floor
        // sits between a furnished lower floor and a blank top floor.
        let mut lower = custom();
        lower.rooms[0].room.spec.kind = RoomKind::Library;
        let mut upper = d.current.clone();
        upper.rooms.clear();
        d.levels[0] = Levels {
            active: 1,
            inactive: vec![lower, upper],
        };
        d.other[2] = Some(d.current.clone());
        d.levels[2] = Levels {
            active: 1,
            inactive: vec![custom()],
        };
        d
    }

    #[test]
    fn aquarium_round_trips_on_a_single_floor_and_upstairs() {
        let single = Draft {
            current: custom(),
            ..Draft::default()
        };
        for (version, mut d) in [(1, single), (2, stacked())] {
            d.current.rooms[0].room.spec.kind = RoomKind::Aquarium;
            let saved = lines(&d);
            assert!(saved[0].starts_with(&format!("pm_architect {version} draft ")));
            let active = &saved[1 + d.levels[d.index].active];
            assert!(active.contains(" aquarium terrazzo single right 0.125"));
            let loaded = read(&saved).unwrap();
            assert_eq!(loaded, d);
            assert_eq!(lines(&loaded), saved);
        }
    }

    #[test]
    fn stacks_retain_each_slots_selection_and_bottom_to_top_order() {
        let mut d = stacked();
        let mut saved = lines(&d);
        assert_eq!(saved[0], "pm_architect 2 draft 0 5 3 1 0 0 2 1");
        assert!(saved[1].starts_with("pm_architect 2 floor 0 0 1 "));
        assert!(saved[1].contains(" library "));
        assert!(saved[2].contains(" vault "));
        assert!(saved[3].starts_with("pm_architect 2 floor 0 2 0 "));
        saved.reverse();
        assert_eq!(read(&saved).as_ref(), Some(&d));

        // Switching to a single-floor design must preserve dormant stacks.
        let next = Draft::default().current;
        d.other[0] = Some(std::mem::replace(&mut d.current, next));
        d.index = 1;
        let saved = lines(&d);
        assert_eq!(saved[0], "pm_architect 2 draft 1 7 3 1 1 0 2 1");
        assert_eq!(read(&saved).as_ref(), Some(&d));
        d.levels = Default::default();
        for layout in d.other.iter_mut().flatten() {
            layout.upstairs = false;
        }
        assert_eq!(lines(&d)[0], "pm_architect 1 draft 1 7");
    }

    #[test]
    fn stacks_reject_gaps_duplicates_bad_indices_and_invalid_dormant_floors() {
        let saved = lines(&stacked());
        for i in 0..saved.len() {
            let mut incomplete = saved.clone();
            incomplete.remove(i);
            assert!(read(&incomplete).is_none());
            let mut duplicate = saved.clone();
            duplicate.push(saved[i].clone());
            assert!(read(&duplicate).is_none());
        }
        for (i, old, new) in [
            (0, "draft 0 5", "draft 0 7"),
            (0, "draft 0 5", "draft 0 13"),
            (0, "3 1 0 0", "3 3 0 0"),
            (0, "3 1 0 0", "3 1 0 1"),
            (0, "3 1 0 0", "18446744073709551615 1 0 0"),
            (1, "2 floor", "1 floor"),
            (2, "floor 0 1", "floor 0 0"),
            (3, "floor 0 2", "floor 0 19"),
            (4, "gable 4", "hip 4"),
            (4, "0.125", "NaN"),
            (4, "0.125", "12.5"),
            (5, "floor 2 1 1", "floor 2 1 17"),
        ] {
            let mut broken = saved.clone();
            broken[i] = saved[i].replacen(old, new, 1);
            assert_ne!(broken, saved);
            assert!(read(&broken).is_none(), "accepted {new}");
        }
    }

    #[test]
    fn top_floor_and_dormant_slot_limits_are_checked_before_writing() {
        let mut d = Draft::default();
        let ground = d.current.clone();
        d.current.upstairs = true;
        d.levels[0].inactive = vec![d.current.clone(); MAX_FLOORS - 1];
        d.levels[0].inactive[0] = ground.clone();
        d.levels[0].active = MAX_FLOORS - 1;
        let saved = lines(&d);
        assert_eq!(saved.len(), MAX_FLOORS + 1);
        assert_eq!(read(&saved).as_ref(), Some(&d));
        d.levels[0].active = MAX_FLOORS;
        assert!(lines(&d).is_empty());
        d.levels[0].inactive.push(d.current.clone());
        assert!(lines(&d).is_empty());
        d.levels[0] = Levels::default();
        assert!(lines(&d).is_empty());
        d.current = ground;
        d.levels[2].inactive.push(d.current.clone());
        assert!(lines(&d).is_empty());
    }

    #[test]
    fn missing_duplicate_or_trailing_records_reject_the_entire_draft() {
        let mut d = Draft::default();
        d.other[2] = Some(custom());
        let records = lines(&d);
        assert!(read(&records).is_some());
        assert!(read(&[]).is_none());
        for i in 0..records.len() {
            let mut short = records.clone();
            short.remove(i);
            assert!(read(&short).is_none());
            let mut duplicate = records.clone();
            duplicate.push(records[i].clone());
            assert!(read(&duplicate).is_none());
            let mut extra = records.clone();
            extra[i].push_str(" junk");
            assert!(read(&extra).is_none());
        }
        let mut clipped = records;
        let last = clipped[2].rfind(' ').unwrap();
        clipped[2].truncate(last);
        assert!(read(&clipped).is_none());
    }

    #[test]
    fn untrusted_counts_coordinates_and_unknown_fields_are_rejected() {
        let mut d = Draft::default();
        d.other[2] = Some(custom());
        let saved = lines(&d);
        for (i, old, new) in [
            (0, "1 draft", "2 draft"),
            (0, "draft 0", "draft 1"),
            (0, "draft 0", "draft 99999"),
            (0, "draft 0 5", "draft 0 7"),
            (1, "floor 0", "floor 3"),
            (1, "floor 0 0", "floor 0 18446744073709551615"),
            (1, "flat 0", "flat 4"),
            (1, "14 18", "14 1e35"),
            (1, "-14 0 14", "14 0 -14"),
            (2, "vault", "invalid"),
            (2, "0.125", "NaN"),
            (2, "0.125", "inf"),
            (2, "0.125", "12.5"),
            (2, "gable 4", "gable 255"),
            (2, "-10 3", "-10.25 3"),
        ] {
            let mut broken = saved.clone();
            broken[i] = saved[i].replacen(old, new, 1);
            assert_ne!(broken, saved);
            assert!(read(&broken).is_none(), "accepted {new}");
        }
        let mut large = saved;
        large[1].push_str(&" ".repeat(MAX_LINE));
        assert!(read(&large).is_none());
    }

    // Every choice there is, over two floors of one slot, a dormant slot with
    // two floors and a dormant one without choices.
    fn chosen_everywhere() -> Draft {
        let mut d = stacked();
        d.other[1] = Some(custom());
        for (slot, style) in [(0, Style::DarkClub), (2, Style::Classic)] {
            let choice = HouseChoice {
                style: Some(style),
                stair: Some(Side::Left),
                floor: Some(Material::Stone),
                light: Some(Mood::Neutral),
                garden: Some(Garden::HotTub),
                plot: Some("cedar-hill_2".into()),
            };
            for l in &mut d.levels[slot].inactive {
                l.choice = choice.clone();
            }
            if slot == 0 {
                d.current.choice = choice;
            } else {
                d.other[slot].as_mut().unwrap().choice = choice;
            }
        }
        let ground = &mut d.levels[0].inactive[0];
        ground.windows = [Windows::None, Windows::Most, Windows::Auto, Windows::Some];
        ground.rooms[0].choice = RoomChoice {
            style: Some(Style::LightMarble),
            furniture: Furniture::Small,
            feature: Feature::On(Edge::Left),
            floor: Some(Material::Marble),
            collection: None,
            ..RoomChoice::default()
        };
        d.current.windows[2] = Windows::Most;
        d.current.rooms[0].choice.feature = Feature::Off;
        d
    }

    #[test]
    fn a_drawing_with_choices_is_version_three_and_loads_as_it_was() {
        let d = chosen_everywhere();
        let mut saved = lines(&d);
        // 6 for the house, 3 walls and 4 of a room on the ground floor, 2
        // upstairs, and 6 for the house in the third slot.
        assert_eq!(saved[0], "pm_architect 3 draft 0 7 3 1 1 0 2 1 21");
        assert_eq!(saved.len(), 1 + 3 + 1 + 2);
        assert!(saved[1].ends_with(concat!(
            " style dark_club stair left floor stone light neutral garden hot_tub plot cedar-hill_2",
            " windows street none windows garden most windows right some",
            " room 0 style light_marble room 0 set small room 0 wall left",
            " room 0 floor marble",
        )));
        assert!(saved[2].ends_with(" windows left most room 0 wall off"));
        assert!(saved[3].ends_with(" gable 4"));
        assert!(saved[4].starts_with("pm_architect 3 floor 1 0 1 "));
        saved.reverse();
        assert_eq!(read(&saved), Some(d));
    }

    #[test]
    fn each_choice_alone_needs_version_three_and_without_it_the_old_lines_return() {
        type Set = fn(&mut Layout);
        let sets: [(&str, Set); 24] = [
            ("garden bare", |l| l.choice.garden = Some(Garden::Bare)),
            ("garden sunbeds", |l| {
                l.choice.garden = Some(Garden::Sunbeds)
            }),
            ("garden fountain", |l| {
                l.choice.garden = Some(Garden::Fountain)
            }),
            ("garden hot_tub", |l| l.choice.garden = Some(Garden::HotTub)),
            ("light warm", |l| l.choice.light = Some(Mood::Warm)),
            ("light neutral", |l| l.choice.light = Some(Mood::Neutral)),
            ("light bright", |l| l.choice.light = Some(Mood::Bright)),
            ("floor marble", |l| l.choice.floor = Some(Material::Marble)),
            ("room 0 floor stone", |l| {
                l.rooms[0].choice.floor = Some(Material::Stone)
            }),
            ("room 0 floor marble", |l| {
                l.rooms[0].choice.floor = Some(Material::Marble)
            }),
            ("style warm_modern", |l| {
                l.choice.style = Some(Style::WarmModern)
            }),
            ("style light_marble", |l| {
                l.choice.style = Some(Style::LightMarble)
            }),
            ("stair right", |l| l.choice.stair = Some(Side::Right)),
            ("plot a", |l| l.choice.plot = Some("a".into())),
            ("windows street some", |l| l.windows[0] = Windows::Some),
            ("windows garden none", |l| l.windows[1] = Windows::None),
            ("windows left most", |l| l.windows[2] = Windows::Most),
            ("windows right none", |l| l.windows[3] = Windows::None),
            ("room 0 style classic", |l| {
                l.rooms[0].choice.style = Some(Style::Classic)
            }),
            ("room 0 set full", |l| {
                l.rooms[0].choice.furniture = Furniture::Full
            }),
            ("room 0 set none", |l| {
                l.rooms[0].choice.furniture = Furniture::None
            }),
            ("room 0 wall front", |l| {
                l.rooms[0].choice.feature = Feature::On(Edge::Front)
            }),
            ("room 0 wall right", |l| {
                l.rooms[0].choice.feature = Feature::On(Edge::Right)
            }),
            ("room 0 wall rear", |l| {
                l.rooms[0].choice.feature = Feature::On(Edge::Rear)
            }),
        ];
        let plain = Draft {
            current: custom(),
            ..Draft::default()
        };
        let before = lines(&plain);
        assert!(before[0].starts_with("pm_architect 1 "));
        for (words, set) in sets {
            let mut d = plain.clone();
            set(&mut d.current);
            let saved = lines(&d);
            assert_eq!(saved[0], "pm_architect 3 draft 0 1 1 0 0 0 0 0 1");
            assert_eq!(
                saved[1],
                format!(
                    "{} {words}",
                    before[1].replacen("1 floor 0", "3 floor 0 0", 1)
                )
            );
            let mut loaded = read(&saved).unwrap();
            assert_eq!(loaded, d);
            loaded.current.choice = HouseChoice::default();
            loaded.current.windows = Default::default();
            loaded.current.rooms[0].choice = RoomChoice::default();
            assert_eq!(lines(&loaded), before);
        }
    }

    #[test]
    fn chosen_furniture_is_version_four_and_every_other_drawing_stays_as_it_was() {
        let plain = Draft {
            current: custom(),
            ..Draft::default()
        };
        for (version, d) in [(1, plain), (2, stacked()), (3, chosen_everywhere())] {
            let before = lines(&d);
            assert!(before[0].starts_with(&format!("pm_architect {version} ")));
            let mut chosen = d.clone();
            chosen.current.rooms[0].choice.collection = Some(Collection(Style::Classic));
            let saved = lines(&chosen);
            assert!(saved.iter().all(|l| l.starts_with("pm_architect 4 ")));
            let words = " room 0 collection classic";
            assert_eq!(saved.iter().filter(|l| l.ends_with(words)).count(), 1);
            assert_eq!(read(&saved).as_ref(), Some(&chosen));
            // The same words under the number of an older version.
            let old = saved.iter().map(|l| l.replacen(" 4 ", " 3 ", 1));
            assert!(read(&old.collect::<Vec<_>>()).is_none());
            for (word, bad) in [("classic", "oak"), ("classic", "auto"), (words, "")] {
                let i = saved.iter().position(|l| l.ends_with(words)).unwrap();
                let mut broken = saved.clone();
                broken[i] = saved[i].replacen(word, bad, 1);
                assert!(read(&broken).is_none(), "{bad}");
            }
            // The dark table has a word of its own.
            let own = &mut chosen.current.rooms[0].choice;
            (own.collection, own.second) = DARK_TABLE;
            let dark = lines(&chosen);
            assert_eq!(
                dark.iter()
                    .filter(|l| l.ends_with(" collection dark_table"))
                    .count(),
                1
            );
            assert_eq!(read(&dark).as_ref(), Some(&chosen));
            // Without it the record is the old one to the last byte.
            let own = &mut chosen.current.rooms[0].choice;
            (own.collection, own.second) = (None, false);
            assert_eq!(lines(&chosen), before);
            assert_eq!(read(&before), Some(d));
        }
        // Version 4 without any furniture would have been written as 3.
        let three = lines(&chosen_everywhere());
        let four = three.iter().map(|l| l.replacen(" 3 ", " 4 ", 1));
        assert!(read(&four.collect::<Vec<_>>()).is_none());
    }

    #[test]
    fn a_damaged_or_unknown_choice_rejects_the_whole_drawing() {
        let saved = lines(&chosen_everywhere());
        assert!(read(&saved).is_some());
        for (i, old, new) in [
            // The number of choices, and an unknown version.
            (0, "2 1 21", "2 1 20"),
            (0, "2 1 21", "2 1"),
            (0, "2 1 21", "2 1 21 0"),
            (0, " 3 draft", " 4 draft"),
            (1, " 3 floor", " 2 floor"),
            // The end of a line is missing.
            (1, " room 0 floor marble", ""),
            (1, " floor marble", ""),
            (1, " marble", ""),
            // Made twice, made on the wrong floor, or not known.
            (1, "windows street none", "windows garden none"),
            (1, "room 0 set small", "room 0 wall right"),
            (1, "room 0 set small", "room 0 floor stone"),
            (2, "windows left most", "floor stone"),
            (1, "floor stone", "floor oak"),
            (1, "light neutral", "light dim"),
            (1, "garden hot_tub", "garden pool"),
            (2, "windows left most", "garden bare"),
            (2, "windows left most", "light warm"),
            (1, "room 0 floor marble", "room 0 floor auto"),
            (2, "windows left most", "style classic"),
            (2, "windows left most", "stair left"),
            (2, "windows left most", "plot b"),
            (1, "dark_club", "auto"),
            (1, "dark_club", "ocean"),
            (1, "cedar-hill_2", "Cedar"),
            (1, "street none", "street auto"),
            (1, "street none", "front none"),
            (1, "set small", "set huge"),
            (1, "wall left", "wall ceiling"),
            (1, "room 0 set", "room 1 set"),
        ] {
            let mut broken = saved.clone();
            broken[i] = if new.is_empty() {
                saved[i].strip_suffix(old).unwrap().to_owned()
            } else {
                saved[i].replacen(old, new, 1)
            };
            assert_ne!(broken, saved);
            assert!(read(&broken).is_none(), "accepted {old:?} as {new:?}");
        }
        // The older versions know no choices.
        let one = lines(&Draft::default());
        assert!(read(&[one[0].clone(), format!("{} style classic", one[1])]).is_none());
        // Without any choice it would have been written as version 1.
        let empty = [
            "pm_architect 3 draft 0 1 1 0 0 0 0 0 0".to_owned(),
            one[1].replacen("1 floor 0", "3 floor 0 0", 1),
        ];
        assert!(read(&empty).is_none());
    }

    #[test]
    fn floors_of_one_house_cannot_disagree_about_its_style() {
        let mut d = chosen_everywhere();
        assert!(d.validate_levels().is_ok());
        d.current.choice.style = None;
        assert!(d.validate_levels().is_err());
        d = chosen_everywhere();
        d.current.windows = Default::default();
        assert!(d.validate_levels().is_ok());
    }

    #[test]
    fn the_largest_drawing_with_every_choice_fits_the_record_limits() {
        let mut layout = Draft::default().current;
        layout.house = Rect::between([-20., 0.], [20., 40.]);
        layout.garage_y = 20.;
        layout.choice = HouseChoice {
            style: Some(Style::LightMarble),
            stair: Some(Side::Right),
            floor: Some(Material::Marble),
            light: Some(Mood::Neutral),
            garden: Some(Garden::Fountain),
            plot: Some("p".repeat(32)),
        };
        layout.windows = [Windows::Some; 4];
        for i in 0..MAX_ROOMS {
            let [x, y] = [i % 2, i / 2].map(|n| n as f32);
            let at = [-20. + x * 30., y * 4.];
            layout.rooms.push(Placement {
                room: Room {
                    id: RoomId {
                        side: Side::Right,
                        pair: 100 + i,
                        row: Row::Front,
                    },
                    floor: Rect::between(at, [at[0] + 4.5, at[1] + 4.]),
                    spec: RoomSpec {
                        kind: RoomKind::Aquarium,
                        finish: Finish::Limestone,
                        door: RoomDoor::Double,
                    },
                },
                door_edge: if i % 2 == 0 { Edge::Right } else { Edge::Left },
                offset_m: -0.125,
                choice: RoomChoice {
                    style: Some(Style::LightMarble),
                    furniture: Furniture::Small,
                    feature: Feature::On(Edge::Front),
                    floor: Some(Material::Marble),
                    collection: Some(Collection(Style::LightMarble)),
                    ..RoomChoice::default()
                },
            });
        }
        let mut upper = layout.clone();
        upper.upstairs = true;
        let mut d = Draft {
            current: layout.clone(),
            index: 0,
            other: [None, Some(layout.clone()), Some(layout)],
            levels: Default::default(),
        };
        for l in &mut d.levels {
            l.inactive = vec![upper.clone(); MAX_FLOORS - 1];
        }
        assert_eq!(d.validate_levels(), Ok(()));
        let saved = lines(&d);
        assert_eq!(saved.len(), 58);
        assert_eq!(saved.len(), super::super::MAX_DRAFT_RECORDS);
        let longest = saved.iter().map(String::len).max().unwrap();
        // One more choice of 32 letters for each room still has its place.
        assert!(longest + MAX_ROOMS * 32 <= MAX_LINE, "{longest}");
        assert_eq!(read(&saved), Some(d));
    }

    #[test]
    fn invalid_dormant_geometry_cannot_be_loaded() {
        let mut d = Draft::default();
        let mut l = custom();
        let duplicate = l.rooms[0];
        l.rooms.push(duplicate);
        d.other[1] = Some(l);
        assert!(read(&lines(&d)).is_none());
        d.other[1].as_mut().unwrap().rooms[1].room.id.pair += 1;
        assert!(read(&lines(&d)).is_none());

        // A full-width room with only a front door seals off the garden.
        let mut blocked = Draft::default().current;
        blocked.rooms.push(Placement {
            room: Room {
                floor: Rect::between([-14., 4.], [14., 8.]),
                ..duplicate.room
            },
            door_edge: Edge::Front,
            offset_m: 0.,
            choice: RoomChoice::default(),
        });
        d.other[1] = Some(blocked);
        assert!(read(&lines(&d)).is_none());
    }
}
