//! Whether a function of the title starts with the bytes our offsets were
//! made for, or with another module's hook where we only call it.
//!
//! The byte checks before our first call into the title exist to catch
//! another build. A host may hook the same function before it loads a mod:
//! larp-more-better 0.8.1 places its own version of the lock at title+0x4b40.
//! A call then goes through that hook, as the title's own calls do. Code we
//! detour or write to keeps the exact comparison ([`original`]).

use crate::modaddr::Addr;

#[cfg(target_os = "linux")]
use larp_loader::win::{GetCurrentProcess, ReadProcessMemory, VirtualQuery};
#[cfg(windows)]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(process: isize, at: usize, to: *mut u8, len: usize, read: *mut usize) -> i32;
    fn VirtualQuery(at: usize, info: *mut Region, len: usize) -> usize;
}

/// MEMORY_BASIC_INFORMATION (x64).
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Region {
    base: usize,
    allocation_base: usize,
    allocation_protect: u32,
    partition: u16,
    pad: u16,
    size: usize,
    state: u32,
    protect: u32,
    kind: u32,
    pad2: u32,
}

const MEM_COMMIT: u32 = 0x1000;
/// The region belongs to a module the loader mapped.
const MEM_IMAGE: u32 = 0x100_0000;
/// PAGE_EXECUTE, _READ, _READWRITE and _WRITECOPY.
const RUNS: u32 = 0x10 | 0x20 | 0x40 | 0x80;
const PAGE_GUARD: u32 = 0x100;

/// `jmp rel32`: the opcode and its displacement.
const JUMP_LEN: usize = 5;
/// `jmp [rip+0]`, followed by the address.
const RELAY: [u8; 6] = [0xff, 0x25, 0, 0, 0, 0];

fn read(at: usize, to: &mut [u8]) -> bool {
    if at < 0x1_0000 || at >> 47 != 0 {
        return false;
    }
    let mut got = 0usize;
    // SAFETY: writes at most `to.len()` bytes into `to`; fails, not faults,
    // on memory that cannot be read.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, to.as_mut_ptr(), to.len(), &mut got) };
    ok != 0 && got == to.len()
}

fn region(at: usize) -> Option<Region> {
    let mut info = Region::default();
    // SAFETY: a query of our own address space into a structure of the size given.
    let got = unsafe { VirtualQuery(at, &mut info, std::mem::size_of::<Region>()) };
    (got != 0 && info.state == MEM_COMMIT).then_some(info)
}

/// The region at `at` when code there can run and it is not the title's.
fn foreign_code(at: usize, title: usize) -> Option<Region> {
    region(at).filter(|r| r.protect & RUNS != 0 && r.protect & PAGE_GUARD == 0 && r.allocation_base != title)
}

/// Whether the function at `at` starts with `want`.
pub(crate) fn original(at: usize, want: &[u8]) -> bool {
    let mut now = vec![0u8; want.len()];
    read(at, &mut now) && now == want
}

/// The module a hook at `at` leads to (its base): `jmp rel32` out of the
/// title into a loaded module, either directly or through one relay. The
/// relay is needed where the module lies out of a 32-bit jump's reach; it
/// is `jmp [rip+0]` and the address, in a page near the title. After the
/// jump only filler (int3 or nop) may stand before the rest of `want`.
fn hooked_by(at: usize, want: &[u8]) -> Option<usize> {
    if want.len() < JUMP_LEN {
        return None;
    }
    let mut now = vec![0u8; want.len()];
    if !read(at, &mut now) || now[0] != 0xe9 {
        return None;
    }
    let filled = now[JUMP_LEN..].iter().take_while(|b| matches!(b, 0xcc | 0x90)).count();
    let rest = JUMP_LEN + filled;
    if now[rest..] != want[rest..] {
        return None;
    }
    let distance = i32::from_le_bytes([now[1], now[2], now[3], now[4]]);
    let to = (at + JUMP_LEN).wrapping_add_signed(distance as isize);
    let title = region(at)?.allocation_base;
    let first = foreign_code(to, title)?;
    if first.kind == MEM_IMAGE {
        return Some(first.allocation_base);
    }
    let mut relay = [0u8; 14];
    if !read(to, &mut relay) || relay[..6] != RELAY {
        return None;
    }
    let hook = u64::from_le_bytes([relay[6], relay[7], relay[8], relay[9], relay[10], relay[11], relay[12], relay[13]]) as usize;
    foreign_code(hook, title).filter(|r| r.kind == MEM_IMAGE).map(|r| r.allocation_base)
}

/// Whether the function at `image + rva` may be called: it starts with
/// `want`, or with another module's hook. Only for functions we never detour
/// or write to, and only beside [`original`] checks of other functions,
/// which then tell the build.
pub(crate) fn callable(image: usize, rva: Addr, want: &[u8]) -> bool {
    let at = image + rva;
    if original(at, want) {
        return true;
    }
    let Some(module) = hooked_by(at, want) else { return false };
    static LOGGED: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
    let mut logged = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
    if !logged.contains(&at) {
        logged.push(at);
        tracing::info!("title code: title+{rva:#x} starts with a hook of the module at {module:#x}; our calls go through it");
    }
    true
}

/// A stand-in title in reach of a 32-bit jump from this test program.
#[cfg(all(test, windows))]
pub(crate) mod fake {
    use super::*;

    unsafe extern "system" {
        fn VirtualAlloc(at: usize, len: usize, kind: u32, protect: u32) -> usize;
        fn VirtualFree(at: usize, len: usize, kind: u32) -> i32;
    }
    const MEM_RESERVE: u32 = 0x2000;
    const MEM_RELEASE: u32 = 0x8000;
    const READ_WRITE: u32 = 0x04;
    const EXECUTE_READ_WRITE: u32 = 0x40;
    const SIZE: usize = 0x660_0000;

    pub(crate) extern "win64" fn hook(_: usize) {}

    pub(crate) struct Memory(pub(crate) usize);

    impl Drop for Memory {
        fn drop(&mut self) {
            // SAFETY: an allocation of ours, used by this test only.
            unsafe { VirtualFree(self.0, 0, MEM_RELEASE) };
        }
    }

    fn near(len: usize) -> Memory {
        let here = hook as *const () as usize & !0xff_ffff;
        for step in 1..100usize {
            for at in [here - step * 0x100_0000, here + step * 0x100_0000] {
                // SAFETY: asks for address space; fails where it is taken.
                let got = unsafe { VirtualAlloc(at, len, MEM_RESERVE, READ_WRITE) };
                if got != 0 {
                    return Memory(got);
                }
            }
        }
        panic!("no free address space near the test program");
    }

    impl Memory {
        pub(crate) fn title() -> Memory {
            near(SIZE)
        }

        /// Address space with no memory in it.
        pub(crate) fn empty() -> Memory {
            near(0x1000)
        }

        /// A page of its own; `runs`: executable.
        pub(crate) fn page(runs: bool) -> Memory {
            let m = near(0x1000);
            m.commit(0, 1, if runs { EXECUTE_READ_WRITE } else { READ_WRITE });
            m
        }

        fn commit(&self, offset: usize, len: usize, protect: u32) {
            // SAFETY: inside our own reservation; pages already there keep their bytes.
            assert_ne!(unsafe { VirtualAlloc(self.0 + offset, len, MEM_COMMIT, protect) }, 0);
        }

        pub(crate) fn put(&self, offset: usize, bytes: &[u8]) {
            self.commit(offset, bytes.len(), EXECUTE_READ_WRITE);
            // SAFETY: committed above and writable.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), (self.0 + offset) as *mut u8, bytes.len()) };
        }

        /// `want` at `offset` with a jump to `to` over its start and int3 up
        /// to `displaced`, as a host's detour leaves it.
        pub(crate) fn hook(&self, offset: usize, want: &[u8], displaced: usize, to: usize) {
            let mut code = want.to_vec();
            code[..displaced].fill(0xcc);
            code[0] = 0xe9;
            let distance = i32::try_from(to as i64 - (self.0 + offset + 5) as i64).expect("in reach");
            code[1..5].copy_from_slice(&distance.to_le_bytes());
            self.put(offset, &code);
        }

        pub(crate) fn relay(&self, to: usize) {
            let mut code = RELAY.to_vec();
            code.extend_from_slice(&(to as u64).to_le_bytes());
            // SAFETY: a page of ours, committed and writable.
            unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), self.0 as *mut u8, code.len()) };
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::fake::{Memory, hook};
    use super::*;

    const AT: Addr = crate::modaddr::internal::LOCK;
    const WANT: [u8; 15] = [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x28, 0x8b, 0x69, 0x1c];

    #[test]
    fn the_original_bytes_are_accepted() {
        let t = Memory::title();
        t.put(AT.key(), &WANT);
        assert!(original(t.0 + AT.key(), &WANT));
        assert!(callable(t.0, AT, &WANT));
    }

    #[test]
    fn a_hook_into_a_loaded_module_is_accepted_for_calls_only() {
        let t = Memory::title();
        let to = hook as *const () as usize;
        // The displaced lengths of a bare jump, the native trace and larp-more-better.
        for displaced in [5, 8, 12] {
            t.hook(AT.key(), &WANT, displaced, to);
            assert!(callable(t.0, AT, &WANT), "{displaced}");
            assert!(!original(t.0 + AT.key(), &WANT), "{displaced}");
        }
        let relay = Memory::page(true);
        relay.relay(to);
        t.hook(AT.key(), &WANT, 12, relay.0);
        assert!(callable(t.0, AT, &WANT));
        assert!(!original(t.0 + AT.key(), &WANT));
    }

    #[test]
    fn a_jump_that_ends_in_no_module_is_refused() {
        let t = Memory::title();
        let refused = |to: usize, why: &str| {
            t.hook(AT.key(), &WANT, 12, to);
            assert!(!callable(t.0, AT, &WANT), "{why}");
        };
        let empty = Memory::empty();
        refused(empty.0, "no memory");
        t.put(0x9000, &WANT);
        refused(t.0 + 0x9000, "the title itself");
        let page = Memory::page(true);
        refused(page.0, "a private page with no relay");
        page.relay(empty.0);
        refused(page.0, "a relay to no memory");
        page.relay(t.0 + 0x9000);
        refused(page.0, "a relay back into the title");
        let second = Memory::page(true);
        second.relay(hook as *const () as usize);
        page.relay(second.0);
        refused(page.0, "a relay to a relay");
        let data = Memory::page(false);
        data.relay(hook as *const () as usize);
        refused(data.0, "a relay that cannot run");
        static DATA: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
        refused(&DATA as *const _ as usize, "a module's data");
    }

    #[test]
    fn other_bytes_are_refused() {
        let t = Memory::title();
        let to = hook as *const () as usize;
        assert!(!callable(t.0, AT, &WANT), "nothing there");
        for i in 0..WANT.len() {
            let mut other = WANT;
            other[i] ^= 0x01;
            t.put(AT.key(), &other);
            assert!(!callable(t.0, AT, &WANT), "byte {i}");
        }
        // Another build's function behind a good hook.
        let mut other = WANT;
        other[13] ^= 0x01;
        t.hook(AT.key(), &other, 12, to);
        assert!(!callable(t.0, AT, &WANT));
        // A call in place of the jump.
        t.hook(AT.key(), &WANT, 12, to);
        t.put(AT.key(), &[0xe8]);
        assert!(!callable(t.0, AT, &WANT));
    }
}
