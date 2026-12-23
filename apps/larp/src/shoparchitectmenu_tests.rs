//! Whatever the desk offers, the house gets. Every value of every entry of
//! the menu is set here and the house of the drawing built, and any two
//! values of an entry must give different houses in one of the drawings.
//! A new entry or value takes part without a change to the lists below.
use super::super::mansionplan::{Attachment, RoomDoor, RoomKind, edit::*, *};
use super::super::mansiontrial::{built, offered};
use super::desk::{Draft, FIELDS, Field};
use super::draw::{KINDS, TOOLS, Tool, adjust, other_windows, sound};
use std::collections::BTreeMap;

/// One way to set an entry: its value and the drawing with it.
type Setting = (String, Draft);

/// More values than any entry has.
const MANY: usize = 40;

/// One floor of 28 x 18 m. The tools work on the first room.
fn drawing(rooms: &[(RoomKind, [f32; 4], Edge)], garage: (Side, Attachment)) -> Draft {
    let mut d = Draft::default();
    (d.current.garage.side, d.current.garage.attachment) = garage;
    for (pair, &(kind, [x, y, u, v], door_edge)) in rooms.iter().enumerate() {
        d.current.rooms.push(Placement {
            room: Room {
                id: RoomId {
                    side: Side::Left,
                    pair,
                    row: Row::Front,
                },
                floor: Rect::between([x, y], [u, v]),
                spec: RoomSpec {
                    kind,
                    finish: Finish::Oak,
                    door: RoomDoor::Single,
                },
            },
            door_edge,
            offset_m: 0.,
            choice: RoomChoice::default(),
        });
    }
    d.current
        .plan()
        .unwrap_or_else(|e| panic!("{rooms:?}: {e:?}"));
    d
}

/// Between them these have every kind of place which a value can depend on.
/// Only a private room takes other windows than the ones a wall has anyway,
/// so there is one at every outside wall.
fn drawings() -> Vec<Draft> {
    use Attachment::*;
    use Edge::*;
    use RoomKind::*;
    let right = (Side::Right, Attached);
    let mut out = vec![
        drawing(&[(Living, [-14., 5., -7., 12.], Rear)], right),
        drawing(
            &[
                (Aquarium, [6., 6., 14., 13.], Left),
                (Bathroom, [8., 0., 14., 5.], Left),
                (Bathroom, [-14., 0., -8., 5.], Right),
            ],
            (Side::Left, Detached),
        ),
        drawing(
            &[
                (Bedroom, [-9., 6., -4., 11.], Front),
                (Bathroom, [8., 14., 13., 18.], Front),
            ],
            right,
        ),
        drawing(&[(Cinema, [-14., 9., -6., 18.], Front)], right),
        drawing(&[(Empty, [4., 6., 12., 12.], Rear)], right),
    ];
    // In a house of another style a room can go back to the first one.
    out[4].current.choice.style = Some(Style::DarkClub);
    out
}

/// The value of an entry, or None if it does not belong to the house: the
/// camera, the floor on the table, and the design slots, which are drawings
/// of their own.
fn value(d: &Draft, f: Field) -> Option<String> {
    let l = &d.current;
    Some(match f {
        Field::Layout | Field::View | Field::Floor | Field::RemoveFloor => return None,
        Field::Garage => format!("{:?}", l.garage.attachment),
        Field::Bays => l.garage.bays.to_string(),
        Field::Side => format!("{:?}", l.garage.side),
        Field::Door => format!("{:?}", l.front),
        Field::Style => format!("{:?}", l.choice.style),
        Field::HallFloor => format!("{:?}", l.choice.floor),
        Field::Light => format!("{:?}", l.choice.light),
        Field::Garden => format!("{:?}", l.choice.garden),
        Field::Stair => format!("{:?}", l.choice.stair),
        Field::Width | Field::Depth => format!("{:?}", l.house),
        Field::FrontPosition => l.front_x.to_string(),
        Field::GardenPosition => l.garden_x.to_string(),
        Field::GaragePosition => l.garage_y.to_string(),
        Field::Room(i) => format!("{:?}", l.rooms[i].room.spec.kind),
        Field::Opening(i) => format!("{:?}", l.rooms[i].room.spec.door),
    })
}

/// The same for the tools of a room. Move, Resize and Delete have no values.
fn worth(p: &Placement, tool: Tool) -> Option<String> {
    Some(match tool {
        Tool::Move | Tool::Resize | Tool::Delete => return None,
        Tool::Type => format!("{:?}", p.room.spec.kind),
        Tool::Finish => format!("{:?}", p.choice.floor),
        Tool::Wall => format!("{:?}", p.door_edge),
        Tool::Opening => format!("{:?}", p.room.spec.door),
        Tool::Offset => p.offset_m.to_string(),
        Tool::Style => format!("{:?}", p.choice.style),
        Tool::Collection if offered(p.room.spec.kind).is_empty() => return None,
        Tool::Collection => format!("{:?} {}", p.choice.collection, p.choice.second),
        Tool::Furniture => format!("{:?}", p.choice.furniture),
        Tool::Feature => format!("{:?}", p.choice.feature),
    })
}

/// Press right until the first value is back, and take one step each way for
/// a length, which never comes back.
fn settings(
    d: &Draft,
    of: impl Fn(&Draft) -> String,
    press: impl Fn(&Draft, i32) -> Draft,
) -> Vec<Setting> {
    let mut out = vec![(of(d), d.clone())];
    for _ in 0..MANY {
        let next = press(&out[out.len() - 1].1, 1);
        if of(&next) == out[0].0 {
            return out;
        }
        out.push((of(&next), next));
    }
    out.truncate(2);
    let back = press(d, -1);
    out.push((of(&back), back));
    out
}

type Entries = Vec<(String, Vec<Setting>)>;

/// The entries of one drawing with all they can be set to.
fn entries(d: &Draft) -> Entries {
    let mut out = Vec::new();
    let rooms = [Field::Room(0), Field::Opening(0)];
    let fields = FIELDS.iter().copied().chain(rooms);
    out.extend(
        fields
            .filter(|&f| value(d, f).is_some())
            .map(|f| entry(d, f)),
    );
    out.extend(tools(d, |t| !LOOKS.contains(&t)));
    for side in 0..4 {
        let press = |d: &Draft, by| {
            let mut next = d.clone();
            next.current.windows[side] = other_windows(next.current.windows[side], by);
            next
        };
        let of = |d: &Draft| format!("{:?}", d.current.windows[side]);
        out.push((format!("windows {side}"), settings(d, of, press)));
    }
    out
}

fn entry(d: &Draft, f: Field) -> (String, Vec<Setting>) {
    let press = |d: &Draft, by| {
        let mut next = d.clone();
        if next.change(f, by).is_err() {
            next.alter(f, by).unwrap();
        }
        next
    };
    (
        format!("{f:?}"),
        settings(d, |d| value(d, f).unwrap(), press),
    )
}

/// These depend on the type of a room, and have a test for each type.
const LOOKS: [Tool; 5] = [
    Tool::Style,
    Tool::Collection,
    Tool::Finish,
    Tool::Furniture,
    Tool::Feature,
];

/// Some tools of the first room.
fn tools(d: &Draft, of: impl Fn(Tool) -> bool) -> Entries {
    let mut out = Vec::new();
    for &tool in TOOLS.iter().filter(|&&t| of(t)) {
        if worth(&d.current.rooms[0], tool).is_none() {
            continue;
        }
        let press = |d: &Draft, by| {
            let mut next = d.clone();
            adjust(&mut next.current.rooms[0], tool, by);
            next
        };
        let of = |d: &Draft| worth(&d.current.rooms[0], tool).unwrap();
        out.push((format!("{tool:?}"), settings(d, of, press)));
    }
    out
}

fn house(d: &Draft) -> Result<String, String> {
    built(&d.layouts().cloned().collect::<Vec<_>>())
}

/// Which pairs of values look alike in every one of the drawings. Values which
/// the desk refuses in a drawing, such as a door to the street or one behind a
/// wall, wait for the next.
fn duds(drawings: &[Draft], entries: impl Fn(&Draft) -> Entries) -> Vec<String> {
    let mut open: BTreeMap<String, Vec<[String; 2]>> = BTreeMap::new();
    let mut tried: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (n, d) in drawings.iter().enumerate() {
        for (name, all) in entries(d) {
            if n == 0 {
                let pairs = (0..all.len()).flat_map(|i| (0..i).map(move |j| [j, i]));
                let pairs = pairs.map(|p| p.map(|i| all[i].0.clone()));
                open.insert(name.clone(), pairs.collect());
            }
            let left = open.get_mut(&name).unwrap();
            // A length has other values in another drawing.
            let same = |v: &String| all.iter().any(|a| a.0 == *v);
            if left.is_empty() || !left.iter().flatten().all(same) {
                continue;
            }
            let mut homes = BTreeMap::new();
            for (v, d) in &all {
                if left.iter().flatten().any(|o| o == v) && sound(&d.current).is_ok() {
                    let home = house(d).unwrap_or_else(|e| panic!("drawing {n}, {name} {v}: {e}"));
                    homes.insert(v.clone(), home);
                    tried.entry(name.clone()).or_default().push(v.clone());
                }
            }
            left.retain(
                |[a, b]| !matches!((homes.get(a), homes.get(b)), (Some(a), Some(b)) if a != b),
            );
        }
    }
    let left = open.into_iter().flat_map(|(name, pairs)| {
        let tried = tried.remove(&name).unwrap_or_default();
        pairs.into_iter().map(move |[a, b]| {
            let built = [&a, &b].map(|v| tried.iter().filter(|t| *t == v).count());
            format!("{name}: {a} and {b} give the same house, built {built:?} times")
        })
    });
    left.collect()
}

#[test]
fn every_value_of_every_menu_entry_changes_the_house() {
    for (name, all) in entries(&drawings()[0]) {
        assert!(all.len() > 1, "{name} has one value");
    }
    let left = duds(&drawings(), entries);
    assert!(left.is_empty(), "\n{}", left.join("\n"));
}

/// Only a house of more floors has this entry. The automatic side is the one of
/// the garage, so there is one house with its garage on each side.
#[test]
fn every_side_of_the_stairs_changes_the_house() {
    let houses = [Side::Left, Side::Right].map(|side| {
        let mut d = drawing(&[], (side, Attachment::Attached));
        d.add_floor().unwrap();
        d
    });
    let left = duds(&houses, |d| vec![entry(d, Field::Stair)]);
    assert!(left.is_empty(), "\n{}", left.join("\n"));
}

/// The same for what a room of one type offers. The automatic value is one of
/// the others in every single place, so there are rooms of many sizes with
/// their doors on every side, in houses of two styles.
#[test]
fn every_value_which_a_type_of_room_offers_changes_that_room() {
    use Edge::*;
    const SIZES: [[f32; 2]; 6] = [[7., 7.], [5., 5.], [4., 4.], [5., 4.], [8., 6.], [5.5, 6.]];
    let of = |kind| {
        let mut all = Vec::new();
        for [w, d] in SIZES {
            // At outside walls first, then with hall on every side.
            const AMID: [f32; 2] = [-11., 4.];
            for (door, [x, y]) in [
                (Right, [-14., 5.]),
                (Left, [14. - w, 18. - d]),
                (Front, [-14., 18. - d]),
                (Rear, [-14., 2.]),
                (Right, AMID),
                (Left, AMID),
                (Front, AMID),
                (Rear, AMID),
            ] {
                let rooms = [(kind, [x, y, x + w, y + d], door)];
                let mut d = drawing(&rooms, (Side::Right, Attachment::Attached));
                if all.len() % 3 == 1 {
                    d.current.choice.style = Some(Style::DarkClub);
                }
                all.push(d);
            }
        }
        duds(&all, |d| tools(d, |t| LOOKS.contains(&t)))
    };
    let left: Vec<_> = std::thread::scope(|s| {
        // Three threads, because the other tests run at the same time.
        let some = |kinds: &'static [RoomKind]| {
            s.spawn(move || {
                let of = |&k| of(k).into_iter().map(move |l| format!("{k:?}, {l}"));
                kinds.iter().flat_map(of).collect::<Vec<_>>()
            })
        };
        let all: Vec<_> = KINDS.chunks(5).map(some).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(left.is_empty(), "\n{}", left.join("\n"));
}
