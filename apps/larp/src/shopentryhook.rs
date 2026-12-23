//! Another mod's hook at the entry of PLAYER_PED_ID: who placed it, and
//! whether the shop may take its updates from the script observer instead.
//! Everything here only reads; the other hook is neither changed nor called.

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
pub(super) fn destination(at: usize, read: impl Fn(usize, usize) -> Vec<u8>) -> Option<usize> {
    let mut to = jump(at, &read)?;
    for _ in 1..HOPS {
        let Some(next) = jump(to, &read) else { break };
        to = next;
    }
    Some(to)
}

/// Where the first jump at `at` leads; none if `at` does not start with one.
pub(super) fn step(at: usize, read: impl Fn(usize, usize) -> Vec<u8>) -> Option<usize> {
    jump(at, &read)
}

/// Whether the function at `at` still has a start nobody jumped away from.
fn untouched(at: usize, read: &impl Fn(usize, usize) -> Vec<u8>) -> bool {
    let b = read(at, 16);
    // A jump, a call, a return, a trap or push/ret first is a hook's; the
    // jumps with a prefix or through a register are `jump`'s.
    b.len() == 16
        && jump(at, read).is_none()
        && !matches!(b.as_slice(), [0xe8 | 0xe9 | 0xeb | 0xff | 0xc3 | 0xcc | 0x68, ..] | [0x48, 0xff, 0x25, ..])
}

/// The loader's program hooks PLAYER_PED_ID, and it can carry the same shop.
/// Whose hook it is does not tell what it is for. A shop does: before that
/// native it hooks the three exercise natives (`exercise`: they were free and
/// are ours now), after it the functions at `entries`. All of them untouched:
/// the hook belongs to no shop. Two shops would charge twice, so anything
/// else keeps this one off.
pub(super) fn no_other_shop(exercise: bool, entries: &[usize], read: impl Fn(usize, usize) -> Vec<u8>) -> Result<(), &'static str> {
    if !exercise {
        return Err("the loader itself hooks it, and the exercise natives are not ours: possibly a shop of its own");
    }
    if entries.is_empty() || !entries.iter().all(|&at| untouched(at, &read)) {
        return Err("the loader itself hooks it, and a function a shop hooks is taken or unreadable: possibly a shop of its own");
    }
    Ok(())
}

/// Whether the observer may give the shop its updates. `Err` says why the
/// shop stays off. `alone`: `no_other_shop` where the loader's program holds
/// the entry, `Ok` where another mod does.
pub(super) fn may_observe(installed: bool, other_code: bool, alone: Result<(), &'static str>, vise: bool) -> Result<(), &'static str> {
    if installed {
        return Err("the shop is already installed in this process");
    }
    if !other_code {
        return Err("the entry can be hooked, but the write failed");
    }
    alone?;
    if !vise {
        return Err("VISE is not loaded, so there is no shared script observer");
    }
    Ok(())
}

#[cfg(windows)]
unsafe extern "system" {
    fn GetModuleHandleExW(flags: u32, address: usize, out: *mut usize) -> i32;
    fn GetModuleHandleW(name: *const u16) -> *mut std::ffi::c_void;
    fn GetModuleFileNameW(module: usize, path: *mut u16, size: u32) -> u32;
}

/// The file name (no folder) of the module that holds `at`, and whether it
/// is the program itself. None: memory of no module.
#[cfg(windows)]
pub(super) fn owner(at: usize) -> Option<(String, bool)> {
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
    let name = path.rsplit(['\\', '/']).next().unwrap_or_default().to_owned();
    // SAFETY: a null name asks for the program's own module.
    let program = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    Some((name, module == program))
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

    /// An entry as a loader left it, from a log: title at 0x7ffc2f9e0000. The
    /// jump goes to a relay just below the title and on from there.
    #[test]
    fn a_logged_entry_leads_to_a_relay_below_the_title() {
        let entry = 0x7ffc_33ee_4480;
        let relay = 0x7ffc_2f93_0d80;
        let hook = 0x7ff7_0000_1000u64;
        let logged = vec![0xe9, 0xfb, 0xc8, 0xa4, 0xfb, 0xcc, 0xcc, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xce, 0x78, 0x37];
        assert_eq!(destination(entry, memory(vec![(entry, logged.clone())])), Some(relay));
        assert!(relay < 0x7ffc_2f9e_0000 && (relay & 0xfff) % 0x30 == 0);
        let read = memory(vec![(entry, logged), (relay, absolute(hook)), (hook as usize, vec![0x48, 0x83, 0xec, 0x28])]);
        assert_eq!(destination(entry, &read), Some(hook as usize));
        // The loader's own hook alone stays a reason to keep the shop off.
        assert!(may_observe(false, true, no_other_shop(true, &[], &read), true).is_err());
    }

    /// Starts of functions a shop hooks, as the title has them.
    const PHONE_LIST: [u8; 16] = [0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xce, 0x78, 0x28, 0x90];
    const UNLOCK_GATE: [u8; 16] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xec, 0x98, 0, 0, 0, 0x4c, 0x8b, 0x35, 0];

    #[test]
    fn the_loaders_position_capture_is_told_from_a_shop_of_its_own() {
        let entries = [0x1_0000, 0x2_0000];
        let with = |second: Vec<u8>| memory(vec![(0x1_0000, PHONE_LIST.to_vec()), (0x2_0000, second)]);
        // The exercise natives were free, and so is the rest.
        let free = no_other_shop(true, &entries, with(UNLOCK_GATE.to_vec()));
        assert_eq!(free, Ok(()));
        assert!(may_observe(false, true, free, true).is_ok());
        assert!(may_observe(false, true, free, false).is_err(), "no VISE");
        assert!(may_observe(true, true, free, true).is_err(), "a second start");

        // A shop in the loader has hooked at least one of them.
        assert!(no_other_shop(false, &entries, with(UNLOCK_GATE.to_vec())).is_err());
        let mut near = UNLOCK_GATE;
        near[..5].copy_from_slice(&[0xe9, 0, 1, 0, 0]);
        let mut far = UNLOCK_GATE;
        far[..14].copy_from_slice(&absolute(0x7ff0_0000_1000));
        let mut lost = UNLOCK_GATE;
        lost[..7].copy_from_slice(&[0x48, 0xff, 0x25, 0, 0, 0, 0x70]);
        let mut push = UNLOCK_GATE;
        push[0] = 0x68;
        for hooked in [near, far, lost, push] {
            let alone = no_other_shop(true, &entries, with(hooked.to_vec()));
            assert!(alone.is_err(), "{hooked:x?}");
            assert!(may_observe(false, true, alone, true).is_err());
        }
        // Not known is not free.
        assert!(no_other_shop(true, &entries, with(UNLOCK_GATE[..8].to_vec())).is_err());
        assert!(no_other_shop(true, &[0x1_0000, 0], with(UNLOCK_GATE.to_vec())).is_err());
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
    fn ordinary_unreadable_and_circular_code_is_no_surprise() {
        assert_eq!(destination(0x1_0000, memory(vec![(0x1_0000, vec![0x48, 0x83, 0xec, 0x28, 0x90])])), None);
        assert_eq!(destination(0x1_0000, memory(vec![])), None);
        assert_eq!(destination(0x1_0000, memory(vec![(0x1_0000, vec![0xe9, 1])])), None);
        // A jump to itself ends after HOPS.
        assert_eq!(destination(0x1_0000, memory(vec![(0x1_0000, vec![0xeb, 0xfe])])), Some(0x1_0000));
    }

    #[test]
    fn only_a_foreign_hook_beside_vise_leads_to_the_observer() {
        assert!(may_observe(false, true, Ok(()), true).is_ok());
        assert!(may_observe(true, true, Ok(()), true).is_err(), "a second start");
        assert!(may_observe(false, false, Ok(()), true).is_err(), "a failed write");
        assert_eq!(may_observe(false, true, Err("the loader's own shop"), true), Err("the loader's own shop"));
        assert!(may_observe(false, true, Ok(()), false).is_err(), "no VISE");
    }

    #[cfg(windows)]
    #[test]
    fn an_address_names_its_module_without_a_folder() {
        let here = an_address_names_its_module_without_a_folder as *const () as usize;
        let (name, program) = owner(here).unwrap();
        assert!(program && !name.is_empty() && !name.contains(['\\', '/']));
        let heap = Box::new(0u64);
        assert_eq!(owner(std::ptr::from_ref(&*heap) as usize), None);
    }
}
