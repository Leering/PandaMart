//! The title's lock function, which the names, the businesses, the empire,
//! the count writes and the phone grid call themselves (0x4b40 takes a lock,
//! 0x4d9dab0 gives it back), and whether it may be called.
//!
//! Its first bytes only tell whether somebody hooked it, not whether it is
//! still a lock: a loader can replace it by a faster one of the same shape, and every
//! native handler of the title then takes the scripts' lock through that. So
//! the title's own bytes are accepted, and a hook is accepted when
//! 1. a near jump covers whole instructions of the known code and the rest
//!    of the known code still stands behind it,
//! 2. its first step and its end are executable memory, and
//! 3. on a lock of our own the pair does what a lock does: taken, taken
//!    again by the same thread, given back twice, free.
//!
//! Anything else is refused as before. The hook itself is only called, never
//! changed.
//!
//! The lock (+0 owner << 32 | takers, free 0xffffffff00000000; +0x10 depth;
//! +0x1c spins) as the function's own code and such a replacement use it.

use crate::modaddr::Addr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

const LOCK: Addr = Addr(0x4b40);
const UNLOCK: Addr = Addr(0x4d9_dab0);

/// push r15; push r14; push rsi; push rdi; push rbp; push rbx;
/// sub rsp, 28h; mov ebp, [rcx+1ch].
const LOCK_START: [u8; 15] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x28, 0x8b, 0x69, 0x1c];
/// Where an instruction of it starts, from the end of a near jump on.
const CUTS: [usize; 5] = [5, 6, 7, 8, 12];
/// mov rax, [rcx]; dec [rcx+10h]; jnz +2ah; mov r8, FREE (its first bytes),
/// as in phonegrid.rs' table.
const UNLOCK_START: [u8; 16] = [0x48, 0x8b, 0x01, 0xff, 0x49, 0x10, 0x75, 0x2a, 0x49, 0xb8, 0, 0, 0, 0, 0xff, 0xff];
const FREE: u64 = 0xffff_ffff_0000_0000;

type Call = unsafe extern "win64" fn(usize);

/// Whether the lock function's first bytes are a hook (true) or the title's
/// own (false); `Err` when they are neither.
fn hooked(b: &[u8]) -> Result<bool, &'static str> {
    let Some(b) = b.get(..LOCK_START.len()) else { return Err("cannot be read") };
    if b == LOCK_START {
        return Ok(false);
    }
    if b[0] != 0xe9 {
        return Err("does not start as expected");
    }
    let whole = |cut: usize| b[5..cut].iter().all(|x| matches!(x, 0xcc | 0x90)) && b[cut..] == LOCK_START[cut..];
    if CUTS.into_iter().any(whole) { Ok(true) } else { Err("has a jump over something else than the known code") }
}

/// Takes and gives back a lock of our own, twice at once.
///
/// # Safety
/// On a script thread of the title; both are functions that take a lock.
unsafe fn behaves(lock: Call, unlock: Call) -> Result<(), &'static str> {
    // Kept for good, should a hook remember the lock.
    let cells: &'static [AtomicU64; 8] = Box::leak(Box::new([const { AtomicU64::new(0) }; 8]));
    cells[0].store(FREE, Ordering::Relaxed);
    cells[3].store(1 << 32, Ordering::Relaxed);
    let at = cells.as_ptr() as usize;
    let now = || (cells[0].load(Ordering::Acquire), cells[2].load(Ordering::Acquire) as u32);
    // SAFETY: by contract; the lock is free, then this thread's.
    unsafe {
        lock(at);
        let (held, depth) = now();
        if held == FREE || held >> 32 == 0 || held as u32 != 1 || depth != 1 {
            return Err("does not take a free lock");
        }
        lock(at);
        if now() != (held, 2) {
            return Err("does not count a second taking");
        }
        unlock(at);
        if now() != (held, 1) {
            return Err("gives the lock back too early");
        }
        unlock(at);
        if now() != (FREE, 0) {
            return Err("does not give the lock back");
        }
    }
    Ok(())
}

#[cfg(windows)]
use crate::memscan::executable;

#[cfg(not(windows))]
fn executable(_at: usize) -> bool {
    false
}

/// Whether the pair at `lock` and `unlock` may be called; true: through
/// another mod's hook.
///
/// # Safety
/// On a script thread of the title; the addresses are its two functions.
unsafe fn check(lock: usize, unlock: usize) -> Result<bool, String> {
    if super::read(unlock, UNLOCK_START.len()).as_deref() != Some(&UNLOCK_START[..]) {
        return Err(format!("title+{UNLOCK:#x} does not start as expected"));
    }
    let refused = |why: &str| format!("title+{LOCK:#x} {why}: {}", crate::shop::entry_report(lock));
    let entry = super::read(lock, LOCK_START.len()).unwrap_or_default();
    if !hooked(&entry).map_err(refused)? {
        return Ok(false);
    }
    // The relay itself runs too, not only the code at the end of the jumps.
    let run = [crate::shop::jump_step(lock), crate::shop::jump_end(lock)];
    if !run.into_iter().all(|to| to.is_some_and(|to| to != lock && executable(to))) {
        return Err(refused("has a jump that leads to no code"));
    }
    // SAFETY: by contract; the jump leads to code, and what the title itself
    // calls through this entry has the function's shape.
    unsafe { behaves(std::mem::transmute::<usize, Call>(lock), std::mem::transmute::<usize, Call>(unlock)) }.map_err(refused)?;
    Ok(true)
}

/// Whether the title's lock may be taken; looked at once.
///
/// # Safety
/// On a script thread of the title, inside a native call.
pub(crate) unsafe fn usable(image: usize) -> Result<(), String> {
    static VERDICT: OnceLock<Result<(), String>> = OnceLock::new();
    VERDICT
        .get_or_init(|| {
            let at = image + LOCK;
            // SAFETY: by contract.
            if unsafe { check(at, image + UNLOCK) }? {
                tracing::info!("title lock: hooked by another mod and still a lock, used as it is: {}", crate::shop::entry_report(at));
            }
            Ok(())
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(displaced: usize, fill: u8) -> [u8; 15] {
        let mut b = LOCK_START;
        b[..5].copy_from_slice(&[0xe9, 0x11, 0x22, 0x33, 0xfb]);
        b[5..displaced].fill(fill);
        b
    }

    #[test]
    fn only_the_known_code_or_a_jump_over_whole_instructions_of_it_is_accepted() {
        assert_eq!(hooked(&LOCK_START), Ok(false));
        // A loader's: 12 bytes, filled with traps.
        assert_eq!(hooked(&entry(12, 0xcc)), Ok(true));
        assert_eq!(hooked(&entry(12, 0x90)), Ok(true));
        // This DLL's own form: five bytes and nothing filled.
        assert_eq!(hooked(&entry(5, 0xcc)), Ok(true));

        assert!(hooked(&entry(9, 0xcc)).is_err(), "it ends inside an instruction");
        assert!(hooked(&entry(12, 0x00)).is_err(), "unknown bytes behind the jump");
        assert!(hooked(&entry(13, 0xcc)).is_err(), "the known code behind it is gone");
        let mut other = LOCK_START;
        other[14] = 0x18;
        assert!(hooked(&other).is_err(), "another function");
        let mut absolute = LOCK_START;
        absolute[..6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
        assert!(hooked(&absolute).is_err(), "a jump of another kind");
        assert!(hooked(&LOCK_START[..14]).is_err(), "too few bytes");
        assert!(hooked(&[]).is_err(), "unreadable");
    }

    fn at(lock: usize, offset: usize) -> &'static AtomicU64 {
        // SAFETY: only called with the leaked cells of `behaves`.
        unsafe { &*((lock + offset) as *const AtomicU64) }
    }

    const HELD: u64 = 0x42 << 32 | 1;

    /// A lock as a loader's replacement takes it, with one thread's id fixed.
    extern "win64" fn good_lock(lock: usize) {
        if at(lock, 0).load(Ordering::Relaxed) >> 32 == 0x42 {
            at(lock, 0x10).fetch_add(1, Ordering::Relaxed);
        } else {
            at(lock, 0).store(HELD, Ordering::Relaxed);
            at(lock, 0x10).store(1, Ordering::Relaxed);
        }
    }

    extern "win64" fn good_unlock(lock: usize) {
        if at(lock, 0x10).fetch_sub(1, Ordering::Relaxed) == 1 {
            at(lock, 0).store(FREE, Ordering::Relaxed);
        }
    }

    extern "win64" fn nothing(_lock: usize) {}

    extern "win64" fn forgets_the_depth(lock: usize) {
        at(lock, 0).store(HELD, Ordering::Relaxed);
        at(lock, 0x10).store(1, Ordering::Relaxed);
    }

    extern "win64" fn frees_at_once(lock: usize) {
        at(lock, 0).store(FREE, Ordering::Relaxed);
        at(lock, 0x10).store(0, Ordering::Relaxed);
    }

    #[test]
    fn a_hook_must_still_be_a_lock_the_same_thread_can_take_twice() {
        // SAFETY: the functions above only touch the lock they are given.
        unsafe {
            assert_eq!(behaves(good_lock, good_unlock), Ok(()));
            assert!(behaves(nothing, good_unlock).is_err());
            assert!(behaves(forgets_the_depth, good_unlock).is_err());
            assert!(behaves(good_lock, frees_at_once).is_err());
            assert!(behaves(good_lock, nothing).is_err());
        }
    }

    /// The two entries in memory of our own, as a loader leaves them: a jump and
    /// traps over the lock's first 12 bytes, a relay, the unlock untouched.
    #[cfg(windows)]
    #[test]
    fn a_replaced_lock_is_used_and_an_unknown_one_is_never_called() {
        use std::sync::atomic::AtomicUsize;
        unsafe extern "system" {
            fn VirtualAlloc(at: *const std::ffi::c_void, len: usize, kind: u32, protect: u32) -> *mut u8;
        }
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        extern "win64" fn counted_lock(lock: usize) {
            CALLS.fetch_add(1, Ordering::Relaxed);
            good_lock(lock);
        }
        const RELAY: usize = 0x40;
        /// The same relay on a second page, which is only data.
        const DATA_RELAY: usize = 0x1000;
        const UNLOCK_AT: usize = 0x80;
        let page_with = |hook: usize, behind: u8, relay: usize| {
            let mut code = vec![0xccu8; 0x1100];
            let mut start = entry(12, 0xcc);
            start[1..5].copy_from_slice(&(relay as i32 - 5).to_le_bytes());
            start[14] = behind;
            code[..15].copy_from_slice(&start);
            code[relay..relay + 6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
            code[relay + 6..relay + 14].copy_from_slice(&(hook as u64).to_le_bytes());
            // mov rax, [rcx]; dec [rcx+10h]; jnz ret; mov r8, FREE;
            // mov [rcx], r8; ret. The jnz goes 2ah on from its own end.
            let mut unlock = UNLOCK_START[..10].to_vec();
            unlock.extend_from_slice(&FREE.to_le_bytes());
            unlock.extend_from_slice(&[0x4c, 0x89, 0x01, 0xc3]);
            code[UNLOCK_AT..UNLOCK_AT + unlock.len()].copy_from_slice(&unlock);
            code[UNLOCK_AT + 8 + 0x2a] = 0xc3;
            // SAFETY: two fresh pages, never freed: reserved, then the first
            // executable and the second read and write; the code fits.
            unsafe {
                let page = VirtualAlloc(std::ptr::null(), 0x2000, 0x2000, 0x01);
                assert!(!page.is_null());
                assert!(!VirtualAlloc(page.cast::<std::ffi::c_void>(), 0x1000, 0x1000, 0x40).is_null());
                assert!(!VirtualAlloc(page.add(0x1000).cast::<std::ffi::c_void>(), 0x1000, 0x1000, 0x04).is_null());
                std::ptr::copy_nonoverlapping(code.as_ptr(), page, code.len());
                page as usize
            }
        };
        let page = |hook, behind| page_with(hook, behind, RELAY);
        let hook = counted_lock as *const () as usize;
        let good = page(hook, 0x1c);
        // SAFETY: pages made above; the hook is a lock.
        unsafe {
            assert_eq!(check(good, good + UNLOCK_AT), Ok(true));
            assert_eq!(CALLS.load(Ordering::Relaxed), 2);
            // The unlock hooked too, or not where it should be.
            assert!(check(good, good + RELAY).is_err());
            // Other code behind the jump.
            let other = page(hook, 0x18);
            assert!(check(other, other + UNLOCK_AT).is_err());
            // A jump to memory that is data.
            let data = Box::leak(Box::new([0u8; 64])).as_ptr() as usize;
            let lost = page(data, 0x1c);
            assert!(check(lost, lost + UNLOCK_AT).is_err());
            // The hook is code, but the relay to it is not.
            let relay = page_with(hook, 0x1c, DATA_RELAY);
            assert!(check(relay, relay + UNLOCK_AT).is_err());
            // The unlock changed behind its first two instructions.
            let changed = page(hook, 0x1c);
            *((changed + UNLOCK_AT + 7) as *mut u8) = 0x0d;
            assert!(check(changed, changed + UNLOCK_AT).is_err());
        }
        assert_eq!(CALLS.load(Ordering::Relaxed), 2, "a refused hook is not called");
    }
}
