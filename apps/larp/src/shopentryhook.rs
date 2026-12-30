//! Another mod's hook at the entry of PLAYER_PED_ID: whether one is there and
//! whose it is, and whether the shop may take its updates from another script
//! host instead. Everything here only reads; the other hook is neither changed
//! nor called.
//!
//! Adapted from tiitheflii-gif's PandaMart PR #31.

/// Most jumps followed from the entry to the hook.
const HOPS: usize = 8;

/// Where the unconditional jump at `at` leads; none if there is no jump of
/// a form hooks use. `read` gives the bytes at an address, fewer or none if
/// they cannot be read.
fn jump(at: usize, read: &impl Fn(usize, usize) -> Vec<u8>) -> Option<usize> {
    let b = read(at, 14);
    let relative = |field: usize| {
        let d = i32::from_le_bytes(b.get(field..field + 4)?.try_into().ok()?);
        Some((at + field + 4).wrapping_add_signed(d as isize))
    };
    let pointer = |cell: usize| Some(u64::from_le_bytes(read(cell, 8).try_into().ok()?) as usize);
    let immediate = || Some(u64::from_le_bytes(b.get(2..10)?.try_into().ok()?) as usize);
    match b.as_slice() {
        [0xe9, ..] => relative(1),
        [0xeb, d, ..] => Some((at + 2).wrapping_add_signed(*d as i8 as isize)),
        // jmp [rip+d], without and with REX.W.
        [0xff, 0x25, ..] => pointer(relative(2)?),
        [0x48, 0xff, 0x25, ..] => pointer(relative(3)?),
        // mov rax, imm64; jmp rax and mov r11, imm64; jmp r11.
        [0x48, 0xb8, _, _, _, _, _, _, _, _, 0xff, 0xe0, ..] => immediate(),
        [0x49, 0xbb, _, _, _, _, _, _, _, _, 0x41, 0xff, 0xe3, ..] => immediate(),
        _ => None,
    }
}

/// Where the jumps from `at` end; none if `at` does not start with one.
fn destination(at: usize, read: impl Fn(usize, usize) -> Vec<u8>) -> Option<usize> {
    let mut to = jump(at, &read)?;
    for _ in 1..HOPS {
        let Some(next) = jump(to, &read) else { break };
        to = next;
    }
    Some(to)
}

/// A hook that somebody else placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Holder {
    /// The file its code lies in, where the jumps lead to one. A hook that
    /// goes through a stub in memory of its own does not say whose it is.
    pub(crate) module: Option<String>,
}

/// Who holds the function at `at`; none if it does not start with a jump, so
/// that nobody hooked it and a refusal has another cause.
pub(super) fn holder(at: usize, read: impl Fn(usize, usize) -> Vec<u8>) -> Option<Holder> {
    destination(at, read).map(|to| Holder { module: owner(to) })
}

/// Whether a spare script host may start the shop's updates. Two shops in one
/// game would charge twice. Any shop hooks the three exercise natives
/// (`exercise`: they are ours) and, after PLAYER_PED_ID, the functions counted
/// in `refused` when we did not get them. So all of them must be ours.
pub(super) fn may_start(exercise: bool, refused: usize) -> bool {
    exercise && refused == 0
}

#[cfg(windows)]
unsafe extern "system" {
    fn GetModuleHandleExW(flags: u32, address: usize, out: *mut usize) -> i32;
    fn GetModuleFileNameW(module: usize, path: *mut u16, size: u32) -> u32;
}

/// The file name (no folder) of the module that holds `at`. None: memory of
/// no module.
#[cfg(windows)]
fn owner(at: usize) -> Option<String> {
    const FROM_ADDRESS: u32 = 4;
    const UNCHANGED_REFCOUNT: u32 = 2;
    let mut module = 0usize;
    // SAFETY: a query by address; no reference is taken.
    if unsafe { GetModuleHandleExW(FROM_ADDRESS | UNCHANGED_REFCOUNT, at, &mut module) } == 0 {
        return None;
    }
    let mut path = vec![0u16; 32_768];
    // SAFETY: our own buffer and its length.
    let n = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) } as usize;
    let path = String::from_utf16_lossy(&path[..n.min(path.len())]);
    path.rsplit(['\\', '/']).next().filter(|name| !name.is_empty()).map(str::to_owned)
}

#[cfg(not(windows))]
fn owner(_at: usize) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Memory made of (address, bytes); a read past a piece gives less.
    fn memory(pieces: Vec<(usize, Vec<u8>)>) -> impl Fn(usize, usize) -> Vec<u8> {
        move |at, len| {
            pieces.iter().find(|(start, b)| (*start..start + b.len()).contains(&at))
                .map_or(Vec::new(), |(start, b)| b[at - start..].iter().copied().take(len).collect())
        }
    }

    fn absolute(to: u64) -> Vec<u8> {
        let mut b = vec![0xff, 0x25, 0, 0, 0, 0];
        b.extend_from_slice(&to.to_le_bytes());
        b
    }

    #[test]
    fn a_hook_is_followed_through_its_relay() {
        // jmp rel32 to a relay, which jumps to the hook by an absolute cell.
        let read = memory(vec![
            (0x1_0000, vec![0xe9, 0xfb, 0x0f, 0, 0, 0x90]),
            (0x1_1000, absolute(0x7ff0_0000_1000)),
            (0x7ff0_0000_1000, vec![0x48, 0x83, 0xec, 0x28]),
        ]);
        assert_eq!(destination(0x1_0000, &read), Some(0x7ff0_0000_1000));
    }

    #[test]
    fn the_other_jump_forms_are_read() {
        let hook = 0x7ff0_0000_2000u64;
        let mut rax = vec![0x48, 0xb8];
        rax.extend_from_slice(&hook.to_le_bytes());
        rax.extend_from_slice(&[0xff, 0xe0]);
        let mut r11 = vec![0x49, 0xbb];
        r11.extend_from_slice(&hook.to_le_bytes());
        r11.extend_from_slice(&[0x41, 0xff, 0xe3]);
        for code in [rax, r11, absolute(hook)] {
            assert_eq!(destination(0x1_0000, memory(vec![(0x1_0000, code)])), Some(hook as usize));
        }
        // jmp rel8, backwards.
        assert_eq!(destination(0x1_0000, memory(vec![(0x1_0000, vec![0xeb, 0xfe - 0x10])])), Some(0xfff0));
    }

    #[test]
    fn a_function_nobody_hooked_has_no_holder() {
        // PLAYER_PED_ID's own start.
        assert_eq!(holder(0x1_0000, memory(vec![(0x1_0000, vec![0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30])])), None);
        assert_eq!(holder(0x1_0000, memory(vec![])), None, "unreadable");
        assert_eq!(holder(0x1_0000, memory(vec![(0x1_0000, vec![0xe9, 1])])), None, "cut off");
        // A jump to itself ends after HOPS.
        assert_eq!(destination(0x1_0000, memory(vec![(0x1_0000, vec![0xeb, 0xfe])])), Some(0x1_0000));
    }

    #[cfg(windows)]
    #[test]
    fn a_holder_is_named_by_its_file_without_a_folder() {
        let here = a_holder_is_named_by_its_file_without_a_folder as *const () as usize;
        let name = holder(0x1_0000, memory(vec![(0x1_0000, absolute(here as u64))])).unwrap().module.unwrap();
        assert!(!name.is_empty() && !name.contains(['\\', '/']), "{name}");
        // A stub in memory of its own.
        let heap = Box::new(0u64);
        let stub = std::ptr::from_ref(&*heap) as u64;
        assert_eq!(holder(0x1_0000, memory(vec![(0x1_0000, absolute(stub))])), Some(Holder { module: None }));
    }

    #[test]
    fn a_spare_host_starts_only_when_no_other_shop_can_be_there() {
        assert!(may_start(true, 0));
        assert!(!may_start(false, 0), "the exercise natives are somebody else's");
        assert!(!may_start(true, 1), "a function a shop hooks is somebody else's");
    }
}
