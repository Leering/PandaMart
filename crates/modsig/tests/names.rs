//! The names of the table: VISE's for the natives, and the constants of
//! apps\larp\src\modnames.rs written from them.

use std::collections::BTreeMap;

use modsig::resolve::{How, Kind};
use modsig::table::ENTRIES;

/// modnames.rs as the table says it has to be.
fn names_source() -> String {
    let mut natives: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut internal = Vec::new();
    for e in ENTRIES {
        match (e.kind, e.name.split_once("::")) {
            (Kind::Native, Some((space, name))) => natives.entry(space).or_default().push(name),
            (Kind::Native, None) => panic!("the native {} has no namespace", e.name),
            (_, Some(_)) => panic!("{} is no native but has a namespace", e.name),
            (_, None) => internal.push(e.name),
        }
    }
    let mut s = String::from(
        "//! The names of every address the mod uses: VISE's names for the script\n\
         //! natives (`vise::PLAYER::PLAYER_PED_ID`), ours for what VISE has no name\n\
         //! for (`internal::ROOM_CHECK`). Written from crates\\modsig\\src\\table.rs,\n\
         //! where the numbers are; the test `names_match_the_table` in\n\
         //! crates\\modsig\\tests\\names.rs fails when the two differ. A name that is\n\
         //! not in the table does not compile.\n\n\
         /// Script natives by VISE's names (its native map for build 1.0.2.1).\n\
         #[allow(non_snake_case, dead_code)]\npub mod vise {\n",
    );
    for (space, names) in &mut natives {
        names.sort_unstable();
        s += &format!("    pub mod {space} {{\n        use crate::modaddr::Addr;\n");
        for n in names.iter() {
            s += &format!("        pub const {n}: Addr = Addr::named(\"{space}::{n}\");\n");
        }
        s += "    }\n";
    }
    s += "}\n\n/// Functions, globals and vtables of the title that VISE has no name for.\n#[allow(dead_code)]\npub mod internal {\n    use crate::modaddr::Addr;\n";
    internal.sort_unstable();
    for n in internal {
        s += &format!("    pub const {n}: Addr = Addr::named(\"{n}\");\n");
    }
    s + "}\n"
}

/// MODSIG_WRITE_NAMES=1 writes the file anew instead of comparing.
#[test]
fn names_match_the_table() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/larp/src/modnames.rs");
    let want = names_source();
    if std::env::var_os("MODSIG_WRITE_NAMES").is_some() {
        std::fs::write(path, &want).unwrap();
    }
    let have = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    assert!(have == want, "apps\\larp\\src\\modnames.rs is not what the table says: run this test with MODSIG_WRITE_NAMES=1");
}

#[test]
fn every_name_and_key_stands_once() {
    for (i, e) in ENTRIES.iter().enumerate() {
        for other in &ENTRIES[..i] {
            assert_ne!(e.name, other.name);
            assert_ne!(e.legacy, other.legacy, "{} and {}", e.name, other.name);
        }
        assert_eq!(modsig::table::key(e.name), e.legacy);
        if let How::Native(id) = e.how {
            assert_eq!(modsig::table::native_id(e.name), id);
        }
    }
}

/// The local file which the environment variable `name` names. Not set:
/// one line that names the variable, and the test is skipped. Set and not
/// readable: a failure.
fn local(name: &str) -> Option<Vec<u8>> {
    let Ok(path) = std::env::var(name) else {
        eprintln!("skipped: {name} is not set");
        return None;
    };
    Some(std::fs::read(&path).unwrap_or_else(|e| panic!("{name} names {path}: {e}")))
}

/// The same for a file of text.
fn local_text(name: &str) -> Option<String> {
    local(name).map(|bytes| String::from_utf8(bytes).unwrap_or_else(|e| panic!("the file that {name} names is no text: {e}")))
}

/// Against VISE's own list (MODSIG_VISE_NAMES names the file, the
/// natives.<build>.json of any VISE version; skipped when it is not set):
/// each native of the table has there the same id, name and RVA. Where a
/// newer list spells a name differently, VISE's spelling counts: the
/// failure names both, and the table's row and its uses are renamed.
#[test]
fn native_names_are_vises() {
    let Some(text) = local_text("MODSIG_VISE_NAMES") else {
        return;
    };
    // "hash": "0x..", "name": "..", "rva": "0x.." in each object, in this order.
    let mut vise: BTreeMap<u64, (String, u32)> = BTreeMap::new();
    let field = |obj: &str, key: &str| -> String {
        let at = obj.find(&format!("\"{key}\"")).unwrap_or_else(|| panic!("no {key} in {obj}"));
        let rest = &obj[at + key.len() + 2..];
        let open = rest.find('"').unwrap();
        let close = rest[open + 1..].find('"').unwrap();
        rest[open + 1..open + 1 + close].to_string()
    };
    let list = &text[text.find("\"natives\"").expect("a natives list")..];
    for obj in list.split('{').skip(1) {
        let hex = |s: String| u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap();
        vise.insert(hex(field(obj, "hash")), (field(obj, "name"), hex(field(obj, "rva")) as u32));
    }
    assert!(vise.len() > 6_000, "{} natives read from the file that MODSIG_VISE_NAMES names", vise.len());
    let mut bad = Vec::new();
    let mut count = 0;
    for e in ENTRIES {
        let How::Native(id) = e.how else { continue };
        count += 1;
        match vise.get(&id) {
            Some((name, rva)) if name == e.name && *rva == e.legacy => {}
            Some((name, rva)) if *rva == e.legacy => bad.push(format!("{} {id:#x}: VISE calls it {name} now", e.name)),
            Some((name, rva)) => bad.push(format!("{} {id:#x} at {:#x}: VISE has {name} at {rva:#x}", e.name, e.legacy)),
            None => bad.push(format!("{} {id:#x}: not in VISE's list", e.name)),
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    println!("{count} natives carry VISE's name, id and RVA");
}

/// The proof that the names changed no address: keys-904e359.txt is what
/// the table resolved to on build 1794606036 before the natives were
/// renamed (each old key, its RVA, its kind). The table of today gives the
/// same for every one of those keys, and has no other.
#[test]
fn old_keys_resolve_as_before() {
    let Some(file) = local("MODSIG_EXE") else {
        return;
    };
    let image = modsig::Image::from_file(&file).unwrap();
    assert_eq!(image.timestamp, 1_794_606_036);
    let report = modsig::resolve_all(&image);
    let now: BTreeMap<u32, (u32, String)> =
        report.entries.iter().map(|r| (r.entry.legacy, (*r.result.as_ref().expect(r.entry.name), format!("{:?}", r.entry.kind)))).collect();
    let hex = |s: &str| u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap();
    let mut before = 0;
    for line in include_str!("keys-904e359.txt").lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let mut f = line.split('\t');
        let (key, rva, kind) = (hex(f.next().unwrap()), hex(f.next().unwrap()), f.next().unwrap());
        let have = now.get(&key).unwrap_or_else(|| panic!("the old key {key:#x} is gone"));
        assert_eq!((have.0, have.1.as_str()), (rva, kind), "the old key {key:#x}");
        before += 1;
    }
    // The keys added since, each named here: the places of the one-object
    // houses, which were bare numbers in shoponemodel.rs and its parts, and
    // the pad and keys of a native port.
    const ADDED: [(u32, &str); 17] = [
        (0xca3370, "Function"), (0x99aad40, "Global"), (0x7455e68, "Global"), (0x76d5c60, "Global"), (0x76d5cd0, "Global"),
        (0xa92e8a0, "Global"), (0xa92e7d0, "Global"), (0x61fffd0, "Vtable"), (0x8420aa0, "Global"), (0xab83ec0, "Global"),
        (0x99a6b48, "Global"), (0x7c21ac8, "Global"), (0x84063d8, "Global"),
        (0x20cd2b0, "Function"), (0x439edc0, "Function"), (0x9ab17e8, "Global"), (0x9ab1ae8, "Global"),
    ];
    for (key, kind) in ADDED {
        let have = now.get(&key).unwrap_or_else(|| panic!("the added key {key:#x} is not in the table"));
        assert_eq!((have.0, have.1.as_str()), (key, kind), "the added key {key:#x}");
    }
    assert_eq!(before + ADDED.len(), now.len(), "the table has keys that neither the old one had nor this test names");
    println!("{before} old keys: each resolves to the address and kind it had at 904e359");
}

/// The yardstick for the natives from VISE's list: with the handlers taken
/// from the list (each checked in the exe) and no scan of our own for them,
/// every entry of the table resolves to the address our own scan gives.
/// Skipped when MODSIG_EXE or MODSIG_VISE_NAMES is not set.
#[test]
fn vises_list_gives_the_addresses_of_our_own_scan() {
    let (Some(file), Some(text)) = (local("MODSIG_EXE"), local_text("MODSIG_VISE_NAMES")) else {
        return;
    };
    let image = modsig::Image::from_file(&file).unwrap();
    let list = modsig::vise::read(&text).unwrap();
    let (natives, missing) = modsig::vise::handlers(&image, &list, ENTRIES).unwrap();
    assert!(missing.is_empty(), "not in VISE's list: {missing:?}");
    let ours = modsig::resolve_all(&image);
    let theirs = modsig::resolve_given(&image, ENTRIES, &natives);
    assert_eq!(ours.entries.len(), theirs.entries.len());
    for (a, b) in ours.entries.iter().zip(&theirs.entries) {
        assert_eq!(a.result, b.result, "{}", a.entry.name);
        assert!(b.result.is_ok(), "{}", b.entry.name);
    }
    println!("{} entries: the same address from VISE's list as from our own scan", theirs.entries.len());
}

/// A list that does not belong to the exe is refused whole: a handler's
/// offset that leads to another native, and a name that carries another id.
#[test]
fn a_list_of_another_game_is_refused() {
    let Some(file) = local("MODSIG_EXE") else {
        return;
    };
    let image = modsig::Image::from_file(&file).unwrap();
    let natives: Vec<(&str, u64, u32)> = ENTRIES.iter().filter_map(|e| if let How::Native(id) = e.how { Some((e.name, id, e.legacy)) } else { None }).collect();
    let list_of = |rows: &[(&str, u64, u32)]| {
        let mut list = modsig::vise::List { build: "x".into(), ..Default::default() };
        for (name, id, rva) in rows {
            list.by_name.insert((*name).to_string(), modsig::vise::Row { id: *id, rva: *rva });
        }
        list
    };
    assert!(modsig::vise::handlers(&image, &list_of(&natives), ENTRIES).is_ok());
    let mut moved = natives.clone();
    moved[0].2 = natives[1].2;
    let e = modsig::vise::handlers(&image, &list_of(&moved[..1]), ENTRIES).unwrap_err();
    assert!(e.starts_with(natives[0].0), "{e}");
    let mut other = natives.clone();
    other[0].1 ^= 1;
    assert!(modsig::vise::handlers(&image, &list_of(&other), ENTRIES).is_err());
    // A name the list lacks is named, and its handler is not handed out.
    let (given, missing) = modsig::vise::handlers(&image, &list_of(&natives[1..]), ENTRIES).unwrap();
    assert_eq!(missing, [natives[0].0]);
    assert!(given.handler(natives[0].1).is_err());
}
