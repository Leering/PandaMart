//! Where PandaMart's files are, however the DLL was loaded.
//!
//! People who play have `phonemod.ini`, `pandamart.ini`, the pictures and
//! `phonemod-saves` beside the DLL in their loader's mods folder. A DLL that
//! VISE loads from its `plugins` folder must go on using those, and must
//! never copy, move or delete one of them. So: the DLL's own folder when it
//! holds the files; else, for a DLL in a `plugins` folder, the first earlier
//! place that holds them; else the DLL's own folder.

use std::path::{Path, PathBuf};

/// The settings files: the pictures (`catalog`) are read from their folder.
pub const SETTINGS: [&str; 2] = ["phonemod.ini", "pandamart.ini"];
/// The mod's state of each save.
pub const SAVES: [&str; 1] = ["phonemod-saves"];

/// The folder to use and the reason, for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub folder: PathBuf,
    pub why: String,
}

/// Where the mod's files may be from before, for a DLL in `own`: only for a
/// DLL in a folder named `plugins` (VISE's), in this order: the game's
/// folder, its `mods`, the folder above `plugins`, its `mods`.
pub fn earlier_places(own: &Path, exe_folder: Option<&Path>) -> Vec<PathBuf> {
    let in_plugins = own.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("plugins"));
    if !in_plugins {
        return Vec::new();
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for base in [exe_folder, own.parent()].into_iter().flatten() {
        for place in [base.to_path_buf(), base.join("mods")] {
            if place != own && !out.contains(&place) {
                out.push(place);
            }
        }
    }
    out
}

/// The folder that holds one of `names`: `own` first, then `earlier` in
/// order; `own` when none does. `exists` says whether a path is there.
pub fn choose(own: &Path, earlier: &[PathBuf], names: &[&str], exists: impl Fn(&Path) -> bool) -> Chosen {
    let held = |folder: &Path| names.iter().copied().find(|n| exists(&folder.join(n)));
    if let Some(name) = held(own) {
        return Chosen { folder: own.to_path_buf(), why: format!("{name} is beside this DLL") };
    }
    for place in earlier {
        if let Some(name) = held(place) {
            return Chosen { folder: place.clone(), why: format!("{name} is there from before, and none is beside this DLL") };
        }
    }
    Chosen { folder: own.to_path_buf(), why: format!("no {} found anywhere: beside this DLL", names.join(" or ")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(files: &[&str]) -> impl Fn(&Path) -> bool {
        let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        move |p| files.iter().any(|f| f == p)
    }

    #[test]
    fn a_dll_in_a_mods_folder_looks_nowhere_else() {
        let own = Path::new(r"D:\game\mods");
        assert!(earlier_places(own, Some(Path::new(r"D:\game"))).is_empty());
        // Even when another folder holds files, its own folder stays.
        let c = choose(own, &earlier_places(own, Some(Path::new(r"D:\game"))), &SAVES, with(&[r"D:\game\phonemod-saves"]));
        assert_eq!(c.folder, own);
    }

    #[test]
    fn a_plugin_keeps_the_folders_of_people_who_play_already() {
        let own = Path::new(r"D:\game\plugins");
        let places = earlier_places(own, Some(Path::new(r"D:\game")));
        assert_eq!(places, [PathBuf::from(r"D:\game"), PathBuf::from(r"D:\game\mods")]);
        let saves = choose(own, &places, &SAVES, with(&[r"D:\game\mods\phonemod-saves"]));
        assert_eq!(saves.folder, Path::new(r"D:\game\mods"));
        assert!(saves.why.contains("phonemod-saves"));
        let settings = choose(own, &places, &SETTINGS, with(&[r"D:\game\mods\phonemod-saves", r"D:\game\pandamart.ini"]));
        assert_eq!(settings.folder, Path::new(r"D:\game"));
    }

    #[test]
    fn files_beside_the_plugin_win_and_a_new_install_stays_beside_it() {
        let own = Path::new(r"D:\vise\PLUGINS");
        let places = earlier_places(own, Some(Path::new(r"D:\game")));
        assert_eq!(places.len(), 4);
        let beside = choose(own, &places, &SETTINGS, with(&[r"D:\vise\PLUGINS\phonemod.ini", r"D:\game\mods\phonemod.ini"]));
        assert_eq!(beside.folder, own);
        let fresh = choose(own, &places, &SAVES, with(&[]));
        assert_eq!(fresh.folder, own);
        assert!(fresh.why.contains("beside this DLL"));
    }

    #[test]
    fn the_first_earlier_place_in_order_is_taken() {
        let own = Path::new(r"D:\vise\plugins");
        let places = earlier_places(own, Some(Path::new(r"D:\game")));
        let c = choose(own, &places, &SAVES, with(&[r"D:\vise\mods\phonemod-saves", r"D:\game\mods\phonemod-saves"]));
        assert_eq!(c.folder, Path::new(r"D:\game\mods"));
    }
}
