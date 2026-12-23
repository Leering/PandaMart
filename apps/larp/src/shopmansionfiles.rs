//! The files of our models on disk: their folder, their names, and which of
//! them this session has written.
//!
//! The title takes a name once and keeps its file until the game ends. So the
//! name of a floor comes from all that is in it. A changed floor never meets a
//! name the title knows, and the same floor has its name again after a restart.
//!
//! If a name fails in the title, the floor gets another one, which is the next
//! number after the first. There are `NAMES` of them for a floor and session.
//! The title does not keep a file open, so a file may be gone when the player
//! comes back. It is looked at before each house and written again.
//!
//! What earlier sessions left goes before the first floor of this one is
//! written. The title has heard of none of it then, and nothing has to remember
//! which file belongs to which house. A floor is written anew in a fraction of
//! a second.
//!
//! Two games may run beside each other, and the title does not keep a file
//! open. So nothing is cleared while another game uses the folder.
use super::super::onemodel::{self, mesh::Storey, trial::title_path};
use super::super::{mm3, switch};
use super::models::{Fail, Title};
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// Makes the files of a floor and lets the title know them.
pub(in super::super) trait Packer: Send + Sync {
    /// See `Title::ready`: `pack` takes the materials from stock models.
    fn ready(&self) -> Result<bool, Fail>;
    /// Another number, other files for the same floor. It comes from these
    /// materials too, so it is known after `ready` has said yes.
    fn version(&self) -> u64;
    /// Before the first floor of each house: the file that a crash leaves
    /// behind (shopmodelguard.rs). Without it there must be no model. On any
    /// thread, since it waits for the disk.
    fn begin(&self) -> Result<(), Fail>;
    /// The model and its type file. On any thread. It asks neither the title
    /// nor the disk. The same for the same name and floor.
    fn pack(&self, name: &str, floor: &Storey) -> Result<[Vec<u8>; 2], Fail>;
    /// Whether the title has room for so many more models of two files each,
    /// and some to spare. `Err` also if that cannot be read. On the script
    /// thread, before the first `known` of a house.
    fn room(&self, models: usize) -> Result<(), Fail>;
    /// Whether the title has the model. The first call hands the files over.
    /// After an `Err` nobody asks for this name again. Once a pass, on the
    /// script thread.
    fn known(&self, name: &str, files: [&Path; 2]) -> Result<bool, Fail>;
    /// See `Title::pass`.
    fn pass(&self, floors: Option<bool>, loaded: bool, now: u64) -> Result<(), Fail>;
    /// See `Title::dare`.
    fn dare(&self);
}

/// Below the folder of the mod's own saves.
const FOLDER: &str = "models";
/// Beside the folder. Every game that has written a model keeps it locked, and
/// Windows lets go of it when the game ends, also after a crash.
const USED: &str = "models-in-use";
/// In the order of `Packer::pack`.
const ENDS: [&str; 2] = ["zdr", "ztyp"];
/// Most bytes of one session. A floor of 744 corners has 48 KB, so this is
/// room for a hundred of the largest ones.
const MOST: u64 = 64 << 20;
/// The names a floor may use up in one session. Each takes a place of the title
/// that never comes free again.
const NAMES: u64 = 3;
/// A floor with built-in furniture is larger than this. One without has 0.2 MB
/// at the most (4,384 corners in the five floors of tall-five-c).
const LARGE: u64 = 1 << 19;
/// Kept for floors without it, so that a house can still be written when there
/// is no room for its built-ins any more.
const KEPT: u64 = 16 << 20;

struct Made {
    name: String,
    files: [PathBuf; 2],
    bytes: u64,
    /// The title has heard of it.
    given: bool,
    /// It failed there, and nothing is made of it any more.
    spoiled: bool,
}

struct Files {
    packer: Box<dyn Packer>,
    dir: PathBuf,
    /// The floors of this session, by the key of their model.
    made: Mutex<HashMap<u64, Made>>,
    /// The lock of the folder, once the old files are gone. Held while a floor is
    /// written, because the plan of a house which the player left runs beside the
    /// next one.
    used: Mutex<Option<Option<File>>>,
}

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

/// FNV-1a over all that the files of a floor come from.
fn content(version: u64, s: &Storey) -> u64 {
    let mut out = 0xCBF2_9CE4_8422_2325u64;
    let mut add = |bytes: &[u8]| {
        for b in bytes {
            out = (out ^ u64::from(*b)).wrapping_mul(0x100_0000_01B3);
        }
    };
    add(&version.to_le_bytes());
    // The same for 0 and -0.
    let mut all = |v: &[f32]| v.iter().for_each(|v| add(&(v + 0.).to_le_bytes()));
    all(&s.min);
    all(&s.max);
    for o in &s.obstacles {
        all(&o.middle);
        all(&o.half);
        all(o.axes.as_flattened());
    }
    for (_, m) in &s.meshes {
        for v in &m.vertices {
            all(&v.at);
            all(&v.normal);
            all(&v.tangent);
            all(&v.texture);
        }
    }
    for (look, m) in &s.meshes {
        add(&(*look as u32).to_le_bytes());
        add(&(m.vertices.len() as u32).to_le_bytes());
        m.indices.iter().for_each(|i| add(&i.to_le_bytes()));
    }
    out
}

/// Whether a file of the folder is one of ours, also a half written one.
fn ours(name: &str) -> bool {
    let name = name.strip_suffix(".tmp").unwrap_or(name);
    let Some((stem, end)) = name.split_once('.') else {
        return false;
    };
    let Some((key, floor)) = stem.strip_prefix("pm_").and_then(|s| s.split_once('_')) else {
        return false;
    };
    let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    ENDS.contains(&end)
        && key.len() == 16
        && key.bytes().all(hex)
        && !floor.is_empty()
        && floor.bytes().all(|b| b.is_ascii_digit())
}

/// Deletes what earlier sessions left. A file which cannot go stays: it has
/// its own name and is in nobody's way.
fn sweep(dir: &Path) -> io::Result<()> {
    for file in std::fs::read_dir(dir)? {
        let file = file?;
        if file.file_name().to_str().is_some_and(ours) {
            let _ = std::fs::remove_file(file.path());
        }
    }
    Ok(())
}

/// Makes the folder, and clears it if no other game uses it. The answer keeps
/// others from clearing it while it is open. A lock that fails is no reason
/// against a house: then nothing is cleared.
fn enter(dir: &Path) -> io::Result<Option<File>> {
    std::fs::create_dir_all(dir)?;
    let file = dir.with_file_name(USED);
    let open = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(file);
    let used = match open {
        Ok(used) => used,
        Err(why) => {
            tracing::warn!("house: old models stay, {USED} cannot be opened: {why}");
            return Ok(None);
        }
    };
    match used.try_lock() {
        Ok(()) => {
            sweep(dir)?;
            let _ = used.unlock();
        }
        Err(why) => tracing::info!("house: old models stay, another game may use them: {why}"),
    }
    // It fails only while another game clears the folder, for a moment.
    for _ in 0..20 {
        if used.try_lock_shared().is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Ok(Some(used))
}

/// Under another name first, so that no half of a file has the right one.
fn put(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut half = file.as_os_str().to_owned();
    half.push(".tmp");
    let done = std::fs::write(&half, bytes).and_then(|()| std::fs::rename(&half, file));
    if done.is_err() {
        let _ = std::fs::remove_file(&half);
    }
    done
}

/// What makes the floors of a house models, and None for single parts. An
/// outer None: nobody knows yet.
pub(in super::super) type Found = Option<Option<Arc<dyn Title>>>;

/// `kept` is the answer for the rest of the session. It is looked for until
/// there is one. The folder is beside the mod's own saves, and a new game has
/// none before its first save.
pub(in super::super) fn found(kept: &mut Found) -> Option<Arc<dyn Title>> {
    if kept.is_none() {
        *kept = opened(onemodel::packer(), crate::modsave::folder());
    }
    kept.clone().flatten()
}

/// The folder of the models, below that of the mod's own saves. `Err` if the
/// title cannot take the files in it, and then every house is of single parts.
pub(in super::super) fn folder(saves: &Path) -> Result<PathBuf, String> {
    let dir = saves.join(FOLDER);
    let fits = if dir.is_absolute() {
        title_path(&dir.join("pm_0123456789abcdef_0.ztyp"), false).map(drop)
    } else {
        Err("the path is not a whole one".into())
    };
    match fits {
        Ok(()) => Ok(dir),
        Err(why) => Err(format!("no folder for models: {why}: {}", dir.display())),
    }
}

/// Without a maker of models, or with a folder that the title cannot read,
/// every house is of single parts.
fn opened(packer: Option<Box<dyn Packer>>, dir: Option<PathBuf>) -> Found {
    let Some(packer) = packer else {
        return Some(None);
    };
    Some(match Files::new(&dir?, packer) {
        Ok(files) => Some(Arc::new(files)),
        Err(why) => {
            tracing::warn!("house: {why}, so every house is built of single parts");
            None
        }
    })
}

impl Files {
    /// `dir` is the folder of the mod's own saves.
    fn new(dir: &Path, packer: Box<dyn Packer>) -> Result<Self, String> {
        Ok(Self {
            packer,
            dir: folder(dir)?,
            made: Mutex::default(),
            used: Mutex::default(),
        })
    }
}

impl Title for Files {
    fn ready(&self) -> Result<bool, Fail> {
        self.packer.ready()
    }

    fn write(&self, floor: &Storey) -> Result<u64, Fail> {
        // Also for a floor that this session has written before.
        self.packer.begin()?;
        let mut used = held(&self.used);
        let first = content(self.packer.version(), floor);
        let name = |n: u64| format!("pm_{:016x}_{}", first.wrapping_add(n), floor.floor);
        let spoiled = |name: &String| {
            let made = held(&self.made);
            made.values().any(|m| m.name == *name && m.spoiled)
        };
        let name = (0..NAMES).map(name).find(|name| !spoiled(name));
        let name = name.ok_or_else(|| {
            Fail::Always(format!("{NAMES} names of the floor failed in this session"))
        })?;
        let model = mm3(&name);
        let (mut before, mut again) = (0, false);
        for (key, m) in held(&self.made).iter() {
            again |= m.name == name;
            if *key == model && m.name != name {
                let why = format!("{name} has the key of {}", m.name);
                return Err(Fail::Always(why));
            }
            before += m.bytes;
        }
        let packed = self.packer.pack(&name, floor)?;
        let bytes = packed.iter().map(|p| p.len() as u64).sum::<u64>();
        let most = if bytes > LARGE { MOST - KEPT } else { MOST };
        if !again && before + bytes > most {
            return Err(Fail::Always(format!(
                "no room for {bytes} bytes, the models of this session have {before} of {most}"
            )));
        }
        let fault = |e: io::Error| format!("{}: {e}", self.dir.display());
        if used.is_none() {
            *used = Some(enter(&self.dir).map_err(fault)?);
        }
        let files = ENDS.map(|end| self.dir.join(format!("{name}.{end}")));
        for (file, bytes) in files.iter().zip(&packed) {
            if again && std::fs::read(file).is_ok_and(|b| b == *bytes) {
                continue;
            }
            if again {
                tracing::warn!(
                    "house: {} was gone or damaged, writing it again",
                    file.display()
                );
                std::fs::create_dir_all(&self.dir).map_err(fault)?;
            }
            put(file, bytes).map_err(fault)?;
        }
        if again {
            return Ok(model);
        }
        // The title has a fixed number of places for files, and none is free
        // again before the game ends.
        let mut made = held(&self.made);
        if switch("LARP_TEST_DND").as_deref() == Some("1") {
            tracing::info!(
                "house: wrote {name}, floor {} of this session, {bytes} bytes",
                made.len() + 1
            );
        }
        made.insert(
            model,
            Made {
                name,
                files,
                bytes,
                given: false,
                spoiled: false,
            },
        );
        Ok(model)
    }

    fn room(&self, models: &[u64]) -> Result<(), Fail> {
        let made = held(&self.made);
        let new = models
            .iter()
            .filter(|m| made.get(m).is_none_or(|m| !m.given));
        match new.count() {
            0 => Ok(()),
            n => self.packer.room(n),
        }
    }

    fn known(&self, model: u64) -> Result<bool, Fail> {
        let mut made = held(&self.made);
        let m = made
            .get_mut(&model)
            .ok_or("this session did not write it")?;
        m.given = true;
        let known = self.packer.known(&m.name, m.files.each_ref().map(|f| &**f));
        m.spoiled |= known.is_err();
        known
    }

    fn spoiled(&self, model: u64) {
        if let Some(m) = held(&self.made).get_mut(&model) {
            m.spoiled = true;
        }
    }

    fn pass(&self, floors: Option<bool>, loaded: bool, now: u64) -> Result<(), Fail> {
        self.packer.pass(floors, loaded, now)
    }

    fn dare(&self) {
        self.packer.dare();
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::onemodel::mesh::{self, Look, Skin, Solid};
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    /// Its files hold their name and nothing else, up to `size`. The title
    /// refuses a file that is not whole.
    struct Fake {
        size: usize,
        version: u64,
        packed: Arc<AtomicUsize>,
        /// How often it was told of a floor, before anything else.
        begun: AtomicUsize,
    }

    impl Packer for Fake {
        fn begin(&self) -> Result<(), Fail> {
            self.begun.fetch_add(1, Relaxed);
            let none = || "nobody may write here".into();
            (self.size != DENIED).then_some(()).ok_or_else(none)
        }
        fn pass(&self, floors: Option<bool>, _: bool, _: u64) -> Result<(), Fail> {
            floors.map_or(Ok(()), |_| Err("told".into()))
        }
        fn dare(&self) {}
        fn version(&self) -> u64 {
            self.version
        }
        fn ready(&self) -> Result<bool, Fail> {
            Ok(true)
        }
        fn pack(&self, name: &str, _: &Storey) -> Result<[Vec<u8>; 2], Fail> {
            assert!(self.begun.load(Relaxed) > self.packed.load(Relaxed));
            self.packed.fetch_add(1, Relaxed);
            let mut model = name.as_bytes().to_vec();
            model.resize(self.size.max(name.len()), 0);
            Ok([model, name.as_bytes().to_vec()])
        }
        fn room(&self, models: usize) -> Result<(), Fail> {
            let full = || format!("no room for {models}").into();
            (models < 2).then_some(()).ok_or_else(full)
        }
        fn known(&self, name: &str, files: [&Path; 2]) -> Result<bool, Fail> {
            let whole = |f: &&Path| std::fs::read(f).is_ok_and(|b| b.starts_with(name.as_bytes()));
            files
                .iter()
                .all(whole)
                .then_some(true)
                .ok_or("a file is not whole".into())
        }
    }

    /// For a packer that cannot leave its file.
    const DENIED: usize = 1;

    /// A folder of its own, which goes with the test.
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let own = format!("pandamart-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(own);
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn files(&self) -> Vec<String> {
            let all = std::fs::read_dir(self.0.join(FOLDER)).unwrap();
            let name =
                |f: io::Result<std::fs::DirEntry>| f.unwrap().file_name().into_string().unwrap();
            let mut all: Vec<_> = all.map(name).collect();
            all.sort();
            all
        }
        /// A session of the game, and how often it packed.
        fn session(&self, size: usize, version: u64) -> (Files, Arc<AtomicUsize>) {
            let packed = Arc::<AtomicUsize>::default();
            let fake = Fake {
                size,
                version,
                packed: packed.clone(),
                begun: AtomicUsize::new(0),
            };
            (Files::new(&self.0, Box::new(fake)).unwrap(), packed)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The floors of a slab of this length with another one 4 m over it.
    fn floors(long: f32) -> Vec<Storey> {
        let skin = Some(Skin {
            look: Look::Pale,
            k: 1.,
            turned: false,
        });
        let slab = |n: usize, long| {
            let z = n as f32 * 4.;
            Solid::between(n, [0., 0., z], [long, 5., z + 0.2], [skin; 6])
        };
        let all = [slab(0, 6.), slab(1, long)];
        mesh::build(&all, true).unwrap().storeys
    }

    #[test]
    fn a_floor_has_one_name_and_another_floor_another() {
        let dir = Dir::new("models-names");
        let (files, packed) = dir.session(0, 1);
        let [low, high] = floors(6.).try_into().unwrap();
        let keys = [&low, &high, &low].map(|s| files.write(s).unwrap());
        assert!(keys[0] == keys[2] && keys[0] != keys[1]);
        // The ground floor of the changed house is the same.
        let [same, longer] = floors(7.).try_into().unwrap();
        assert_eq!(files.write(&same), Ok(keys[0]));
        let new = files.write(&longer).unwrap();
        assert!(!keys.contains(&new));
        assert_eq!(packed.load(Relaxed), 5);
        assert_eq!(dir.files().len(), 6);
        assert!(dir.files().iter().all(|f| ours(f)), "{:?}", dir.files());
        // This title has room for one more at a time, and none for one it has.
        assert!(files.room(&[keys[0], new]).is_err());
        for key in [keys[0], keys[1], new] {
            assert_eq!(files.room(&[key]), Ok(()));
            assert_eq!(files.known(key), Ok(true));
        }
        assert_eq!(files.room(&[keys[0], keys[1], new]), Ok(()));
        assert!(files.known(1).is_err());
        // Another packer makes another file of it.
        let (other, _) = dir.session(0, 2);
        assert_ne!(other.write(&low), Ok(keys[0]));
    }

    #[test]
    fn the_first_floor_of_a_session_clears_what_is_left_of_the_last() {
        let dir = Dir::new("models-sweep");
        let (files, _) = dir.session(0, 1);
        let [low, high] = floors(6.).try_into().unwrap();
        let first = [&low, &high].map(|s| files.write(s).unwrap());
        let folder = dir.0.join(FOLDER);
        std::fs::write(folder.join("pm_0123456789abcdef_1.zdr.tmp"), b"half").unwrap();
        let foreign = ["notes.txt", "pm_mine_0.zdr", "pm_0123456789abcdef_1.bak"];
        for f in foreign {
            std::fs::write(folder.join(f), b"not ours").unwrap();
        }
        drop(files);
        let (files, packed) = dir.session(0, 1);
        // The same house has its names again, and no file of the other floor.
        assert_eq!(files.write(&low), Ok(first[0]));
        assert_eq!(packed.load(Relaxed), 1);
        assert_eq!(dir.files().len(), 2 + foreign.len(), "{:?}", dir.files());
        assert!(foreign.iter().all(|f| folder.join(f).exists()));
        // Only once: the title has this one open from now on.
        assert_eq!(files.write(&high), Ok(first[1]));
        assert_eq!(dir.files().len(), 4 + foreign.len());
    }

    /// The files of A are from the last session. B is written first, which
    /// clears them, and A has to stand after it.
    #[test]
    fn a_house_of_the_last_session_is_written_again_after_another() {
        let dir = Dir::new("models-again");
        let [a, b] = [6., 9.].map(|long| floors(long).remove(1));
        let old = dir.session(0, 1).0.write(&a).unwrap();
        let (files, packed) = dir.session(0, 1);
        let new = files.write(&b).unwrap();
        assert_ne!(new, old);
        assert_eq!(files.write(&a), Ok(old));
        assert_eq!(packed.load(Relaxed), 2);
        assert_eq!(files.room(&[old]), Ok(()));
        assert_eq!((files.known(old), files.known(new)), (Ok(true), Ok(true)));
    }

    /// The title has none of its files open while a house stands, so nothing
    /// else keeps them on the disk.
    #[test]
    fn a_second_game_leaves_the_files_of_the_first() {
        let dir = Dir::new("models-two");
        let [a, b, c] = [6., 9., 12.].map(|long| floors(long).remove(1));
        dir.session(0, 1).0.write(&c).unwrap();
        let first = dir.session(0, 1).0;
        let house = first.write(&a).unwrap();
        assert_eq!(dir.files().len(), 2, "{:?}", dir.files());
        let second = dir.session(0, 1).0;
        second.write(&b).unwrap();
        assert_eq!(dir.files().len(), 4, "{:?}", dir.files());
        assert_eq!(first.known(house), Ok(true));
        // The first one ends, and a third begins beside the second.
        drop(first);
        dir.session(0, 1).0.write(&c).unwrap();
        assert_eq!(dir.files().len(), 6, "{:?}", dir.files());
        // Alone again, the next one clears them all.
        drop(second);
        dir.session(0, 1).0.write(&c).unwrap();
        assert_eq!(dir.files().len(), 2, "{:?}", dir.files());
    }

    /// The title reads a file only when it needs it, so one that has gone in the
    /// meantime would leave a hole in the house.
    #[test]
    fn a_file_that_is_gone_or_damaged_is_written_again() {
        let dir = Dir::new("models-damaged");
        let (files, _) = dir.session(0, 1);
        let low = &floors(6.)[0];
        let model = files.write(low).unwrap();
        assert_eq!(files.known(model), Ok(true));
        let folder = dir.0.join(FOLDER);
        let read = || {
            dir.files()
                .iter()
                .map(|f| std::fs::read(folder.join(f)).unwrap())
                .collect::<Vec<_>>()
        };
        let whole = read();
        let harm: [&dyn Fn(&Path); 4] = [
            &|f| std::fs::remove_file(f).unwrap(),
            &|f| std::fs::write(f, b"").unwrap(),
            &|f| std::fs::write(f, b"pm_other").unwrap(),
            &|_| std::fs::remove_dir_all(&folder).unwrap(),
        ];
        for harm in harm {
            for file in dir.files() {
                harm(&folder.join(file));
                assert_eq!(files.write(low), Ok(model));
                assert_eq!((read(), files.known(model)), (whole.clone(), Ok(true)));
            }
        }
    }

    #[test]
    fn a_floor_that_fails_in_the_title_gets_two_more_names() {
        let dir = Dir::new("models-spoiled");
        let (files, _) = dir.session(0, 1);
        let [low, high] = floors(6.).try_into().unwrap();
        let first = files.write(&low).unwrap();
        // Its file goes in the moment before the title reads it.
        std::fs::remove_file(dir.0.join(FOLDER).join(&dir.files()[0])).unwrap();
        assert!(files.known(first).is_err());
        let second = files.write(&low).unwrap();
        assert_ne!(second, first);
        // Both are new for the title, so there is no room for them at once.
        assert_eq!(
            (files.room(&[second]), files.known(second)),
            (Ok(()), Ok(true))
        );
        assert_eq!(files.write(&low), Ok(second));
        // The title has this one, and its object carries nobody.
        files.spoiled(second);
        let third = files.write(&low).unwrap();
        assert!(third != first && third != second);
        files.spoiled(third);
        assert!(matches!(files.write(&low), Err(Fail::Always(_))));
        // The other floors have names of their own.
        assert!(files.write(&high).is_ok());
        assert_eq!(dir.files().len(), 7, "{:?}", dir.files());
        assert!(dir.files().iter().all(|f| ours(f)));
        // The next session begins with the first name again.
        assert_eq!(dir.session(0, 1).0.write(&low), Ok(first));
    }

    /// A folder has the name of the lock file, so there is no lock.
    #[test]
    fn without_a_lock_the_house_is_built_and_nothing_is_cleared() {
        let dir = Dir::new("models-unlocked");
        std::fs::create_dir(dir.0.join("models-in-use")).unwrap();
        let [a, b] = [6., 9.].map(|long| floors(long).remove(1));
        dir.session(0, 1).0.write(&a).unwrap();
        let files = dir.session(0, 1).0;
        let house = files.write(&b).unwrap();
        assert_eq!(files.known(house), Ok(true));
        assert_eq!(dir.files().len(), 4, "{:?}", dir.files());
    }

    #[test]
    fn a_new_game_gets_its_folder_with_the_first_save() {
        let dir = Dir::new("models-new");
        let packer = || {
            Some(Box::new(Fake {
                size: 0,
                version: 1,
                packed: Arc::default(),
                begun: AtomicUsize::new(0),
            }) as Box<dyn Packer>)
        };
        // No answer, so the next pass looks again.
        assert!(opened(packer(), None).is_none());
        let files = opened(packer(), Some(dir.0.clone())).unwrap().unwrap();
        assert!(files.write(&floors(6.)[0]).is_ok());
        assert_eq!(dir.files().len(), 2);
        // These two are answers.
        assert!(opened(None, None).is_some_and(|t| t.is_none()));
        let bad = opened(packer(), Some("saves".into()));
        assert!(bad.is_some_and(|t| t.is_none()));
        // One that was found stays, and so does a no.
        let mut kept = Some(Some(files.clone()));
        assert!(found(&mut kept).is_some_and(|t| Arc::ptr_eq(&t, &files)));
        assert!(found(&mut Some(None)).is_none());
    }

    #[test]
    fn no_floor_is_written_without_the_file_for_a_crash() {
        let dir = Dir::new("models-guard");
        let (files, packed) = dir.session(DENIED, 1);
        let low = &floors(6.)[0];
        assert_eq!(files.write(low), Err("nobody may write here".into()));
        assert_eq!(packed.load(Relaxed), 0);
        assert!(!dir.0.join(FOLDER).exists());
        assert_eq!(files.pass(None, true, 0), Ok(()));
        assert_eq!(files.pass(Some(false), true, 0), Err("told".into()));
    }

    #[test]
    fn a_full_folder_or_a_bad_one_is_an_error() {
        let dir = Dir::new("models-full");
        let (files, _) = dir.session(MOST as usize / 2, 1);
        let [low, high] = floors(6.).try_into().unwrap();
        let first = files.write(&low).unwrap();
        assert!(matches!(files.write(&high), Err(Fail::Always(w)) if w.contains("bytes")));
        // What stands is not touched.
        assert_eq!(
            (files.write(&low), files.known(first)),
            (Ok(first), Ok(true))
        );
        assert_eq!(dir.files().len(), 2);
        // A large floor leaves room for small ones.
        let large = Dir::new("models-large");
        let (files, _) = large.session((MOST - KEPT) as usize, 1);
        let why = files.write(&low).unwrap_err().to_string();
        assert!(why.contains("no room"), "{why}");
        assert!(!large.0.join(FOLDER).exists());
        // A file has the name of the folder.
        let other = Dir::new("models-bad");
        std::fs::write(other.0.join(FOLDER), b"").unwrap();
        assert!(other.session(0, 1).0.write(&low).is_err());
        // A folder has the name of the file, so it cannot be renamed.
        let third = Dir::new("models-taken");
        let (files, _) = third.session(0, 1);
        files.write(&high).unwrap();
        let name = format!("pm_{:016x}_0.ztyp", content(1, &low));
        std::fs::create_dir(third.0.join(FOLDER).join(name)).unwrap();
        assert!(matches!(files.write(&low), Err(Fail::Once(_))));
        assert!(third.files().iter().all(|f| !f.ends_with(".tmp")));
        // With the folder and the name of a file 218 bytes are left for the path
        // behind `C:/`.
        let long = |letter: &str, n: usize| "C:/".to_owned() + &letter.repeat(n);
        for (path, fine) in [
            ("saves", false),
            ("C:/A name", true),
            ("C:/Zoë", true),
            ("C:/ÜBUNG", true),
            ("C:/Привет", true),
            ("C:/日本語", true),
            ("C:/🏠", true),
            (&long("a", 218), true),
            (&long("a", 219), false),
            (&long("ü", 109), true),
            (&long("ü", 110), false),
            (&long("🏠", 54), true),
            (&long("🏠", 55), false),
        ] {
            let packer = Fake {
                size: 0,
                version: 1,
                packed: Arc::default(),
                begun: AtomicUsize::new(0),
            };
            let files = Files::new(Path::new(path), Box::new(packer));
            assert_eq!(files.is_ok(), fine, "{path}");
        }
    }
}
