//! The furniture which a player chooses for a room apart from its style. The
//! wall panels, the pictures and the ceiling lamp stay those of the style.
//!
//! The sets of a type of room are drawn for walls of the same depth, so the
//! pieces of one stand before the panels of another without a change. The
//! tests below lay every pair in rooms.
use super::super::mansionplan::RoomKind;
use super::choice::Style;
use super::interior::Furniture;
use super::rooms::{KEEP, LAMP, Lamp, Part, Pose, Set};
use super::sets;
use std::sync::OnceLock;

/// The furniture of a style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Collection(pub Style);

/// What a room of this type can have. In every other one the pieces are the
/// same in all styles, or a single one is good enough.
pub(crate) fn offered(kind: RoomKind) -> &'static [Collection] {
    const ALL: &[Collection] = &[
        Collection(Style::WarmModern),
        Collection(Style::LightMarble),
        Collection(Style::DarkClub),
        Collection(Style::Classic),
    ];
    match kind {
        RoomKind::Living | RoomKind::Dining | RoomKind::Bedroom | RoomKind::Study => ALL,
        _ => &[],
    }
}

/// A set of furniture, and whether it is the second look of it. None is the
/// one of the style.
pub(crate) type Pick = (Option<Collection>, bool);

/// The long table in dark wood, with everything else of its set.
pub(crate) const DARK_TABLE: Pick = (Some(Collection(Style::WarmModern)), true);

/// What the desk offers for a room of this size. The dark table only comes
/// with the full set.
pub(crate) fn picks(kind: RoomKind, amount: Furniture, size: [f32; 2]) -> Vec<Pick> {
    let mut out = vec![(None, false)];
    out.extend(offered(kind).iter().map(|c| (Some(*c), false)));
    let whole = is_full(sets::set(kind, Style::WarmModern, true).least, amount, size);
    out.extend((kind == RoomKind::Dining && whole).then_some(DARK_TABLE));
    out
}

const KINDS: usize = 4;
const STYLES: usize = Style::ALL.len();

/// The set of a room in this style with the chosen furniture.
pub(super) fn set(
    kind: RoomKind,
    style: Style,
    (chosen, second): Pick,
    full: bool,
) -> &'static Set {
    static MIXED: [OnceLock<Set>; KINDS * STYLES * STYLES * 4] =
        [const { OnceLock::new() }; KINDS * STYLES * STYLES * 4];
    let own = sets::set_with(kind, style, full, second);
    let kinds = [
        RoomKind::Living,
        RoomKind::Dining,
        RoomKind::Bedroom,
        RoomKind::Study,
    ];
    let found = chosen.filter(|c| offered(kind).contains(c) && c.0 != style);
    let (Some(Collection(from)), Some(k)) = (found, kinds.iter().position(|&k| k == kind)) else {
        return own;
    };
    let at = (k * STYLES + style as usize) * STYLES + from as usize;
    let at = at * 4 + usize::from(second) * 2 + usize::from(full);
    MIXED[at].get_or_init(|| {
        // The carpet of the classic sets is red and blue. Between the walls of
        // another style the plain one of that style takes its place.
        let plain = from == Style::Classic;
        mix(own, sets::set_with(kind, from, full, second), plain)
    })
}

/// Furniture before the walls and under the lamp of another set. Built once
/// for each pair and kept until the game ends.
fn mix(walls: &Set, pieces: &Set, plain: bool) -> Set {
    // The spot of a large room is the same in every style.
    let lamp = walls.parts.iter().find(|p| p.drop == LAMP);
    let rug = walls.parts.iter().find(|p| p.pose == Pose::Rug);
    let mut parts: Vec<Part> = Vec::new();
    for (set, hung) in [(pieces, false), (walls, true)] {
        let kept: Vec<_> = (0..set.parts.len())
            .filter(|&i| set.parts[i].is_hung() == hung)
            .collect();
        let start = parts.len();
        // A link never leads from the furniture to the wall or back.
        let link = |i: Option<u8>| {
            let at = kept.iter().position(|&k| Some(k) == i.map(usize::from))?;
            Some((start + at) as u8)
        };
        let moved = kept.iter().map(|&i| {
            let old = &set.parts[i];
            let mut p = old.clone();
            (p.needs, p.twin) = (link(old.needs), link(old.twin));
            match (old.pose, lamp, rug) {
                (_, Some(l), _) if old.drop == LAMP => (p.model, p.scale) = (l.model, l.scale),
                (Pose::Rug, _, Some(r)) if plain => {
                    p = r.clone();
                    p.drop = old.drop;
                }
                _ => {}
            }
            p
        });
        let moved: Vec<_> = moved.collect();
        parts.extend(moved);
    }
    // The light without a fixture washes the wall.
    let mut wash = walls.lamps.iter().filter(|l| l.of.is_none());
    let lamps = pieces.lamps.iter().map(|l| {
        let Some(i) = l.of else {
            return wash.next().unwrap_or(l).clone();
        };
        let mut l = l.clone();
        // The furniture comes first, so its fixtures only close ranks.
        let before = pieces.parts[..usize::from(i)].iter();
        l.of = Some(i - before.filter(|p| p.is_hung()).count() as u8);
        l.color = walls.lamps[0].color;
        l
    });
    Set {
        least: std::array::from_fn(|i| walls.least[i].max(pieces.least[i])),
        lamps: Vec::leak(lamps.collect()),
        parts: Vec::leak(parts),
    }
}

/// What these pieces are for, in the words of the desk.
pub(super) fn name<'a>(mut parts: impl Iterator<Item = &'a Part>) -> Option<&'static str> {
    let main = parts.find(|p| p.drop == KEEP && p.needs.is_none() && !p.is_hung())?;
    Some(words(main.model.name)).filter(|w| !w.is_empty())
}

fn main_piece(set: &Set) -> &'static str {
    name(set.parts.iter()).unwrap_or_default()
}

fn words(model: &str) -> &'static str {
    match model {
        "prop_am_sofa_13a_2s" => "White sofa, brown cushions",
        "mint_yacht_seat_01a" => "Cream sofa, gold edge",
        "prop_am_sofa_33a_3s" => "Light grey sofa, steel feet",
        "prop_am_sofa_modern_01a" => "Black leather sofa",
        "prop_am_sofa_39a_4s" => "Rounded light grey sofa",
        "prop_am_bed_bk04_apt_1_01a" => "Bed with a curved headboard",
        "prop_am_bed_queen_nb13b_01a" => "White bed, navy cushion",
        "prop_am_bed_double_nb15b_hotel_01a" => "White hotel bed",
        "prop_am_bed_king_02a" => "Wide bed in dark wood",
        "prop_am_bed_queen_02a" => "Bed in dark wood",
        "prop_am_table_modern_03a" => "Pale wood desk, steel legs",
        "mint_desk_wood_01a" => "Grey wooden desk",
        "prop_am_bk04_apt1b_desk_01a" => "Desk in dark wood",
        "mint_dn10_desk_ornate_01a" => "Carved desk with leather",
        "mint_yacht_dining_table_01a" => "Long pale table",
        "mint_yacht_dining_table_01b" => "Long dark table",
        "mint_table_marble_01a" => "Round marble table",
        "prop_am_table_conference_01a" => "Long red-brown table",
        "prop_am_table_dining_02b" => "Round wooden table",
        "prop_am_table_ornate_01a" => "Round glass table",
        _ => "",
    }
}

/// The main piece which a room of this size will most likely get, before the
/// house has been resolved.
pub(crate) fn likely(
    kind: RoomKind,
    style: Style,
    chosen: Pick,
    amount: Furniture,
    size: [f32; 2],
) -> &'static str {
    let full = is_full(set(kind, style, chosen, true).least, amount, size);
    main_piece(set(kind, style, chosen, full))
}

fn is_full([a, b]: [f32; 2], amount: Furniture, [w, d]: [f32; 2]) -> bool {
    match amount {
        Furniture::Small => false,
        Furniture::Full => true,
        _ => w >= a && d >= b || d >= a && w >= b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [RoomKind; 4] = [
        RoomKind::Living,
        RoomKind::Dining,
        RoomKind::Bedroom,
        RoomKind::Study,
    ];

    fn pairs() -> impl Iterator<Item = (RoomKind, Style, Style, bool)> {
        let styles = |k| {
            let of = move |a| Style::ALL.map(|b| [false, true].map(|full| (k, a, b, full)));
            Style::ALL
                .into_iter()
                .flat_map(move |a| of(a).into_iter().flatten())
        };
        KINDS.into_iter().flat_map(styles)
    }

    #[test]
    fn a_mixed_set_has_the_furniture_of_one_style_and_the_walls_of_the_other() {
        let same = |a: &Part, b: &Part| {
            std::ptr::eq(a.model, b.model) && a.scale == b.scale && a.z == b.z && a.drop == b.drop
        };
        for (kind, style, from, full) in pairs() {
            let why = format!("{kind:?} {style:?} with {from:?} {full}");
            let [walls, pieces] = [style, from].map(|s| sets::set(kind, s, full));
            let got = set(kind, style, (Some(Collection(from)), false), full);
            if style == from {
                assert!(std::ptr::eq(got, walls), "{why}");
                continue;
            }
            let split = |s: &'static Set| {
                let (hung, rest): (Vec<_>, Vec<_>) = s.parts.iter().partition(|p| p.is_hung());
                let (lamp, rest): (Vec<_>, Vec<_>) = rest.into_iter().partition(|p| p.drop == LAMP);
                (hung, lamp, rest)
            };
            let (hung, lamp, rest) = split(got);
            let all = |a: &[&Part], b: &[&Part]| {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
            };
            // The red and blue carpet does not leave the classic rooms.
            let rug = |s: &'static Set| s.parts.iter().find(|p| p.pose == Pose::Rug);
            let swapped = from == Style::Classic && rug(walls).is_some();
            assert_eq!(rug(got).is_some(), rug(pieces).is_some(), "{why}");
            if let Some(r) = rug(got) {
                let of = rug(if swapped { walls } else { pieces }).unwrap();
                assert!(
                    std::ptr::eq(r.model, of.model) && r.scale == of.scale,
                    "{why}"
                );
                assert_eq!(r.drop, rug(pieces).unwrap().drop, "{why}");
                assert!(
                    from != Style::Classic || !std::ptr::eq(r.model, rug(pieces).unwrap().model),
                    "{why}"
                );
            }
            let bare = |all: Vec<&'static Part>| -> Vec<_> {
                all.into_iter().filter(|p| p.pose != Pose::Rug).collect()
            };
            assert!(all(&hung, &split(walls).0), "{why}");
            assert!(all(&bare(rest), &bare(split(pieces).2)), "{why}");
            assert_eq!((lamp.len(), split(walls).1.len()), (1, 1), "{why}");
            assert!(
                std::ptr::eq(lamp[0].model, split(walls).1[0].model),
                "{why}"
            );
            assert_eq!(lamp[0].scale, split(walls).1[0].scale, "{why}");
            // Every link leads to the same piece as before.
            let to = |s: &Set, i: Option<u8>| i.map(|i| s.parts[usize::from(i)].model.name);
            let old = pieces.parts.iter().filter(|p| !p.is_hung());
            let old = old.map(|p| (pieces, p));
            let old = old.chain(
                walls
                    .parts
                    .iter()
                    .filter(|p| p.is_hung())
                    .map(|p| (walls, p)),
            );
            for (p, (s, q)) in got.parts.iter().zip(old) {
                assert_eq!(to(got, p.needs), to(s, q.needs), "{why}");
                assert_eq!(to(got, p.twin), to(s, q.twin), "{why}");
            }
            // As many lamps as before, each at the fixture it had.
            assert_eq!(got.lamps.len(), pieces.lamps.len(), "{why}");
            for (l, old) in got.lamps.iter().zip(pieces.lamps) {
                assert_eq!(l.color, walls.lamps[0].color, "{why}");
                let pose = |s: &Set, l: &Lamp| l.of.map(|i| s.parts[usize::from(i)].pose);
                assert_eq!(pose(got, l), pose(pieces, old), "{why}");
                if pose(got, l) == Some(Pose::Stand) {
                    assert_eq!(to(got, l.of), to(pieces, old.of), "{why}");
                }
            }
        }
    }

    /// It stands between the walls of every style, and only the table differs
    /// from the pale one.
    #[test]
    fn the_dark_table_is_offered_where_the_full_set_stands() {
        for style in Style::ALL {
            let [pale, dark] = [false, true].map(|second| {
                let pick = (Some(Collection(Style::WarmModern)), second);
                set(RoomKind::Dining, style, pick, true)
            });
            assert_eq!(main_piece(dark), "Long dark table");
            assert_eq!(
                (dark.least, dark.parts.len()),
                (pale.least, pale.parts.len())
            );
            let other = |(a, b): &(&Part, &Part)| !std::ptr::eq(a.model, b.model);
            let both = dark.parts.iter().zip(pale.parts);
            assert_eq!(both.filter(other).count(), 1);
        }
        let has = |kind, amount, size| picks(kind, amount, size).contains(&DARK_TABLE);
        assert!(has(RoomKind::Dining, Furniture::Auto, [6., 6.]));
        assert!(!has(RoomKind::Dining, Furniture::Auto, [5., 8.]));
        assert!(!has(RoomKind::Dining, Furniture::Small, [8., 8.]));
        assert!(!has(RoomKind::Living, Furniture::Full, [8., 8.]));
        assert_eq!(picks(RoomKind::Kitchen, Furniture::Full, [8., 8.]).len(), 1);
    }

    #[test]
    fn every_set_a_player_can_choose_has_words_for_its_main_piece() {
        for (kind, style, from, full) in pairs() {
            let set = set(kind, style, (Some(Collection(from)), false), full);
            let words = main_piece(set);
            assert!(
                !words.is_empty() && words.len() <= 28,
                "{kind:?} {from:?}: {words}"
            );
            assert_eq!(words, main_piece(sets::set(kind, from, full)));
        }
        assert!(offered(RoomKind::Kitchen).is_empty());
        let kitchen = set(
            RoomKind::Kitchen,
            Style::Classic,
            (Some(Collection(Style::DarkClub)), false),
            true,
        );
        assert!(std::ptr::eq(
            kitchen,
            sets::set(RoomKind::Kitchen, Style::Classic, true)
        ));
    }
}
