//! The mod's state per story save (merge of 2026-12-11): ONE store and ONE
//! writer for the businesses (business.rs) and the drug empire
//! (shopempire.rs). The save itself is never touched: beside the save
//! folder (`<data>\7952987A\larp-mod\`, never inside a provider folder,
//! which xgamesave would take for a container) each story save container
//! has one small text file, `state-<container>.txt`, written each time the
//! title commits that container (`xgamesave::on_write`, on the title's
//! saving thread) and read when the title reads a container whole (a load,
//! `xgamesave::last_load`). Loading an older save brings back that save's
//! state; another slot has its own file.
//!
//! The mods-folder DLL writes under phonemod-saves. A slot missing there
//! can start from the built-in mod's state and parking lot. Both files
//! come from one folder. The built-in files are only read. The title's
//! next save writes the state in play to the DLL folder as usual.
//!
//! THE SAVE'S OWN MONEY PICKS THE STATE (version 3). The title takes its
//! snapshot a moment before it commits, so a purchase or sale of the mod's
//! made in between is in the mod's state at the commit but its money is not
//! in the save (or the other way). The mod therefore samples (the cash total
//! of the inventory, the owners' lines) whenever no money request is out
//! (after each one that ends, and once a second), and at the commit writes
//! the state now plus the states of the last minute, each with its cash
//! total. At a load the inventory's cash total is read and the state with
//! the same total is taken (the newest such; the state now when it
//! matches). Each of the mod's money actions moves the total by its own
//! amount, so the state taken is the one the save's money belongs to,
//! whichever side of the snapshot the action fell. No match (the player's
//! own money moved in that moment too): the state now, with a warning.
//!
//! The file: a version line, the container and version it was written with,
//! `cash <total>` (the state's), then one line per thing, tagged by its owner
//! (`b` a business, `e` the empire), `tag name value ...`; `#` starts a
//! comment. Then the earlier states: `alt <k> cash <total> age <ms>` and
//! their lines prefixed `@<k> `. Each owner takes only its own tag and
//! ignores names it does not know; other lines are kept out of the way.
//! Written to a temporary file, then renamed over the old one. Versions 1
//! (`business-<container>.txt`) and 2 are read (the state now only).
//!
//! When the state of a save is not read yet (the title saving before the
//! world), nothing is written (the file of the last mod save stays).

use crate::modaddr::{Addr, vise};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use larp_hle::modules::xgamesave::{self, SaveSeen};

#[path = "modarchitectdraft.rs"]
mod draft;
pub(crate) use draft::queue as queue_architect_draft;

const VERSION: u32 = 3;
const INVENTORY_ID_FROM_PED: Addr = vise::INVENTORY::_INVENTORY_GET_INVENTORY_ID_FROM_PED;
/// Earlier states kept for a commit: this old at most, this many at most.
const KEEP_MS: u128 = 60_000;
const KEEP: usize = 40;

/// The state of the save in play has been read (or there is no save).
static READY: AtomicBool = AtomicBool::new(false);
// The title saves on another thread. Post the warning from a game tick.
static WRITE_FAILED: AtomicBool = AtomicBool::new(false);
/// Counts the loads applied (each owner restores once per new value).
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// Held while a load is applied and while a save is written, so a save
/// never sees half of a load. Taken BEFORE an owner's own lock, never after.
static WRITE: Mutex<()> = Mutex::new(());

struct Store {
    /// Loads seen (xgamesave), when a new one was noticed in the world, and
    /// the player's ped then.
    loads: u64,
    noticed: Option<Instant>,
    ped: [u64; 2],
    /// The active slot, including Save As, which need not be the last load.
    current: Option<SaveSeen>,
}

static STORE: Mutex<Store> = Mutex::new(Store { loads: 0, noticed: None, ped: [0; 2], current: None });
static NEXT_MS: AtomicU64 = AtomicU64::new(0);

/// A sampled state: when, the inventory's cash total, the owners' lines.
#[derive(Clone)]
struct Point {
    at: Instant,
    cash: i64,
    lines: Vec<String>,
}

/// The states sampled since the last load (a leaf lock: taken last).
static POINTS: Mutex<Vec<Point>> = Mutex::new(Vec::new());
static SAMPLE_NEXT: AtomicU64 = AtomicU64::new(0);
static SAMPLE_ENDED: AtomicU64 = AtomicU64::new(u64::MAX);

/// The home clock has just jumped. Check the new date on the next idle
/// inventory sample, before the bed requests a native save. The normal
/// save guard, BuckMe readback and paid-through dates still apply.
pub(crate) fn woke_up() {
    SAMPLE_NEXT.store(0, Ordering::Relaxed);
}

/// The folder of the mod's own files. None before a save was read or written.
pub(crate) fn folder() -> Option<PathBuf> {
    let store = STORE.lock().unwrap_or_else(|e| e.into_inner());
    store.current.as_ref().map(|s| s.mod_dir.clone())
}

/// Whether the state of the save in play has been read.
pub(crate) fn ready() -> bool {
    READY.load(Ordering::Acquire)
}

/// Starts the store (with the shop): the title's commits are watched. Once.
pub(crate) fn install() {
    xgamesave::on_write(saved);
}

fn safe(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

fn file_of(seen: &SaveSeen) -> PathBuf {
    seen.mod_dir.join(format!("state-{}.txt", safe(&seen.name)))
}

fn legacy_file_of(seen: &SaveSeen) -> PathBuf {
    seen.mod_dir.join(format!("business-{}.txt", safe(&seen.name)))
}

fn owners_lines() -> Vec<String> {
    let mut lines = crate::business::save_lines();
    lines.extend(crate::shopempire::save_lines());
    lines.extend(crate::shopstash::save_lines());
    lines.extend(crate::shopentry::save_deed());
    lines.extend(crate::shoprooms::fixture_save_lines());
    lines.extend(crate::shoplayout::save_lines());
    lines.extend(crate::shoprooms::architect::save_lines());
    lines.extend(crate::shoprooms::house::save_lines());
    lines.extend(crate::shoppets::save_lines());
    lines.extend(crate::shoprooms::yacht::save_lines());
    lines.extend(crate::shoprooms::cruise::save_lines());
    lines.extend(crate::shoprooms::guards::save_lines());
    lines.extend(crate::shop::med::save_line());
    lines.extend(crate::shopconcierge::save_lines());
    lines.extend(crate::business::upgrades::save_lines());
    lines.extend(crate::shoprooms::fitness::save_lines());
    lines.extend(crate::shoprooms::lot::save_lines());
    lines.extend(crate::shoprooms::hangar::save_lines());
    lines
}

fn strip(l: &str) -> String {
    l.split('#').next().unwrap_or("").trim().to_owned()
}

/// The file's text: the state now (`lines`, with the cash total it goes
/// with if known) and the earlier states (newest first, one per total).
fn compose(seen: &SaveSeen, from: &str, lines: &[String], cash: Option<i64>, earlier: &[(i64, u128, Vec<String>)]) -> String {
    let mut text = format!("larp-mod-state {VERSION}\ncontainer {} version {}\nfrom {from}\ncash {}\n", seen.name, seen.version, cash.map_or_else(|| "-".to_owned(), |c| c.to_string()));
    for l in lines {
        text.push_str(l);
        text.push('\n');
    }
    for (k, (c, age, ls)) in earlier.iter().enumerate() {
        text.push_str(&format!("alt {} cash {c} age {age}\n", k + 1));
        for l in ls {
            text.push_str(&format!("@{} {l}\n", k + 1));
        }
    }
    text
}

/// The title has already committed, even if the mod's own write fails.
/// Advance the draft destination under WRITE and release STORE before I/O.
fn write_for_commit(store: &Mutex<Store>, seen: &SaveSeen, write: impl FnOnce(&str) -> std::io::Result<()>) -> std::io::Result<()> {
    let previous = store.lock().unwrap_or_else(|e| e.into_inner()).current.replace(seen.clone());
    let from = previous.map_or_else(|| "-".to_owned(), |c| format!("{} version {}", c.name, c.version));
    write(&from)
}

/// The title committed a save (its saving thread): the state is written
/// beside it, if it is the state of the game in play.
fn saved(seen: &SaveSeen) {
    // A mod that refused to start writes nothing beside the title's save.
    if crate::modaddr::is_off() {
        return;
    }
    // Story saves only (the title also commits its profile, `Player`).
    if !seen.name.starts_with("SARC") {
        return;
    }
    let _write = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    if !READY.load(Ordering::Acquire) {
        if generation() == 0 && crate::shopmoney::buckme::compat::record(seen) {
            tracing::info!("mod state: checking startup save {} v{} after inventory settles", seen.name, seen.version);
            return;
        }
        tracing::info!("mod state: the title saved {} v{} before the state of the save in play was read; nothing written", seen.name, seen.version);
        return;
    }
    write_ready(seen);
}

/// Requires WRITE and fully restored owners. Never call saved recursively.
fn write_ready(seen: &SaveSeen) {
    let mut lines = owners_lines();
    // The cash total the state now goes with (the newest sample, if it is
    // this state), and the earlier states of the last minute, newest first,
    // one per cash total.
    let (cash, earlier) = {
        let points = POINTS.lock().unwrap_or_else(|e| e.into_inner());
        // The newest sample's total is the state now's, unless a money
        // request ended after it (the state may hold that request's
        // outcome, the sample not): then unknown. A change of the state with
        // no money (a load picked up) leaves the total as it was.
        let fresh = SAMPLE_ENDED.load(Ordering::Relaxed) == crate::shopmoney::ended();
        // Save callbacks run off the script thread. Only pair the
        // BuckMe record with the very same inventory observation.
        let latest = points.last().filter(|_| fresh);
        if let Some(p) = latest {
            lines.extend(p.lines.iter().filter(|l| l.starts_with("buckme ")).cloned());
        }
        let cash = latest.map(|p| p.cash);
        let mut earlier: Vec<(i64, u128, Vec<String>)> = Vec::new();
        for p in points.iter().rev() {
            let age = p.at.elapsed().as_millis();
            if age > KEEP_MS || earlier.len() >= KEEP {
                break;
            }
            if Some(p.cash) == cash || earlier.iter().any(|e| e.0 == p.cash) {
                continue;
            }
            // Editing a free drawing never moved the money. An earlier
            // cash match must not roll the drawing back with the purchase.
            let mut snapshot = p.lines.clone();
            draft::replace_plan(&mut snapshot, &lines);
            earlier.push((p.cash, age, snapshot));
        }
        (cash, earlier)
    };
    let path = file_of(seen);
    let tmp = path.with_extension("tmp");
    let done = write_for_commit(&STORE, seen, |from| {
        let text = compose(seen, from, &lines, cash, &earlier);
        std::fs::create_dir_all(&seen.mod_dir)
            .and_then(|()| std::fs::write(&tmp, text.as_bytes()))
            .and_then(|()| crate::shoprooms::lot::saved(&seen.mod_dir, &seen.name))
            .and_then(|()| std::fs::rename(&tmp, &path))
    });
    match done {
        Ok(()) => {
            WRITES.fetch_add(1, Ordering::AcqRel);
            tracing::info!(
                "mod state: the title saved {} v{}; state written to {} ({} lines, cash {cash:?}, {} earlier states {:?}): {}",
                seen.name,
                seen.version,
                path.display(),
                lines.len(),
                earlier.len(),
                earlier.iter().map(|e| (e.0, e.1)).collect::<Vec<_>>(),
                lines.join("; ")
            );
            crate::shoprooms::house::note_saved(&lines, &seen.name, seen.version);
        }
        Err(e) => {
            tracing::warn!("mod state: state for {} not written to {}: {e}", seen.name, path.display());
            WRITE_FAILED.store(true, Ordering::Release);
        }
    }
}

/// A state file, read.
#[derive(Debug, Default, PartialEq)]
struct Parsed {
    version: u32,
    /// The container version it was written with.
    written: Option<u64>,
    /// The state now and its cash total.
    lines: Vec<String>,
    cash: Option<i64>,
    /// The earlier states: (cash total, lines).
    earlier: Vec<(i64, Vec<String>)>,
}

fn parse(text: &str) -> Parsed {
    let mut p = Parsed::default();
    for line in text.lines() {
        let line = strip(line);
        let mut words = line.split_whitespace();
        match words.next() {
            Some("larp-mod-state") => p.version = words.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            Some("larp-business") => p.version = 1,
            Some("container") => p.written = words.nth(1).filter(|w| *w == "version").and_then(|_| words.next()).and_then(|v| v.parse().ok()),
            Some("cash") => p.cash = words.next().and_then(|v| v.parse().ok()),
            Some("from") => {}
            Some("alt") => {
                let w: Vec<&str> = words.collect();
                if let Some(c) = field::<i64>(&w, "cash") {
                    p.earlier.push((c, Vec::new()));
                }
            }
            Some(at) if at.starts_with('@') => {
                let k: usize = at[1..].parse().unwrap_or(0);
                if let Some(e) = k.checked_sub(1).and_then(|k| p.earlier.get_mut(k)) {
                    e.1.push(words.collect::<Vec<_>>().join(" "));
                }
            }
            Some(_) => p.lines.push(line.clone()),
            None => {}
        }
    }
    p
}

/// The lines a load takes from the file of a save, for tests of the owners, and
/// whether they were taken with just that much money. `now` is the state when
/// the title had saved and `total` its money if a sample has it, `earlier` the
/// samples before it with the newest first, `cash` the money in the title's save.
#[cfg(test)]
pub(crate) fn reread(now: &[String], total: Option<i64>, earlier: &[(i64, Vec<String>)], cash: i64) -> (Vec<String>, bool) {
    let seen = SaveSeen { name: "SARC0015".into(), version: 7, mod_dir: PathBuf::new() };
    let mut states: Vec<(i64, u128, Vec<String>)> = Vec::new();
    for (c, lines) in earlier {
        if states.len() < KEEP && Some(*c) != total && states.iter().all(|s| s.0 != *c) {
            states.push((*c, 0, lines.clone()));
        }
    }
    let p = parse(&compose(&seen, "-", now, total, &states));
    (choose(&p, Some(cash)).0, p.has(cash))
}

impl Parsed {
    /// Whether a state of the file was taken with this much money. `choose`
    /// takes that one.
    fn has(&self, cash: i64) -> bool {
        self.cash == Some(cash) || self.earlier.iter().any(|e| e.0 == cash)
    }
}

/// Which state of a file goes with a save whose inventory holds `cash`:
/// the state now when its total matches (or is unknown and nothing else
/// matches), else the newest earlier state with that total. Its lines and
/// a word for the log.
fn choose(p: &Parsed, cash: Option<i64>) -> (Vec<String>, String) {
    let Some(cash) = cash else { return (p.lines.clone(), "the state now (the save's cash not read)".into()) };
    if p.cash == Some(cash) {
        return (p.lines.clone(), format!("the state now (cash {cash} matches)"));
    }
    if let Some((k, e)) = p.earlier.iter().enumerate().find(|(_, e)| e.0 == cash) {
        return (e.1.clone(), format!("EARLIER STATE {} (cash {cash} matches it; the state now was at {:?}): the save was taken before the mod's last money action(s)", k + 1, p.cash));
    }
    if p.cash.is_none() && p.earlier.is_empty() {
        return (p.lines.clone(), format!("the state now (a version {} file: no cash recorded)", p.version));
    }
    (p.lines.clone(), format!("the state now, but NO recorded state has the save's cash {cash} (the state now: {:?}; earlier: {:?}): the player's own money moved too; check", p.cash, p.earlier.iter().map(|e| e.0).collect::<Vec<_>>()))
}

#[derive(Default, Debug)]
struct Slot {
    buckme: Option<crate::shopmoney::buckme::Snapshot>,
    lines: Vec<String>,
    lot: Option<String>,
    hangar: crate::shoprooms::hangar::Hangar,
    newer_local_state: bool,
    exact_current: bool,
    /// The lines were taken with just the money of the save.
    sampled: bool,
}

impl Slot {
    fn restore_draft(&mut self, seen: &SaveSeen) -> bool {
        // A regressed local counter can match an obsolete draft exactly.
        // Preserve the embedded drawing and keep the side file untouched.
        self.newer_local_state || draft::restore(seen, &mut self.lines)
    }
}

fn read_optional(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// Only an absent slot may fall back. A damaged or newer DLL file must
/// never be replaced with an older built-in copy on the next autosave.
fn read_slot(seen: &SaveSeen, cash: Option<i64>, imported: bool) -> Result<Option<Slot>, String> {
    let mut path = file_of(seen);
    let lot_path = seen.mod_dir.join(format!("lot-{}.txt", safe(&seen.name)));
    let text = match read_optional(&path)? {
        Some(text) => text,
        None => {
            path = legacy_file_of(seen);
            let Some(text) = read_optional(&path)? else {
                if lot_path.try_exists().map_err(|e| format!("cannot check {}: {e}", lot_path.display()))? {
                    return Err(format!("{} has no matching state file", lot_path.display()));
                }
                return Ok(None);
            };
            text
        }
    };
    let p = parse(&text);
    let container = text.lines().find_map(|line| line.strip_prefix("container ")?.split_whitespace().next());
    if !(1..=VERSION).contains(&p.version) || p.written.is_none() || container != Some(seen.name.as_str()) {
        return Err(format!("{} has an invalid header, unsupported version or different slot", path.display()));
    }
    if !imported && let Some(w) = p.written.filter(|w| *w < seen.version) {
        tracing::warn!("mod state: {} was written at v{w}, the save read is v{}; the older state is used", path.display(), seen.version);
    }
    // Recover only from a matching revision in this DLL slot. A stale
    // file, imported state or different sum cannot change the account.
    let (effective, buckme) = match cash {
        Some(c) if !imported && p.written == Some(seen.version) && p.cash != Some(c) => {
            p.cash.map(|v| (v, &p.lines)).into_iter()
                .chain(p.earlier.iter().map(|(v, lines)| (*v, lines)))
                .find_map(|(v, lines)| {
                    if v == c { return Some((cash, None)) }
                    crate::shopmoney::buckme::Snapshot::matched(lines, v, c).map(|b| (Some(v), Some(b)))
                }).unwrap_or((cash, None))
        }
        _ => (cash, None),
    };
    let (lines, why) = choose(&p, effective);
    let hangar = crate::shoprooms::hangar::Hangar::parse(&lines)
        .map_err(|why| format!("{}: {why}", path.display()))?;
    let lot = if tagged(&lines, "l").any(|w| w.first() == Some(&"lot")) {
        let data = read_optional(&lot_path)?.ok_or_else(|| format!("{} is missing its parking lot file", path.display()))?;
        let mut header = data.lines();
        if header.next() != Some("larp-lot 1")
            || header.next().and_then(|l| l.strip_prefix("container ")) != Some(seen.name.as_str())
            || !matches!(header.next(), Some("bays 50" | "bays 100"))
        {
            return Err(format!("{} has an invalid header or different slot", lot_path.display()));
        }
        Some(data)
    } else {
        None
    };
    tracing::info!("mod state: state of {} (read v{}) from {} (version {}): {why}; {} lines: {}", seen.name, seen.version, path.display(), p.version, lines.len(), lines.join("; "));
    // Imported built-in saves and DLL saves have independent counters.
    let newer_local_state = !imported && p.written.is_some_and(|v| v > seen.version);
    if newer_local_state {
        tracing::warn!("mod state: {} is newer than the v{} slot counter; preserving the embedded drawing", path.display(), seen.version);
    }
    let exact_current = !imported && p.written == Some(seen.version) && p.cash.is_some() && p.cash == effective;
    let sampled = effective.is_some_and(|c| p.has(c));
    Ok(Some(Slot { lines, lot, buckme, hangar, newer_local_state, exact_current, sampled }))
}

fn read_state(seen: &SaveSeen, cash: Option<i64>, built_in: Option<&Path>) -> Result<Slot, String> {
    if let Some(slot) = read_slot(seen, cash, false)? {
        if built_in.is_some() {
            tracing::info!("mod state: {} uses the existing DLL slot; built-in files are ignored", seen.name);
        }
        return Ok(slot);
    }
    if let Some(dir) = built_in {
        let source = SaveSeen { mod_dir: dir.to_owned(), ..seen.clone() };
        if let Some(slot) = read_slot(&source, cash, true)? {
            tracing::info!("mod state: {} read from built-in PandaMart; future saves go to {}", seen.name, seen.mod_dir.display());
            return Ok(slot);
        }
    }
    tracing::info!("mod state: {} has no state file; nothing owned", seen.name);
    Ok(Slot::default())
}

fn load_slot(seen: Option<&SaveSeen>, cash: Option<i64>) -> Result<Slot, String> {
    let Some(seen) = seen else { return Ok(Slot::default()) };
    // VODKA chooses LARP_DATA_DIR, portable data or the user's default.
    // This reads its path settings without creating a loader directory.
    let built_in = if crate::modaddr::in_dll() {
        Some(larp_core::Config::load().map_err(|e| e.to_string())?.data_dir.join("7952987A").join("larp-mod"))
    } else {
        None
    };
    read_state(seen, cash, built_in.as_deref())
}

/// Applies each owner and the matching BuckMe balance to a new world.
///
/// # Safety
/// On the script thread with the loaded inventory, as tick.
unsafe fn apply(seen: Option<SaveSeen>, image: usize, inventory: u32) {
    let ended = crate::shopmoney::ended();
    // SAFETY: the caller verified that the new inventory is ready.
    let all = unsafe { crate::shopmoney::stacks(image, inventory) };
    let cash = Some(crate::shopmoney::total(&all));
    let _write = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    READY.store(false, Ordering::Release);
    let pending = crate::shopmoney::buckme::compat::finish(seen.as_ref(), inventory, &all, ended);
    let loaded = load_slot(seen.as_ref(), cash);
    let mut valid = loaded.is_ok();
    let mut slot = loaded.unwrap_or_else(|why| {
        tracing::warn!("mod state: {why}; writes blocked until another slot is loaded");
        Slot::default()
    });
    let buckme = slot.buckme;
    if let Some(saved) = buckme {
        // SAFETY: validated slot, matching inventory snapshot, script thread.
        valid = unsafe { saved.restore(image, inventory, &all) };
        if valid {
            tracing::info!("mod state: restored the saved BuckMe balance after the game applied its limit");
        } else {
            tracing::warn!("mod state: could not verify BuckMe on load; writes blocked until another slot is loaded");
        }
    }
    let destination = if valid {
        seen.as_ref().map(|v| (v.mod_dir.clone(), v.name.clone()))
    } else {
        None
    };
    {
        let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
        s.current = seen.clone();
    }
    let protect_draft = valid && seen.as_ref().is_some_and(|v| slot.restore_draft(v));
    let Slot { lines, lot, hangar, exact_current, sampled, .. } = slot;
    crate::business::restore(&lines);
    crate::shopempire::restore(&lines);
    crate::shopstash::restore(&lines);
    crate::shopentry::restore_deed(&lines);
    // Replace all homes before the room fixtures are rebuilt. Older slots
    // have no layout records and start with the original furnishings.
    crate::shoplayout::restore(if valid { &lines } else { &[] });
    crate::shoprooms::architect::restore(if valid { &lines } else { &[] }, protect_draft);
    // The game may have cut the BuckMe balance that came back above.
    // SAFETY: as the first look at this inventory.
    let held = if buckme.is_some() { unsafe { crate::shopmoney::stacks(image, inventory) } } else { all.clone() };
    crate::shoprooms::house::restore(if valid { &lines } else { &[] }, crate::shopmoney::total(&held), sampled);
    crate::shoprooms::fixture_restore(&lines);
    crate::shoppets::restore(&lines);
    crate::shoprooms::yacht::restore(&lines);
    crate::shoprooms::cruise::restore(&lines);
    crate::shoprooms::guards::restore(&lines);
    crate::shop::med::restore(if valid { &lines } else { &[] });
    crate::shopconcierge::restore(if valid { &lines } else { &[] });
    crate::business::upgrades::restore(&lines);
    crate::shoprooms::fitness::restore(&lines);
    crate::shoprooms::lot::restore(&lines, destination, lot.as_deref());
    crate::shoprooms::hangar::restore(hangar);
    // (A load ends the police's look-away: it is not saved.)
    crate::shoprooms::bribes::reset();
    crate::shophome::reset_lie();
    // What the owners hold now, as they would write it (a check against the
    // lines taken: the same but for comments and line order).
    // Compare sets of owner records. The account sample is kept separately.
    // ("s amount 0", written by builds before 4756bef, is what no stash line
    // restores: left out on both sides.)
    let tags = ["b ", "e ", "s ", "h ", "f ", "layout ", "furniture ", "pm_architect ", "pm_house ", "pets ", "g ", "pandamed ", "u ", "y ", "c ", "circle ", "t ", "l ", "a "];
    let read: Vec<String> = lines.iter()
        .filter(|l| tags.iter().any(|t| l.starts_with(t)))
        .map(|l| strip(l)).filter(|l| l != "s amount 0").collect();
    let held: Vec<String> = owners_lines().iter().map(|l| strip(l)).collect();
    let same = read.iter().collect::<std::collections::BTreeSet<_>>() == held.iter().collect::<std::collections::BTreeSet<_>>();
    tracing::info!("mod state: applied; the owners hold {} lines, {} the lines taken: {}", held.len(), if same { "the same as" } else { "NOT the same as" }, held.join("; "));
    POINTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    SAMPLE_NEXT.store(0, Ordering::Relaxed);
    // A title save can arrive immediately after READY. Seed the first
    // balance sample here while the save callback is still excluded.
    let mut verified = false;
    if valid && crate::shopmoney::idle() && ended == crate::shopmoney::ended() {
        // SAFETY: still on the script thread with the same checked inventory.
        let after = unsafe { crate::shopmoney::stacks(image, inventory) };
        if crate::shopmoney::buckme::compat::matches_restore(&all, buckme, &after) {
            unsafe { sample(image, inventory, &after) };
            SAMPLE_ENDED.store(ended, Ordering::Relaxed);
            verified = ended == crate::shopmoney::ended() && crate::shopmoney::idle();
        }
    }
    GENERATION.fetch_add(1, Ordering::AcqRel);
    READY.store(valid, Ordering::Release);
    // This is an observed title commit, never a new save request. Do not
    // replace a stale, imported, alternate or unverified account record.
    if valid && !matches!(pending, Ok(None)) {
        let points = POINTS.lock().unwrap_or_else(|e| e.into_inner());
        let same_bank = points.last().is_some_and(|p|
            tagged(&lines, "buckme").eq(tagged(&p.lines, "buckme")));
        drop(points);
        if let Ok(Some(committed)) = pending
            && verified && same && same_bank && exact_current && !protect_draft
        {
            write_ready(&committed);
        } else {
            tracing::warn!("mod state: startup save could not be paired with the loaded balance; leaving previous state intact");
            larp_hle::settings::shop::status("BuckMe was still loading when the game saved. Save again to keep your balance.");
        }
    }
    if !valid {
        larp_hle::settings::shop::status("PandaMart could not read this save. Check the save files before reloading.");
    }
}

/// The number of loads applied so far.
/// State files written so far (one per story save the title commits).
static WRITES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn writes() -> u64 {
    WRITES.load(Ordering::Acquire)
}

pub(crate) fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// On the hook's calls: the first time in the world, the state of the save
/// read whole (or none); a save read whole later counts as a load once the
/// player's ped is another (the world made anew); a read with the same ped
/// (the title checking a slot) is left alone after a minute. While ready:
/// the state sampled with its cash total (after each money request that
/// ended, and once a second) when no request is out.
///
/// # Safety
/// On the hook's script thread inside a native call (as `shop::call`).
pub(crate) unsafe fn tick(image: usize, handler: usize, now: u64) {
    if now < NEXT_MS.load(Ordering::Relaxed) || image == 0 || handler == 0 {
        return;
    }
    NEXT_MS.store(now + 100, Ordering::Relaxed);
    if WRITE_FAILED.swap(false, Ordering::AcqRel) {
        larp_hle::settings::shop::status("PandaMart could not save your purchases. Check the save folder and disk space.");
    }
    // SAFETY: by contract, throughout.
    let me = unsafe { crate::shop::call(handler, &[]) };
    let me = [me[0], me[1]];
    if me == [0, 0] {
        return;
    }
    // SAFETY: by contract.
    let inventory = unsafe { crate::shop::call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]]) }[0] as u32;
    // SAFETY: by contract.
    if !unsafe { crate::shopmoney::inventory_ready(image, inventory) } {
        return;
    }
    let (loads, seen) = xgamesave::last_load();
    if generation() == 0 && !ready() && crate::shopmoney::buckme::compat::waiting(loads, inventory, now, || {
        // SAFETY: we just checked the inventory on the script thread.
        unsafe { crate::shopmoney::stacks(image, inventory) }
    }) { return; }
    let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let first = !READY.load(Ordering::Acquire) && s.noticed.is_none() && GENERATION.load(Ordering::Acquire) == 0;
    if first {
        s.loads = loads;
        s.ped = me;
        drop(s);
        // SAFETY: by contract.
        unsafe { apply(seen, image, inventory) };
        return;
    }
    if loads != s.loads {
        let since = *s.noticed.get_or_insert_with(|| {
            tracing::info!("mod state: a save was read whole ({:?}) while in the world; waiting for the world to be made anew", seen.as_ref().map(|v| (&v.name, v.version)));
            Instant::now()
        });
        if me != s.ped {
            // A new world: nothing is acted on until its state is read.
            READY.store(false, Ordering::Release);
            if since.elapsed().as_secs() < 5 {
                return;
            }
            s.loads = loads;
            s.ped = me;
            s.noticed = None;
            drop(s);
            // SAFETY: by contract.
            unsafe { apply(seen, image, inventory) };
            return;
        } else if since.elapsed().as_secs() >= 60 {
            tracing::info!("mod state: the read of {:?} was no load (same player ped a minute on); state kept", seen.as_ref().map(|v| &v.name));
            s.loads = loads;
            s.noticed = None;
        }
    }
    s.ped = me;
    let stable = s.noticed.is_none();
    drop(s);
    if stable && ready() {
        draft::flush(now);
    }
    // A vault transfer owns the money slot until its single bank request
    // settles. Never require another hold or the player to stay in the room.
    if stable && ready() && crate::shopmoney::vault::busy() {
        let Ok(_write) = WRITE.try_lock() else { return };
        // SAFETY: the current idle world and inventory were verified above.
        unsafe {
            if let Some(text) = crate::shopempire::island_settle(image, inventory, now) {
                sample(image, inventory, &crate::shopmoney::stacks(image, inventory));
                crate::shoprooms::islandcollect::notice(text, now);
            }
        }
        return;
    }
    // Resolve physical safe interactions against the same idle cash sample
    // and save guard used for daily business deposits.
    let collect = crate::shopisland::listed()
        && unsafe { crate::shoprooms::islandcollect::prompt(image, me, stable, now) };
    // A sample of (cash, state) when they agree: no request out.
    let ended = crate::shopmoney::ended();
    if READY.load(Ordering::Acquire) && (collect || now >= SAMPLE_NEXT.load(Ordering::Relaxed) || ended != SAMPLE_ENDED.load(Ordering::Relaxed)) && crate::shopmoney::idle() {
        // A native save may have captured the cash just before a deposit.
        // Keep both observations until its callback can choose by cash.
        // Never wait on the saving thread from a game native.
        let Ok(_write) = WRITE.try_lock() else { return };
        SAMPLE_NEXT.store(now + 1000, Ordering::Relaxed);
        SAMPLE_ENDED.store(ended, Ordering::Relaxed);
        // SAFETY: the same idle inventory and script thread throughout.
        unsafe {
            let all = crate::shopmoney::stacks(image, inventory);
            sample(image, inventory, &all);
            if stable && crate::shopempire::island_credit_outstanding() {
                if let Some(text) = crate::shopempire::island_settle(image, inventory, now) {
                    sample(image, inventory, &crate::shopmoney::stacks(image, inventory));
                    crate::shoprooms::islandcollect::notice(text, now);
                } else if collect {
                    crate::shoprooms::islandcollect::notice(crate::shopmoney::vault::HELD.into(), now);
                }
            } else if stable && collect {
                if let Some(after) = crate::shoprooms::islandcollect::deposit(image, inventory, &all, now) {
                    sample(image, inventory, &after);
                }
            } else if stable && let Some(after) = crate::business::deposit_due(image, inventory, &all, now) {
                sample(image, inventory, &after);
            }
        }
    }
}

/// # Safety
/// On the script thread, with the save guard and an idle cash sample.
unsafe fn sample(image: usize, inventory: u32, all: &[crate::shop::Item]) {
    let cash = crate::shopmoney::total(all);
    let mut lines = owners_lines();
    // SAFETY: by contract.
    lines.extend(unsafe { crate::shopmoney::buckme::sample(image, inventory, all) });
    let mut points = POINTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = points.last_mut().filter(|p| p.cash == cash && p.lines == lines) {
        p.at = Instant::now();
        return;
    }
    points.push(Point { at: Instant::now(), cash, lines });
    points.retain(|p| p.at.elapsed().as_millis() <= KEEP_MS * 2);
    let n = points.len();
    if n > KEEP * 2 {
        points.drain(..n - KEEP * 2);
    }
}

/// The words after `tag` of each line of `lines` that starts with it.
pub(crate) fn tagged<'a>(lines: &'a [String], tag: &str) -> impl Iterator<Item = Vec<&'a str>> + 'a {
    let tag = tag.to_owned();
    lines.iter().filter_map(move |l| {
        let mut w = l.split_whitespace();
        (w.next() == Some(tag.as_str())).then(|| w.collect())
    })
}

/// The value after `name` in `words` (name value pairs), parsed.
pub(crate) fn field<T: std::str::FromStr>(words: &[&str], name: &str) -> Option<T> {
    words.windows(2).find(|p| p[0] == name).and_then(|p| p[1].parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn with_slots(test: impl FnOnce(&SaveSeen, &SaveSeen)) {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("pandamart-slots-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let dll = SaveSeen { name: "SARC0015".into(), version: 1, mod_dir: root.join("phonemod-saves") };
        let built_in = SaveSeen { version: 97, mod_dir: root.join("7952987A").join("larp-mod"), ..dll.clone() };
        std::fs::create_dir(&dll.mod_dir).unwrap();
        std::fs::create_dir_all(&built_in.mod_dir).unwrap();
        test(&dll, &built_in);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_mod_write_keeps_the_title_save_as_destination_and_revision() {
        with_slots(|a, _| {
            let store = Mutex::new(Store { loads: 1, noticed: None, ped: [0; 2], current: Some(a.clone()) });
            let b = SaveSeen { name: "SARC0016".into(), version: 3, ..a.clone() };
            let next = SaveSeen { version: 4, ..b.clone() };
            for (seen, expected_from) in [(&b, "SARC0015 version 1"), (&next, "SARC0016 version 3")] {
                let result = write_for_commit(&store, seen, |from| {
                    assert_eq!(from, expected_from);
                    assert!(store.try_lock().is_ok());
                    Err(std::io::ErrorKind::PermissionDenied.into())
                });
                assert!(result.is_err());
                let active = store.lock().unwrap().current.clone().unwrap();
                assert_eq!(active.name, seen.name);
                assert_eq!(active.version, seen.version);
                assert_eq!(active.mod_dir, seen.mod_dir);
            }
        });
    }

    #[test]
    fn older_counter_cannot_overlay_a_newer_local_drawing() {
        with_slots(|dll, built_in| {
            let embedded = vec![
                "pm_architect 1 draft 0 1".to_owned(),
                "pm_architect 1 floor 0 0 -14 0 14 18 double 0 0 limestone right attached front 3 11 9 flat 0".to_owned(),
            ];
            let mut older = embedded.clone();
            older[1] = older[1].replace("double", "pivot");
            let side = dll.mod_dir.join("architect-SARC0015.txt");
            let draft = format!("architect-draft 1 SARC0015 1 2\n{}\n", older.join("\n"));
            std::fs::write(&side, &draft).unwrap();
            // A high built-in revision has no bearing on this DLL's v1 draft.
            std::fs::write(file_of(built_in), compose(built_in, "-", &embedded, None, &[])).unwrap();
            let mut imported = read_state(dll, None, Some(&built_in.mod_dir)).unwrap();
            assert!(!imported.restore_draft(dll));
            assert_eq!(imported.lines, older);

            let newer = SaveSeen { version: 2, ..dll.clone() };
            std::fs::write(file_of(&newer), compose(&newer, "-", &embedded, None, &[])).unwrap();
            let mut local = read_state(dll, None, Some(&built_in.mod_dir)).unwrap();
            assert!(local.restore_draft(dll));
            assert_eq!(local.lines, embedded);
            assert_eq!(std::fs::read_to_string(side).unwrap(), draft);
        });
    }

    #[test]
    fn pandamed_only_follows_the_paid_cash_snapshot() {
        let slot = SaveSeen { name: "SARC0015".into(), version: 64, mod_dir: PathBuf::new() };
        let before = vec!["s main 504d4801".into(), "h 504d4801".into()];
        let mut after = before.clone();
        after.push("pandamed platinum".into());
        let parsed = parse(&compose(&slot, "-", &after, Some(100), &[(500_100, 1000, before)]));
        assert!(crate::shop::med::has_policy(&choose(&parsed, Some(100)).0));
        assert!(!crate::shop::med::has_policy(&choose(&parsed, Some(500_100)).0));
        assert!(!crate::shop::med::has_policy(&parse("larp-mod-state 3\ncash 100\n").lines));
    }

    #[test]
    fn furniture_follows_the_cash_snapshot_and_does_not_leak_into_older_slots() {
        with_slots(|dll, built_in| {
            let before = vec!["layout 504d4805 00000000 -7444 670 2.67 90 1".into()];
            let mut after = before.clone();
            after.push("furniture 504d4805 a0000001".into());
            after.push("layout 504d4805 a0000001 -7440 669 2.67 45 0".into());
            let text = compose(dll, "-", &after, Some(100), &[(200, 1000, before.clone())]);
            std::fs::write(file_of(dll), text).unwrap();
            assert_eq!(read_state(dll, Some(100), None).unwrap().lines, after);
            assert_eq!(read_state(dll, Some(200), None).unwrap().lines, before);
            let other = SaveSeen { name: "SARC0000".into(), ..dll.clone() };
            assert!(read_state(&other, Some(100), None).unwrap().lines.is_empty());
            let old = SaveSeen { mod_dir: built_in.mod_dir.clone(), ..other.clone() };
            std::fs::write(file_of(&old), compose(&old, "-", &["h 504d4805".into()], Some(100), &[])).unwrap();
            let legacy = read_state(&other, Some(100), Some(&built_in.mod_dir)).unwrap();
            assert_eq!(legacy.lines, ["h 504d4805"]);
        });
    }

    #[test]
    fn hangar_follows_the_selected_cash_snapshot_and_slot() {
        use crate::shoprooms::hangar::Hangar;
        with_slots(|dll, _| {
            let now = vec!["a fac10001 1 cb7d618d".to_string()];
            let before = vec!["a fac10001 0".to_string()];
            let text = compose(dll, "-", &now, Some(100), &[(200, 1000, before.clone()), (300, 2000, vec![])]);
            std::fs::write(file_of(dll), text).unwrap();
            let load = |cash| read_state(dll, Some(cash), None).unwrap().hangar;
            assert_eq!(load(100), Hangar::parse(&now).unwrap());
            assert_eq!(load(200), Hangar::parse(&before).unwrap());
            assert_eq!(load(300), Hangar::default());
            let other = SaveSeen { name: "SARC0000".into(), ..dll.clone() };
            assert_eq!(read_state(&other, Some(100), None).unwrap().hangar, Hangar::default());
            let broken = compose(dll, "-", &["a fac10001 2 cb7d618d".into()], Some(100), &[]);
            std::fs::write(file_of(dll), broken).unwrap();
            assert!(read_state(dll, Some(100), None).is_err());
        });
    }

    #[test]
    fn buckme_restore_is_bound_to_slot_version_and_matching_total() {
        with_slots(|dll, _| {
            let lines = vec!["buckme 3000000 80000000000000000000000500000001 80000000000000000000000500000002".into()];
            std::fs::write(file_of(dll), compose(dll, "-", &lines, Some(3_001_000), &[])).unwrap();
            assert!(read_state(dll, Some(401_000), None).unwrap().buckme.is_some());
            assert!(read_state(dll, Some(401_001), None).unwrap().buckme.is_none());
            assert!(read_state(dll, Some(3_001_000), None).unwrap().buckme.is_none());
            let newer = SaveSeen { version: 2, ..dll.clone() };
            assert!(read_state(&newer, Some(401_000), None).unwrap().buckme.is_none());
        });
    }

    #[test]
    fn dll_carries_over_one_slot_without_writing_to_either_folder() {
        with_slots(|dll, built_in| {
            let original = compose(built_in, "-", &["s amount 700".into(), "l lot 50".into()], Some(300), &[(1000, 500, vec![])]);
            let cars = "larp-lot 1\ncontainer SARC0015\nbays 50\nlot-rt bay1 model 000000000000001a\n";
            let lot = built_in.mod_dir.join("lot-SARC0015.txt");
            std::fs::write(file_of(built_in), &original).unwrap();
            std::fs::write(&lot, cars).unwrap();
            let load = |save, cash| read_state(save, Some(cash), Some(&built_in.mod_dir)).unwrap();
            let slot = load(dll, 300);
            assert_eq!(slot.lines, ["s amount 700", "l lot 50"]);
            assert_eq!(slot.lot.as_deref(), Some(cars));
            let before_purchase = load(dll, 1000);
            assert!(before_purchase.lines.is_empty() && before_purchase.lot.is_none());
            let other = SaveSeen { name: "SARC0000".into(), ..dll.clone() };
            assert!(load(&other, 300).lines.is_empty());
            assert_eq!(std::fs::read_dir(&dll.mod_dir).unwrap().count(), 0);
            assert_eq!(std::fs::read_to_string(file_of(built_in)).unwrap(), original);
            assert_eq!(std::fs::read_to_string(lot).unwrap(), cars);
        });
    }

    #[test]
    fn dll_wins_even_at_lower_version_and_never_mixes_lots() {
        with_slots(|dll, built_in| {
            let original = compose(built_in, "-", &["s amount 700".into(), "l lot 50".into()], Some(300), &[]);
            std::fs::write(file_of(built_in), original).unwrap();
            std::fs::write(built_in.mod_dir.join("lot-SARC0015.txt"), "larp-lot 1\ncontainer SARC0015\nbays 50\n").unwrap();
            let load = || read_state(dll, Some(300), Some(&built_in.mod_dir));
            std::fs::write(legacy_file_of(dll), "larp-business 1\ncontainer SARC0015 version 1\nb 4d4a6161 1 15\n").unwrap();
            assert_eq!(load().unwrap().lines, ["b 4d4a6161 1 15"]);
            std::fs::write(file_of(dll), compose(dll, "-", &["s amount 40".into()], Some(300), &[])).unwrap();
            let slot = load().unwrap();
            assert_eq!(slot.lines, ["s amount 40"]);
            assert!(slot.lot.is_none());
            std::fs::write(file_of(dll), compose(dll, "-", &["l lot 50".into()], Some(300), &[])).unwrap();
            assert!(load().is_err());
            std::fs::write(dll.mod_dir.join("lot-SARC0015.txt"), "larp-lot 1\ncontainer SARC0000\nbays 50\n").unwrap();
            assert!(load().is_err());
        });
    }

    #[test]
    fn unreadable_or_mismatched_dll_files_block_fallback() {
        with_slots(|dll, built_in| {
            std::fs::write(file_of(built_in), compose(built_in, "-", &["s amount 700".into()], Some(300), &[])).unwrap();
            let load = || read_state(dll, Some(300), Some(&built_in.mod_dir));
            std::fs::write(dll.mod_dir.join("lot-SARC0015.txt"), "larp-lot 1\ncontainer SARC0015\nbays 50\n").unwrap();
            assert!(load().is_err());
            for text in ["", "larp-mod-state 3\n", "larp-mod-state 4\ncontainer SARC0015 version 1\n", "larp-mod-state 3\ncontainer SARC0000 version 1\n"] {
                std::fs::write(file_of(dll), text).unwrap();
                assert!(load().is_err());
                assert_eq!(std::fs::read_to_string(file_of(dll)).unwrap(), text);
            }
            std::fs::write(file_of(dll), [0xff]).unwrap();
            assert!(load().is_err());
        });
    }

    #[test]
    fn parses_every_version_and_ignores_unknown_lines() {
        let v1 = "larp-business 1\ncontainer SARC0015 version 28\nfrom SARC0015\nb 4d4a6161 1 1567370531 # Bump & Grind Coffee\n";
        let p = parse(v1);
        assert_eq!((p.version, p.written, p.cash), (1, Some(28), None));
        assert_eq!(p.lines, vec!["b 4d4a6161 1 1567370531".to_owned()]);
        let v2 = "larp-mod-state 2\ncontainer SARC0015 version 30\nfrom SARC0015 version 28\nb 4d4a6161 1 15\ne op 1 owned 1 stock 4 future 9\nz something new\n";
        let p = parse(v2);
        assert_eq!((p.version, p.written), (2, Some(30)));
        let e: Vec<Vec<&str>> = tagged(&p.lines, "e").collect();
        assert_eq!(e.len(), 1);
        assert_eq!(field::<u32>(&e[0], "stock"), Some(4));
        assert_eq!(field::<u32>(&e[0], "missing"), None);
        assert_eq!(tagged(&p.lines, "b").count(), 1);
    }

    #[test]
    fn the_saves_cash_picks_the_state() {
        let seen = SaveSeen { name: "SARC0015".into(), version: 31, mod_dir: PathBuf::from(".") };
        // Now: two businesses at cash 940,000; a minute ago one at 1,000,000.
        let now = vec!["b 4d4a6161 1 15 # Bump".to_owned(), "b ea17bc53 1 20 # RON".to_owned()];
        let before = vec!["b 4d4a6161 1 15 # Bump".to_owned()];
        let text = compose(&seen, "SARC0015 version 30", &now, Some(940_000), &[(1_000_000, 1800, before.clone())]);
        let p = parse(&text);
        assert_eq!((p.version, p.cash, p.earlier.len()), (3, Some(940_000), 1));
        // The save has the purchase's money taken: the state now.
        assert_eq!(choose(&p, Some(940_000)).0.len(), 2);
        // The save was taken before it: the state before it.
        assert_eq!(choose(&p, Some(1_000_000)).0, vec!["b 4d4a6161 1 15".to_owned()]);
        // Neither: the state now, with a warning.
        let (l, why) = choose(&p, Some(5));
        assert_eq!(l.len(), 2);
        assert!(why.contains("NO recorded state"));
        // Owners never see the earlier states' lines.
        assert_eq!(tagged(&p.lines, "b").count(), 2);
    }
}
