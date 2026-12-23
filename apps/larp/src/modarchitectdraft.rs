//! The design office never charges an account or requests a title save.
//! Remember accepted drawings between title saves without advancing any
//! purchase, inventory, or parking-lot snapshot.
use super::{STORE, WRITE, generation, ready};
use crate::shoprooms::architect;
use larp_hle::modules::xgamesave::SaveSeen;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;

// The outer header still binds the drawing to one slot and revision.
// Reserve 4 KiB plus CRLF for it and each versioned design record.
const MAX_HEADER: usize = 4096;
const MAX_BYTES: usize = (architect::MAX_DRAFT_RECORDS + 1) * (MAX_HEADER + 2);

fn is_plan(line: &str) -> bool {
    line.split_ascii_whitespace().next() == Some("pm_architect")
}

pub(super) fn replace_plan(lines: &mut Vec<String>, source: &[String]) {
    lines.retain(|l| !is_plan(l));
    lines.extend(source.iter().filter(|l| is_plan(l)).cloned());
}

fn file(seen: &SaveSeen) -> Option<PathBuf> {
    // Do not map different names to a single sanitized path or write
    // relative to the game's working directory when the provider is absent.
    let suffix = seen.name.strip_prefix("SARC")?;
    if !seen.mod_dir.is_absolute()
        || suffix.is_empty()
        || !suffix.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    Some(seen.mod_dir.join(format!("architect-{}.txt", seen.name)))
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "unrecognized office drawing")
}

fn valid(lines: &[String]) -> bool {
    (2..=architect::MAX_DRAFT_RECORDS).contains(&lines.len())
        && lines
            .iter()
            .all(|l| is_plan(l) && !l.contains(['\r', '\n']))
        && architect::valid_draft(lines)
}

// Missing and superseded drawings are normal. Unknown or damaged ones are
// kept intact, including any dormant floor plans we cannot interpret.
fn read(seen: &SaveSeen) -> io::Result<Option<Vec<String>>> {
    let path = file(seen).ok_or_else(invalid)?;
    let input = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut text = String::new();
    input.take(MAX_BYTES as u64 + 1).read_to_string(&mut text)?;
    if text.len() > MAX_BYTES || !text.ends_with('\n') {
        return Err(invalid());
    }
    let mut rows = text.lines();
    let header = rows.next().ok_or_else(invalid)?;
    if header.len() > MAX_HEADER {
        return Err(invalid());
    }
    let mut fields = header.split_ascii_whitespace();
    if fields.next() != Some("architect-draft")
        || fields.next() != Some("1")
        || fields.next() != Some(seen.name.as_str())
    {
        return Err(invalid());
    }
    let version: u64 = fields
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(invalid)?;
    let count: usize = fields
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(invalid)?;
    if fields.next().is_some()
        || !(2..=architect::MAX_DRAFT_RECORDS).contains(&count)
        || version > seen.version
    {
        return Err(invalid());
    }
    let lines: Vec<String> = rows.take(count + 1).map(str::to_owned).collect();
    if lines.len() != count || !valid(&lines) {
        return Err(invalid());
    }
    Ok((version == seen.version).then_some(lines))
}

/// True protects the drawing from edits without blocking unrelated owners.
pub(super) fn restore(seen: &SaveSeen, lines: &mut Vec<String>) -> bool {
    if file(seen).is_none() || (lines.iter().any(|l| is_plan(l)) && !architect::valid_draft(lines))
    {
        return false;
    }
    match read(seen) {
        Ok(Some(plan)) => {
            replace_plan(lines, &plan);
            tracing::info!("architect draft: restored {} v{}", seen.name, seen.version);
            false
        }
        Ok(None) => false,
        Err(e) => {
            tracing::warn!(
                "architect draft: preserving {} v{}: {e}",
                seen.name,
                seen.version
            );
            true
        }
    }
}

fn write(seen: &SaveSeen, lines: &[String]) -> io::Result<()> {
    if !valid(lines) {
        return Err(invalid());
    }
    let path = file(seen).ok_or_else(invalid)?;
    if read(seen)?.as_deref() == Some(lines) {
        return Ok(());
    }
    fs::create_dir_all(&seen.mod_dir)?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::File::create_new(&temp)?;
    let result = (|| {
        write!(
            f,
            "architect-draft 1 {} {} {}\n{}\n",
            seen.name,
            seen.version,
            lines.len(),
            lines.join("\n")
        )?;
        f.flush()?;
        drop(f);
        fs::rename(&temp, &path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[derive(Default)]
struct Pending {
    generation: Option<u64>,
    sequence: u64,
    retry: u64,
}

impl Pending {
    fn queue(&mut self, world: u64) {
        self.sequence = self.sequence.wrapping_add(1);
        self.generation = Some(world);
        self.retry = 0;
    }

    fn due(&self, now: u64) -> Option<(u64, u64)> {
        (now >= self.retry).then_some((self.generation?, self.sequence))
    }

    fn finish(&mut self, ticket: (u64, u64), now: u64, success: bool) -> bool {
        if self.generation != Some(ticket.0) || self.sequence != ticket.1 {
            return false;
        }
        if success {
            self.generation = None;
            return false;
        }
        let first = self.retry == 0;
        self.retry = now.saturating_add(5000);
        first
    }
}

static PENDING: Mutex<Pending> = Mutex::new(Pending {
    generation: None,
    sequence: 0,
    retry: 0,
});

/// Called with SLOT held. Never acquire WRITE or STORE here.
pub(crate) fn queue(world: u64) {
    PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .queue(world);
}

pub(super) fn flush(now: u64) {
    let due = PENDING.lock().unwrap_or_else(|e| e.into_inner()).due(now);
    let Some(ticket) = due else { return };
    let Ok(_guard) = WRITE.try_lock() else { return };
    if !ready() {
        return;
    }
    if generation() != ticket.0 {
        PENDING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .finish(ticket, now, true);
        return;
    }
    let seen = {
        let store = STORE.lock().unwrap_or_else(|e| e.into_inner());
        if store.noticed.is_some() {
            return;
        }
        store.current.clone()
    };
    let Some(seen) = seen else { return };
    let result = write(&seen, &architect::save_lines());
    let warn =
        PENDING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .finish(ticket, now, result.is_ok());
    match result {
        Ok(()) => tracing::info!("architect draft: wrote {} v{}", seen.name, seen.version),
        Err(e) if warn => {
            tracing::warn!(
                "architect draft: {} v{} pending: {e}",
                seen.name,
                seen.version
            );
            larp_hle::settings::shop::status(
                "Drawing still in memory. PandaMart will retry saving it.",
            );
        }
        Err(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::super::{choose, compose, parse, tests::with_slots};
    use super::*;

    fn blank() -> Vec<String> {
        vec!["pm_architect 1 draft 0 1".into(),
            "pm_architect 1 floor 0 0 -14 0 14 18 double 0 0 limestone right attached front 3 11 9 flat 0".into()]
    }

    fn rear() -> Vec<String> {
        let mut plan = blank();
        plan[1] = plan[1].replace("floor 0 0", "floor 0 1");
        plan[1].push_str(" room left 0 front -8 4 -4 8 living oak single rear 0");
        plan
    }

    #[test]
    fn full_stacks_survive_slot_restore_and_reject_truncation_or_excess() {
        with_slots(|dll, _| {
            let mut plan = vec!["pm_architect 2 draft 0 7 19 18 19 0 19 4".to_string()];
            let ground = blank();
            let upper = rear();
            for i in 0..3 {
                for n in 0..19 {
                    let template = if n == 0 { &ground[1] } else { &upper[1] };
                    let row = template.replace("1 floor 0 ", &format!("2 floor {i} {n} "));
                    // Exercise a sidecar larger than the old 20 KiB cap.
                    plan.push(format!("{row:<400}"));
                }
            }
            assert_eq!(plan.len(), architect::MAX_DRAFT_RECORDS);
            write(dll, &plan).unwrap();
            let path = file(dll).unwrap();
            let saved = fs::read_to_string(&path).unwrap();
            assert!(saved.len() > 20_480 && saved.len() <= MAX_BYTES);
            let mut state = blank();
            assert!(!restore(dll, &mut state));
            assert_eq!(state, plan);
            let stale = SaveSeen {
                version: dll.version + 1,
                ..dll.clone()
            };
            assert_eq!(read(&stale).unwrap(), None);
            let short = saved.lines().take(plan.len()).collect::<Vec<_>>();
            for damaged in [
                short.join("\n") + "\n",
                saved.replacen(" 58\n", " 59\n", 1),
                saved.replacen(" 58\n", " 18446744073709551615\n", 1),
                saved.replace("2 floor 1 6 ", "2 floor 1 5 "),
                // Formatting widths are limited to u16. The new upper
                // bound exceeds that, so build an exact one-byte excess.
                saved.clone() + &" ".repeat(MAX_BYTES - saved.len()) + "\n",
            ] {
                fs::write(&path, &damaged).unwrap();
                let mut state = blank();
                assert!(restore(dll, &mut state));
                assert_eq!(state, blank());
                assert!(write(dll, &blank()).is_err());
                assert_eq!(fs::read_to_string(&path).unwrap(), damaged);
            }
        });
    }

    #[test]
    fn first_load_save_as_and_undo_are_scoped_to_the_exact_slot() {
        with_slots(|dll, imported| {
            let a = SaveSeen {
                version: 0,
                ..dll.clone()
            };
            let b = SaveSeen {
                name: "SARC0016".into(),
                ..dll.clone()
            };
            write(&a, &rear()).unwrap();
            assert_eq!(read(&a).unwrap(), Some(rear()));
            assert_eq!(read(&b).unwrap(), None);
            assert_eq!(read(imported).unwrap(), None);
            assert_eq!(read(dll).unwrap(), None);
            write(&b, &rear()).unwrap();
            write(&b, &blank()).unwrap();
            assert_eq!(read(&b).unwrap(), Some(blank()));
            assert_eq!(read(&a).unwrap(), Some(rear()));
            assert!(!super::super::file_of(&a).exists());
            assert!(!super::super::file_of(&b).exists());
            let bad = SaveSeen {
                name: "SARC/../SARC0016".into(),
                ..a
            };
            assert!(write(&bad, &blank()).is_err());
        });
    }

    #[test]
    fn restoring_a_drawing_keeps_every_other_owner_and_protects_unreadable_plans() {
        with_slots(|dll, _| {
            let mut owners = vec!["buckme 123".into(), "pm_architect_extra value".into()];
            let mut state = owners.clone();
            state.extend(blank());
            write(dll, &rear()).unwrap();
            assert!(!restore(dll, &mut state));
            owners.extend(rear());
            assert_eq!(state, owners);
            let original = vec!["pm_architect 99 future".to_string()];
            let mut protected = original.clone();
            restore(dll, &mut protected);
            assert_eq!(original, protected);
        });
    }

    #[test]
    fn corruption_newer_versions_and_failed_replacements_preserve_the_file() {
        with_slots(|dll, _| {
            let path = file(dll).unwrap();
            write(dll, &rear()).unwrap();
            let value = fs::read_to_string(&path).unwrap();
            let busy = path.with_extension(format!("{}.tmp", std::process::id()));
            fs::write(&busy, b"reserved").unwrap();
            assert!(write(dll, &blank()).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), value);
            fs::remove_file(busy).unwrap();
            for bad in [
                value.replace("SARC0015", "SARC0016"),
                value.replace("architect-draft 1", "architect-draft 2"),
                value.replace("SARC0015 1", "SARC0015 2"),
                value.replace("SARC0015 1 2", "SARC0015 1 3"),
                value.replace("pm_architect 1 floor", "pm_architect 2 floor"),
                value.replace("single rear", "single nowhere"),
                value.trim_end().to_string(),
                value.clone() + "buckme 500\n",
                value.replace("SARC0015 1 2", "SARC0015 1 3") + "buckme 500\n",
            ] {
                fs::write(&path, &bad).unwrap();
                let mut state = blank();
                assert!(restore(dll, &mut state));
                assert_eq!(state, blank());
                assert!(write(dll, &rear()).is_err());
                assert_eq!(fs::read_to_string(&path).unwrap(), bad);
            }
        });
    }

    #[test]
    fn a_drawing_with_choices_is_saved_beside_the_slot_and_a_newer_one_is_kept() {
        with_slots(|dll, _| {
            let path = file(dll).unwrap();
            let marble = vec![
                "pm_architect 3 draft 0 1 1 0 0 0 0 0 2".to_owned(),
                format!(
                    "{} style light_marble windows garden most",
                    blank()[1].replacen("1 floor 0", "3 floor 0 0", 1)
                ),
            ];
            write(dll, &marble).unwrap();
            let mut state = blank();
            assert!(!restore(dll, &mut state));
            assert_eq!(state, marble);
            // Undone, the drawing is the old record again.
            write(dll, &blank()).unwrap();
            assert!(!restore(dll, &mut state));
            assert_eq!(state, blank());
            // This is what a new version is to a program which does not know it.
            write(dll, &marble).unwrap();
            let newer = fs::read_to_string(&path)
                .unwrap()
                .replace("pm_architect 3 ", "pm_architect 5 ");
            fs::write(&path, &newer).unwrap();
            assert!(restore(dll, &mut state));
            assert_eq!(state, blank());
            assert!(write(dll, &rear()).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), newer);
        });
    }

    #[test]
    fn money_rollback_does_not_rollback_the_free_drawing() {
        with_slots(|dll, _| {
            let mut old = blank();
            old.push("business old".into());
            let mut current = rear();
            current.push("business new".into());
            replace_plan(&mut old, &current);
            let saved = compose(dll, "-", &current, Some(90), &[(100, 20, old)]);
            let (restored, _) = choose(&parse(&saved), Some(100));
            let mut expected = vec!["business old".to_owned()];
            expected.extend(rear());
            assert_eq!(restored, expected);
        });
    }

    #[test]
    fn delayed_flush_cannot_acknowledge_a_newer_edit_or_load() {
        let mut pending = Pending::default();
        pending.queue(1);
        let first = pending.due(100).unwrap();
        assert_eq!(pending.due(101), Some(first));
        assert!(pending.finish(first, 101, false));
        assert!(pending.due(5100).is_none());
        assert_eq!(pending.due(5101), Some(first));
        pending.queue(1);
        pending.finish(first, 5102, true);
        let second = pending.due(5102).unwrap();
        assert_ne!(first, second);
        pending.queue(2);
        pending.finish(second, 5103, true);
        let newest = pending.due(5103).unwrap();
        assert_eq!(newest.0, 2);
        pending.finish(newest, 5104, true);
        assert!(pending.due(5104).is_none());
    }
}
