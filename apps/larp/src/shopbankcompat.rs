//! A player reported BuckMe rollbacks with ViseHustling's bank caps.
//! A matching filename is a compatibility hint only. Never edit that file,
//! trust it to authorize a credit, or assume that a plugin is active.
use super::Item;
use larp_hle::modules::xgamesave::SaveSeen;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const FILE: &str = "drug_bank_caps.txt";
static PRESENT: AtomicBool = AtomicBool::new(false);

fn find(dir: &Path, data: &Path) -> Option<PathBuf> {
    // Only known loader locations, never a recursive game or saves scan.
    let mut roots = vec![dir.to_owned()];
    if data != dir {
        roots.push(data.to_owned());
    }
    // The proxy build may live in the game root alongside scripts.
    let game = if dir
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("mods") || s.eq_ignore_ascii_case("plugins"))
    {
        dir.parent().unwrap_or(dir)
    } else {
        dir
    };
    for sub in ["", "scripts", "plugins", "mods", "vise", "vise/scripts"] {
        let root = game.join(sub);
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    for root in roots {
        for sub in ["", "ViseHustling", "ViseHustling/data"] {
            let file = root.join(sub).join(FILE);
            if file.is_file() {
                return Some(file);
            }
        }
    }
    None
}

pub(crate) fn detect(dir: &Path, data: &Path) {
    if let Some(file) = find(dir, data) {
        PRESENT.store(true, Ordering::Release);
        tracing::warn!(
            "BuckMe: found {}. Another mod may manage the account limit. Waiting for startup writes before restoring. If balances revert, close the game and rename drug_bank_caps.txt to drug_bank_caps.txt.bak. PandaMart leaves it untouched.",
            file.display()
        );
    }
}

static STARTUP: Mutex<Option<Startup>> = Mutex::new(None);

#[derive(Default)]
struct Startup {
    source: Option<(u64, u32)>,
    started: u64,
    last_change: u64,
    cash: Vec<Item>,
    // One observed commit during the compatibility delay. Never write a
    // guessed revision or transfer the receipt between slots or worlds.
    commit: Option<(SaveSeen, u64)>,
    uncertain: bool,
}

impl Startup {
    fn waiting(&mut self, source: (u64, u32), now: u64, cash: Vec<Item>) -> bool {
        if self.source != Some(source) || now < self.last_change {
            self.uncertain |= self.commit.is_some();
            self.source = Some(source);
            self.started = now;
            self.last_change = now;
        } else if !super::super::exact_cash(std::mem::take(&mut self.cash), &cash) {
            self.uncertain |= self.commit.is_some();
            // A transfer between the wallet and BuckMe can leave the phone
            // total unchanged. A settling check needs the individual stacks.
            self.last_change = now;
        }
        self.cash = cash;
        // Never sleep on the script thread. A continually changing inventory
        // still goes through the ordinary exact-match checks after 4 seconds.
        now - self.started < 4000 && (now - self.started < 1500 || now - self.last_change < 500)
    }

    fn record(&mut self, seen: &SaveSeen, ended: u64, idle: bool) {
        self.uncertain |= !idle || self.commit.is_some() || self.cash.is_empty();
        self.commit = Some((seen.clone(), ended));
    }

    fn reconcile(
        self,
        loaded: Option<&SaveSeen>,
        source: (u64, u32),
        before: &[Item],
        ended: u64,
    ) -> Result<Option<SaveSeen>, ()> {
        let Some((saved, at_commit)) = self.commit else {
            return Ok(None);
        };
        let loaded = loaded.ok_or(())?;
        if self.uncertain
            || self.source != Some(source)
            || at_commit != ended
            || saved.name != loaded.name
            || saved.mod_dir != loaded.mod_dir
            || loaded.version.checked_add(1) != Some(saved.version)
            || !super::super::exact_cash(self.cash, before)
        {
            return Err(());
        }
        Ok(Some(saved))
    }
}

// The title invokes this on its saving thread while modsave holds WRITE.
// No game reads or writes here. The next script tick does the validation.
pub(crate) fn record(seen: &SaveSeen) -> bool {
    let mut guard = STARTUP.lock().unwrap_or_else(|e| e.into_inner());
    let Some(s) = guard.as_mut() else {
        return false;
    };
    s.record(seen, super::super::ended(), super::super::idle());
    true
}

pub(crate) fn finish(
    loaded: Option<&SaveSeen>,
    inventory: u32,
    before: &[Item],
    ended: u64,
) -> Result<Option<SaveSeen>, ()> {
    let startup = STARTUP.lock().unwrap_or_else(|e| e.into_inner()).take();
    let Some(s) = startup else { return Ok(None) };
    let (loads, _) = larp_hle::modules::xgamesave::last_load();
    s.reconcile(loaded, (loads, inventory), before, ended)
}

pub(crate) fn matches_restore(
    before: &[Item],
    restored: Option<super::Snapshot>,
    after: &[Item],
) -> bool {
    match restored {
        Some(bank) => bank
            .expected(before)
            .is_some_and(|(_, items)| super::super::exact_cash(items, after)),
        None => super::super::exact_cash(before.to_vec(), after),
    }
}

/// Only on the initial world load. Later world changes already wait five
/// seconds. Nothing is re-applied on subsequent frames or after a purchase.
pub(crate) fn waiting(
    loads: u64,
    inventory: u32,
    now: u64,
    sample: impl FnOnce() -> Vec<Item>,
) -> bool {
    if !PRESENT.load(Ordering::Acquire) {
        return false;
    }
    let cash = sample();
    let mut guard = STARTUP.lock().unwrap_or_else(|e| e.into_inner());
    let startup = guard.get_or_insert_with(Startup::default);
    if startup.waiting((loads, inventory), now, cash) {
        return true;
    }
    tracing::info!(
        "BuckMe: checking settled startup inventory after {} ms",
        now - startup.started
    );
    drop(guard);
    larp_hle::settings::shop::status(
        "BuckMe limits may conflict. If balances roll back, close the game and rename drug_bank_caps.txt to drug_bank_caps.txt.bak.",
    );
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_live_filename_triggers_and_its_bytes_are_never_changed() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("pm-bank-{}-{stamp}", std::process::id()));
        let dir = root.join("mods");
        let script = root.join("scripts/ViseHustling");
        std::fs::create_dir_all(&script).unwrap();
        let data = root.join("data");
        let file = script.join(FILE);
        std::fs::write(script.join("drug_bank_caps.txt.bak"), "backup").unwrap();
        std::fs::write(script.join("other_drug_bank_caps.txt"), "other").unwrap();
        assert_eq!(find(&dir, &data), None);
        assert_eq!(find(&root, &data), None);
        std::fs::write(&file, b"unknown format").unwrap();
        assert_eq!(find(&dir, &data), Some(file.clone()));
        assert_eq!(find(&root, &data), Some(file.clone()));
        assert_eq!(std::fs::read(&file).unwrap(), b"unknown format");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_an_observed_same_slot_commit_with_unchanged_cash_can_be_finished() {
        let loaded = SaveSeen {
            name: "SARC0015".into(),
            version: 4,
            mod_dir: "qa".into(),
        };
        let next = SaveSeen {
            version: 5,
            ..loaded.clone()
        };
        let item = Item {
            id: super::super::CASH,
            guid: [1; 4],
            parent: [2; 4],
            slot: 1,
            count: 400_000,
        };
        let cash = [item];
        let source = (4, 9);
        let start = || {
            let mut s = Startup::default();
            assert!(s.waiting(source, 50, cash.to_vec()));
            s
        };
        let commit = |target: &SaveSeen| {
            let mut s = start();
            s.record(target, 8, true);
            s
        };
        let finish = |s: Startup| s.reconcile(Some(&loaded), source, &cash, 8);
        assert!(finish(start()).unwrap().is_none());
        assert_eq!(finish(commit(&next)).unwrap().unwrap().version, 5);
        assert!(
            finish(commit(&SaveSeen {
                name: "SARC0014".into(),
                ..next.clone()
            }))
            .is_err()
        );
        assert!(
            finish(commit(&SaveSeen {
                mod_dir: "other".into(),
                ..next.clone()
            }))
            .is_err()
        );
        assert!(
            finish(commit(&SaveSeen {
                version: 6,
                ..next.clone()
            }))
            .is_err()
        );
        assert!(
            commit(&next)
                .reconcile(Some(&loaded), (5, 9), &cash, 8)
                .is_err()
        );
        assert!(
            commit(&next)
                .reconcile(Some(&loaded), (4, 8), &cash, 8)
                .is_err()
        );
        assert!(
            commit(&next)
                .reconcile(Some(&loaded), source, &cash, 9)
                .is_err()
        );
        let mut twice = commit(&next);
        twice.record(&next, 8, true);
        assert!(finish(twice).is_err());
        let mut busy = start();
        busy.record(&next, 8, false);
        assert!(finish(busy).is_err());
        let mut changed = commit(&next);
        changed.waiting(source, 80, vec![Item { slot: 2, ..item }]);
        changed.waiting(source, 100, cash.to_vec());
        assert!(finish(changed).is_err());
    }

    #[test]
    fn immediate_save_accepts_only_the_single_verified_account_correction() {
        let bank = super::super::Snapshot {
            account: [1; 4],
            stack: [2; 4],
            balance: 90_004_051,
        };
        let item = Item {
            id: super::super::CASH,
            guid: bank.stack,
            parent: bank.account,
            slot: 1,
            count: 400_000,
        };
        let wallet = Item {
            guid: [4; 4],
            parent: [5; 4],
            count: 14_000,
            ..item
        };
        let before = [item, wallet];
        let restored = Item {
            count: bank.balance,
            ..item
        };
        assert!(matches_restore(&before, None, &[wallet, item]));
        assert!(matches_restore(&before, Some(bank), &[wallet, restored]));
        assert!(!matches_restore(&before, Some(bank), &before));
        assert!(!matches_restore(&before, None, &[wallet, restored]));
        assert!(!matches_restore(
            &before,
            Some(bank),
            &[
                Item {
                    count: 14_001,
                    ..wallet
                },
                restored
            ]
        ));
    }

    #[test]
    fn second_writer_can_finish_before_the_one_restore_attempt() {
        let mut timer = Startup::default();
        let slot = (1, 55);
        let sample = |amount| {
            let bank = Item {
                id: super::super::CASH,
                parent: [1; 4],
                guid: [2; 4],
                count: amount,
                slot: 1,
            };
            vec![
                bank,
                Item {
                    parent: [3; 4],
                    guid: [4; 4],
                    count: 3_001_000 - amount,
                    ..bank
                },
            ]
        };
        assert!(timer.waiting(slot, 100, sample(400_000)));
        assert!(timer.waiting(slot, 1499, sample(3_000_000)));
        assert!(timer.waiting(slot, 1600, sample(3_000_000)));
        assert!(!timer.waiting(slot, 1999, sample(3_000_000)));
        assert!(timer.waiting((2, 55), 2000, sample(400_000)));
        assert!(timer.waiting((2, 56), 3500, sample(400_000)));
        assert!(!timer.waiting((2, 56), 7500, sample(402_000)));
    }
}
