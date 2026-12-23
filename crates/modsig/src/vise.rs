//! VISE's list of script natives: `profiles\natives.<build>.json` beside
//! `vise_core.dll`, format `vise.native_map.v1`. Each row has the native's
//! id (`hash`), VISE's name for it (`NAMESPACE::NAME`) and its handler's
//! offset in the game image (`rva`).
//!
//! Only this format is read. A list that says another format is refused, not
//! guessed at.

use std::collections::HashMap;

use crate::image::Image;
use crate::natives::{Natives, names_itself};
use crate::resolve::{Entry, How, Scope};

pub const FORMAT: &str = "vise.native_map.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub id: u64,
    pub rva: u32,
}

#[derive(Debug, Default)]
pub struct List {
    pub build: String,
    pub by_name: HashMap<String, Row>,
}

/// The text value of `"key": "value"` in `text`, the first one.
fn text_of<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let at = text.find(&format!("\"{key}\""))?;
    let rest = text[at + key.len() + 2..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    Some(&rest[..rest.find('"')?])
}

fn hex(text: &str) -> Option<u64> {
    u64::from_str_radix(text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"))?, 16).ok()
}

/// Reads a list. The error says what does not fit.
pub fn read(text: &str) -> Result<List, String> {
    let rows_at = text.find("\"natives\"").ok_or("the list has no \"natives\"")?;
    let head = &text[..rows_at];
    match text_of(head, "schema") {
        Some(FORMAT) => {}
        Some(other) => return Err(format!("the list's format is {other}, not {FORMAT}")),
        None => return Err("the list names no format".into()),
    }
    let build = text_of(head, "build").ok_or("the list names no build")?.to_string();
    let rows = &text[rows_at..];
    if rows.contains('\\') {
        return Err("a row of the list has an escaped character".into());
    }
    let mut by_name = HashMap::new();
    for (n, row) in rows.split('{').skip(1).enumerate() {
        let row = row.split('}').next().unwrap_or("");
        let field = |key: &str| text_of(row, key).ok_or_else(|| format!("row {n} of the list has no {key}"));
        let name = field("name")?;
        let id = hex(field("hash")?).ok_or_else(|| format!("row {n} ({name}) of the list has an id that is no number"))?;
        let rva = hex(field("rva")?).and_then(|v| u32::try_from(v).ok()).ok_or_else(|| format!("row {n} ({name}) of the list has an offset that is no number"))?;
        if by_name.insert(name.to_string(), Row { id, rva }).is_some() {
            return Err(format!("the list has {name} twice"));
        }
    }
    if by_name.is_empty() {
        return Err("the list has no rows".into());
    }
    Ok(List { build, by_name })
}

/// How the natives of `entries` stand in a list.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Compared {
    /// Same name, same id, same offset as `found` gave.
    pub same: usize,
    /// Names the list does not have.
    pub missing: Vec<&'static str>,
    /// The list has the name with another id: one line each.
    pub other_id: Vec<String>,
    /// Same name and id, another offset (or none found here): one line each.
    pub other_place: Vec<String>,
}

impl Compared {
    pub fn agrees(&self) -> bool {
        self.missing.is_empty() && self.other_id.is_empty() && self.other_place.is_empty()
    }
}

/// Compares every native of `entries` with `list`; `found` gives the offset
/// found for an entry by other means, if any.
pub fn compare(list: &List, entries: &[Entry], found: impl Fn(&Entry) -> Option<u32>) -> Compared {
    let mut out = Compared::default();
    for e in entries {
        let How::Native(id) = e.how else { continue };
        match list.by_name.get(e.name) {
            None => out.missing.push(e.name),
            Some(row) if row.id != id => out.other_id.push(format!("{}: id {id:#018x} here, {:#018x} in the list", e.name, row.id)),
            Some(row) => match found(e) {
                Some(rva) if rva == row.rva => out.same += 1,
                Some(rva) => out.other_place.push(format!("{}: at {rva:#x} here, at {:#x} in the list", e.name, row.rva)),
                None => out.other_place.push(format!("{}: not found here, at {:#x} in the list", e.name, row.rva)),
            },
        }
    }
    out
}

/// The native handlers for `entries` as `list` gives them, each checked in
/// `image`: the function at the list's offset must name the id itself.
/// Checked are the natives of `entries` and the natives their signatures
/// search in. With them: the names of `entries` that the list does not have.
///
/// An error means the list does not belong to this image or to this table
/// (a name with another id, a handler that names another id): nothing of
/// the list may be used then.
pub fn handlers(image: &Image, list: &List, entries: &[Entry]) -> Result<(Natives, Vec<&'static str>), String> {
    let mut by_id: HashMap<u64, u32> = HashMap::new();
    for (name, row) in &list.by_name {
        // Two names for one id are one native; two places for one id are not.
        if by_id.insert(row.id, row.rva).is_some_and(|other| other != row.rva) {
            return Err(format!("the list has id {:#018x} ({name}) at two places", row.id));
        }
    }
    let names = |id: u64, rva: u32, what: &str| match names_itself(image, rva) {
        Some(found) if found == id => Ok(()),
        Some(found) => Err(format!("{what}: the function at {rva:#x} names id {found:#018x}, not {id:#018x}")),
        None => Err(format!("{what}: the function at {rva:#x} is no native handler")),
    };
    let mut missing = Vec::new();
    for e in entries {
        match e.how {
            How::Native(id) => match list.by_name.get(e.name) {
                None => missing.push(e.name),
                Some(row) if row.id != id => return Err(format!("{}: id {id:#018x} here, {:#018x} in the list", e.name, row.id)),
                Some(row) => names(id, row.rva, e.name)?,
            },
            How::Sigs(sigs) => {
                for sig in sigs {
                    if let Scope::Native(id) = sig.scope
                        && let Some(&rva) = by_id.get(&id)
                    {
                        names(id, rva, &format!("the native {id:#018x} that {} is searched in", e.name))?;
                    }
                }
            }
            How::GameBuild(_) => {}
        }
    }
    // A name of ours that the list lacks must not be reached through its id.
    let lacking: Vec<u64> = entries.iter().filter(|e| missing.contains(&e.name)).filter_map(|e| if let How::Native(id) = e.how { Some(id) } else { None }).collect();
    Ok((Natives::given(by_id.into_iter().filter(|(id, _)| !lacking.contains(id))), missing))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::ENTRIES;

    fn list_of(rows: &[(&str, u64, u32)], format: &str) -> String {
        let rows: Vec<String> = rows.iter().map(|(n, id, rva)| format!("{{\n \"hash\": \"0x{id:016X}\",\n \"name\": \"{n}\",\n \"rva\": \"0x{rva:08X}\"\n}}")).collect();
        format!("{{\n\"schema\": \"{format}\",\n\"build\": \"1.0.2.1\",\n\"notes\": \"x\",\n\"natives\": [\n{}\n]\n}}", rows.join(",\n"))
    }

    fn ours() -> Vec<(&'static str, u64, u32)> {
        ENTRIES.iter().filter_map(|e| if let How::Native(id) = e.how { Some((e.name, id, e.legacy)) } else { None }).collect()
    }

    #[test]
    fn a_list_of_our_natives_agrees() {
        let list = read(&list_of(&ours(), FORMAT)).unwrap();
        assert_eq!(list.build, "1.0.2.1");
        let c = compare(&list, ENTRIES, |e| Some(e.legacy));
        assert!(c.agrees(), "{c:?}");
        assert_eq!(c.same, 449);
    }

    #[test]
    fn another_format_is_refused_and_named() {
        let e = read(&list_of(&ours(), "vise.native_map.v2")).unwrap_err();
        assert!(e.contains("vise.native_map.v2"), "{e}");
        assert!(read("{\"natives\": []}").is_err());
        assert!(read(&list_of(&[], FORMAT)).is_err());
        assert!(read("{}").is_err());
    }

    #[test]
    fn each_kind_of_difference_is_told_apart() {
        let mut rows = ours();
        let gone = rows.remove(0).0;
        let other_id = rows[0].0;
        rows[0].1 ^= 1;
        let moved = rows[1].0;
        rows[1].2 += 0x10;
        let list = read(&list_of(&rows, FORMAT)).unwrap();
        let c = compare(&list, ENTRIES, |e| Some(e.legacy));
        assert_eq!(c.missing, [gone]);
        assert_eq!(c.other_id.len(), 1);
        assert!(c.other_id[0].starts_with(other_id));
        assert_eq!(c.other_place.len(), 1);
        assert!(c.other_place[0].starts_with(moved));
        assert_eq!(c.same, 449 - 3);
        assert!(!c.agrees());
    }

    #[test]
    fn a_broken_row_is_an_error_not_a_guess() {
        let good = list_of(&ours()[..2], FORMAT);
        assert!(read(&good.replacen("0x", "", 1)).is_err());
        assert!(read(&good.replacen("\"rva\"", "\"at\"", 1)).is_err());
        let twice = list_of(&[ours()[0], ours()[0]], FORMAT);
        assert!(read(&twice).unwrap_err().contains("twice"));
    }
}
