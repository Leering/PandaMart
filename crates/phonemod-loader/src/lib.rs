//! Detours and byte patches of the title's code for the mods-folder DLL
//! (apps\phonemod), under the names the mod's shared files call in larp
//! (`larp_loader::detour_found`, `larp_loader::patch`).
//!
//! In larp these run before any title code. A mods-folder DLL may install
//! them while the title runs, so every write is made with the process's
//! other threads suspended and none of them inside the bytes changed.
//! Displaced instructions are copied as they are: a function whose first
//! instructions branch or address relative to RIP is refused, as is one
//! with a branch back into the displaced bytes. The one exception is a
//! function another module has already detoured: its `jmp rel32` out of the
//! title is chained to, not moved (larp-more-better hooks PLAYER_PED_ID
//! before it loads any mod).
//!
//! The DLL as a VISE plugin places no detour by itself: every one goes
//! through VISE (`set_hook_host`; apps\phonemod\src\viseplugin.rs), so that
//! VISE knows each function the mod hooks. The code of this file then writes
//! only the one call site VISE's hooks cannot take (`call_stub`) and the byte
//! patches of test switches.
//!
//! On Linux the mod's host places them (linux.rs), before the title starts.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub mod pengvin;
#[cfg(target_os = "linux")]
pub use linux::{call_stub, host, patch, stage_entry, win};

#[cfg(windows)]
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;
#[cfg(windows)]
use std::sync::atomic::Ordering;

use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, OpKind};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
#[cfg(windows)]
use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, CONTEXT_CONTROL_AMD64, FlushInstructionCache, GetThreadContext};
#[cfg(windows)]
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next};
#[cfg(windows)]
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE,
    PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, VirtualAlloc, VirtualProtect, VirtualQuery,
};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread, THREAD_GET_CONTEXT,
    THREAD_SUSPEND_RESUME,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetourError {
    /// The code at the address is not what a detour can move.
    OtherCode(usize),
    /// The bytes before a patch are not the ones expected.
    Mismatch(usize),
    /// No executable page within reach of a rel32.
    NoRoom(usize),
    Protect(usize),
    /// A thread stayed inside the bytes to change.
    Busy(usize),
    /// The mod's host did not place it (Linux).
    Refused(usize),
    /// VISE did not place it: why, in VISE's words for its status.
    Vise(usize, &'static str),
}

/// Places a detour in place of this file's own code: the function's
/// address, the hook, and where the way to call the original is written.
pub type HookHost = unsafe fn(target: usize, hook: usize, original: &AtomicUsize) -> Result<(), DetourError>;

#[cfg(windows)]
static HOOK_HOST: std::sync::OnceLock<HookHost> = std::sync::OnceLock::new();

/// From now on every [`detour_found`] goes through `host` and none is
/// written by this file. False when a host was set before.
#[cfg(windows)]
pub fn set_hook_host(host: HookHost) -> bool {
    HOOK_HOST.set(host).is_ok()
}

impl std::fmt::Display for DetourError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DetourError::OtherCode(a) => write!(f, "the code at {a:#x} cannot be moved (a branch, a RIP-relative operand, or a jump into it)"),
            DetourError::Mismatch(a) => write!(f, "the code at {a:#x} is not the code the patch was written for"),
            DetourError::NoRoom(a) => write!(f, "no free page near {a:#x}"),
            DetourError::Protect(a) => write!(f, "the code at {a:#x} cannot be made writable"),
            DetourError::Busy(a) => write!(f, "a thread stayed inside the code at {a:#x}"),
            DetourError::Refused(a) => write!(f, "the host did not place a detour at {a:#x}"),
            DetourError::Vise(a, why) => write!(f, "VISE did not hook the function at {a:#x}: {why}"),
        }
    }
}

impl std::error::Error for DetourError {}

/// Executable pages near the title, carved into stubs.
#[cfg(windows)]
struct Pages {
    /// (page start, bytes used)
    pages: Vec<(usize, usize)>,
}

#[cfg(windows)]
static PAGES: Mutex<Pages> = Mutex::new(Pages { pages: Vec::new() });
#[cfg(windows)]
const PAGE: usize = 0x1_0000;
#[cfg(windows)]
const STUB: usize = 64;

#[cfg(windows)]
fn near(a: usize, b: usize) -> bool {
    let d = a.abs_diff(b);
    d < 0x7000_0000
}

/// A stub of `STUB` bytes within rel32 reach of `target`.
#[cfg(windows)]
fn stub_near(target: usize) -> Result<usize, DetourError> {
    let mut pages = PAGES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = pages.pages.iter_mut().find(|(start, used)| near(*start, target) && used + STUB <= PAGE) {
        let at = p.0 + p.1;
        p.1 += STUB;
        return Ok(at);
    }
    let base = target & !(PAGE - 1);
    for step in 1..0x6000usize {
        for candidate in [base.wrapping_sub(step * PAGE), base.wrapping_add(step * PAGE)] {
            if candidate < 0x1_0000 || candidate >> 47 != 0 {
                continue;
            }
            // SAFETY: asks for fresh memory at a free address; fails if taken.
            let got = unsafe { VirtualAlloc(candidate as *const _, PAGE, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) } as usize;
            if got != 0 && near(got, target) {
                pages.pages.push((got, STUB));
                return Ok(got);
            }
        }
    }
    Err(DetourError::NoRoom(target))
}

/// Instructions from `at`, decoded from the bytes there.
///
/// # Safety
/// `len` bytes at `at` are readable.
unsafe fn decode(at: usize, len: usize) -> Vec<Instruction> {
    // SAFETY: by contract.
    let bytes = unsafe { std::slice::from_raw_parts(at as *const u8, len) };
    let mut d = Decoder::with_ip(64, bytes, at as u64, DecoderOptions::NONE);
    let mut out = Vec::new();
    while d.can_decode() {
        let i = d.decode();
        if i.is_invalid() {
            break;
        }
        out.push(i);
    }
    out
}

fn is_branch(i: &Instruction) -> bool {
    !matches!(i.flow_control(), FlowControl::Next)
}

fn near_target(i: &Instruction) -> Option<u64> {
    matches!(i.op0_kind(), OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64).then(|| i.near_branch_target())
}

/// How many bytes a detour of the function at `target` displaces: whole
/// instructions, none of them a branch or relative to RIP, and no branch
/// into them from the next 1 KB.
///
/// # Safety
/// As [`detour_found`].
unsafe fn displaced_len(target: usize, end: usize) -> Result<usize, DetourError> {
    // SAFETY: by contract the first bytes are code.
    let first = unsafe { decode(target, (end - target).clamp(16, 0x60)) };
    let mut len = 0usize;
    for i in &first {
        if len >= 5 {
            break;
        }
        if is_branch(i) || i.is_ip_rel_memory_operand() {
            return Err(DetourError::OtherCode(target));
        }
        len += i.len();
    }
    if len < 5 {
        return Err(DetourError::OtherCode(target));
    }
    // A branch from the rest of the function into the displaced bytes.
    // SAFETY: by contract.
    let body = unsafe { decode(target, 0x400) };
    if body.iter().filter_map(near_target).any(|t| t > target as u64 && t < (target + len) as u64) {
        return Err(DetourError::OtherCode(target));
    }
    Ok(len)
}

/// What Windows says about the page at `at`.
#[cfg(windows)]
fn region(at: usize) -> Option<MEMORY_BASIC_INFORMATION> {
    // SAFETY: plain data, filled below.
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: a query of our own address space; any address may be asked about.
    let got = unsafe { VirtualQuery(at as *const _, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) };
    (got != 0 && info.State == MEM_COMMIT).then_some(info)
}

/// Another module's detour at `target`: the bytes of its `jmp rel32` and
/// where that leads. None when the jump stays inside the title's image, ends
/// in memory that cannot run, or is one of ours (chaining to our own hook
/// would make it call itself).
///
/// # Safety
/// As [`detour_found`].
#[cfg(windows)]
unsafe fn foreign_jump(target: usize) -> Option<([u8; 5], usize)> {
    // SAFETY: by contract readable.
    let jump = unsafe { (target as *const [u8; 5]).read_unaligned() };
    if jump[0] != 0xe9 {
        return None;
    }
    let rel = i32::from_le_bytes([jump[1], jump[2], jump[3], jump[4]]);
    let to = (target + 5).wrapping_add_signed(rel as isize);
    let (title, there) = (region(target)?, region(to)?);
    let runs = there.Protect & (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY) != 0
        && there.Protect & PAGE_GUARD == 0;
    // One image is one allocation, however its sections are protected.
    if !runs || there.AllocationBase == title.AllocationBase {
        return None;
    }
    let ours = PAGES.lock().unwrap_or_else(|e| e.into_inner()).pages.iter().any(|&(page, _)| (page..page + PAGE).contains(&to));
    (!ours).then_some((jump, to))
}

/// The `jmp rel32` at `target` that reaches `stub`.
#[cfg(windows)]
fn jump_to(target: usize, stub: usize) -> [u8; 5] {
    let rel = (stub as i64 - (target as i64 + 5)) as i32;
    let mut jump = [0xe9u8; 5];
    jump[1..5].copy_from_slice(&rel.to_le_bytes());
    jump
}

/// Puts `hook` ahead of the other module's detour `jump` at `target`, which
/// leads to `next`: ours runs first, `original` calls theirs, theirs calls
/// the title's function. Only the five bytes of the jump are written, and
/// only while they are still the ones read.
///
/// # Safety
/// As [`detour_found`]; `next` stands in for the function at `target`.
#[cfg(windows)]
unsafe fn chain(target: usize, jump: [u8; 5], next: usize, hook: usize, original: &AtomicUsize) -> Result<(), DetourError> {
    let stub = stub_near(target)?;
    let mut code = [0xccu8; STUB];
    code[..6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
    code[6..14].copy_from_slice(&(hook as u64).to_le_bytes());
    // SAFETY: the stub is ours, fresh, writable and executable.
    unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), stub as *mut u8, STUB) };
    original.store(next, Ordering::Release);
    // SAFETY: by contract `target` is title code; written with the other threads stopped.
    unsafe { write_stopped(target, &jump_to(target, stub), Some(&jump)) }?;
    let title = region(target).map_or(0, |r| r.AllocationBase as usize);
    tracing::info!("detour: chained at title+{:#x}: another module's hook at {next:#x} runs after ours", target - title);
    Ok(())
}

/// Detours the function at `target` to `hook`; `original` gets a callable
/// copy of the function's start (the trampoline). `end` bounds the
/// instructions displaced (larp's meaning); a branch back into them from
/// the next 1 KB is looked for as well. Where another module's detour is
/// already in place, `original` gets that module's hook instead.
///
/// With a hook host set (the DLL as a VISE plugin) the host places it, or
/// it is not placed: there is no way back to this file's own detour.
///
/// # Safety
/// `target` is the start of a function of the mapped title, readable for
/// 1 KB; `hook` has its signature.
#[cfg(windows)]
pub unsafe fn detour_found(target: usize, end: usize, hook: usize, original: &AtomicUsize) -> Result<(), DetourError> {
    if let Some(host) = HOOK_HOST.get() {
        // SAFETY: by contract; the host hooks whole functions by their start.
        return unsafe { host(target, hook, original) };
    }
    // SAFETY: by contract.
    let len = match unsafe { displaced_len(target, end) } {
        Ok(len) => len,
        // SAFETY: by contract; `next` is what the title's callers reach now.
        Err(e) => return unsafe { foreign_jump(target).map_or(Err(e), |(jump, next)| chain(target, jump, next, hook, original)) },
    };
    let stub = stub_near(target)?;
    // The stub: [jmp [rip+0]; hook] then the trampoline [displaced bytes; jmp [rip+0]; target+len].
    let mut code = [0xccu8; STUB];
    code[..6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
    code[6..14].copy_from_slice(&(hook as u64).to_le_bytes());
    let tramp = 16;
    // SAFETY: by contract `len` bytes at `target` are readable.
    let displaced = unsafe { std::slice::from_raw_parts(target as *const u8, len) };
    code[tramp..tramp + len].copy_from_slice(displaced);
    let back = tramp + len;
    code[back..back + 6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
    code[back + 6..back + 14].copy_from_slice(&((target + len) as u64).to_le_bytes());
    // SAFETY: the stub is ours, fresh, writable and executable.
    unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), stub as *mut u8, STUB) };
    original.store(stub + tramp, Ordering::Release);
    // SAFETY: by contract `target` is title code; written with the other threads stopped.
    unsafe { write_stopped(target, &jump_to(target, stub), None) }
}

/// As on Windows; the host writes the jump and keeps the trampoline.
///
/// # Safety
/// `target` is the start of a function of the mapped title, readable for
/// 1 KB; `hook` has its signature and the title's calling convention.
#[cfg(target_os = "linux")]
pub unsafe fn detour_found(target: usize, end: usize, hook: usize, original: &AtomicUsize) -> Result<(), DetourError> {
    if !win::readable(target, 0x400) {
        return Err(DetourError::OtherCode(target));
    }
    // SAFETY: by contract, and readable.
    let len = unsafe { displaced_len(target, end) }?;
    // SAFETY: as above.
    unsafe { linux::detour(target, len, hook, original) }
}

/// The game's script observer used by the VISE phone compatibility mode.
/// Accept only the existing adapter for that call. In particular an active
/// VISE native tracer must keep the call and leave this adapter uninstalled.
///
/// # Safety
/// The game build and call site have been checked by shoprooms. The
/// adapter matches that script ABI and lives for the entire game session.
#[cfg(windows)]
pub unsafe fn call_stub(target: usize, old: &[u8], stub: &[u8]) -> Result<(), DetourError> {
    if target == 0 || old != [0xc5, 0xf8, 0x77, 0x41, 0xff, 0xd7] || stub.len() != 27 {
        return Err(DetourError::OtherCode(target));
    }
    let adapter = stub_near(target)?;
    let distance = i32::try_from(adapter as i64 - (target as i64 + 5)).map_err(|_| DetourError::NoRoom(target))?;
    let mut call = [0x90; 6];
    call[0] = 0xe8;
    call[1..5].copy_from_slice(&distance.to_le_bytes());
    // SAFETY: an unused STUB-sized slot and the game's script call. Use
    // the DLL's normal checked patch, including the stopped-thread check.
    unsafe {
        std::ptr::copy_nonoverlapping(stub.as_ptr(), adapter as *mut u8, stub.len());
        FlushInstructionCache(GetCurrentProcess(), adapter as *const _, stub.len());
        patch(target, old, &call)
    }
}

/// Replaces `old` at `target` with `new` (the same length or shorter).
///
/// # Safety
/// `target` is code of the mapped title and `new` is valid there.
#[cfg(windows)]
pub unsafe fn patch(target: usize, old: &[u8], new: &[u8]) -> Result<(), DetourError> {
    // SAFETY: by contract readable.
    let now = unsafe { std::slice::from_raw_parts(target as *const u8, old.len()) };
    if now != old || new.len() > old.len() {
        return Err(DetourError::Mismatch(target));
    }
    // SAFETY: by contract.
    unsafe { write_stopped(target, new, Some(old)) }
}

/// Writes `bytes` at `at` with every other thread of the process suspended
/// and none of them executing inside the bytes. Allocates nothing while
/// threads are stopped (one of them may hold the heap's lock).
///
/// # Safety
/// `at` is code; the bytes are valid code there.
#[cfg(windows)]
unsafe fn write_stopped(at: usize, bytes: &[u8], expected: Option<&[u8]>) -> Result<(), DetourError> {
    let ids = other_threads();
    let mut handles: Vec<HANDLE> = Vec::with_capacity(ids.len());
    for _ in 0..200 {
        handles.clear();
        let mut inside = false;
        for &id in &ids {
            // SAFETY: plain thread calls on a thread of our process.
            let h = unsafe { OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT, 0, id) };
            if h.is_null() {
                continue;
            }
            // SAFETY: as above.
            if unsafe { SuspendThread(h) } == u32::MAX {
                // SAFETY: our handle.
                unsafe { CloseHandle(h) };
                continue;
            }
            handles.push(h);
            let mut ctx: CONTEXT = unsafe { std::mem::zeroed() };
            ctx.ContextFlags = CONTEXT_CONTROL_AMD64;
            // SAFETY: a suspended thread of ours; `ctx` is aligned by its type.
            if unsafe { GetThreadContext(h, &mut ctx) } != 0 && (at..at + bytes.len()).contains(&(ctx.Rip as usize)) {
                inside = true;
            }
        }
        if !inside {
            // A second mod might have claimed this call during startup.
            // SAFETY: the mapped code was already checked by patch().
            if expected.is_some_and(|before| unsafe { std::slice::from_raw_parts(at as *const u8, before.len()) } != before) {
                resume(&handles);
                return Err(DetourError::Mismatch(at));
            }
            let mut old = 0u32;
            // SAFETY: the title's code page, made writable for the write only.
            let ok = unsafe { VirtualProtect(at as *const _, bytes.len(), PAGE_EXECUTE_READWRITE, &mut old) } != 0;
            if ok {
                // SAFETY: writable now; no thread runs here.
                unsafe {
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
                    VirtualProtect(at as *const _, bytes.len(), old, &mut old);
                    FlushInstructionCache(GetCurrentProcess(), at as *const _, bytes.len());
                }
            }
            resume(&handles);
            return if ok { Ok(()) } else { Err(DetourError::Protect(at)) };
        }
        resume(&handles);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    Err(DetourError::Busy(at))
}

#[cfg(windows)]
fn resume(handles: &[HANDLE]) {
    for &h in handles {
        // SAFETY: handles we opened and suspended.
        unsafe {
            ResumeThread(h);
            CloseHandle(h);
        }
    }
}

/// The ids of this process's threads other than the calling one.
#[cfg(windows)]
fn other_threads() -> Vec<u32> {
    let mut out = Vec::new();
    // SAFETY: a snapshot of the system's threads; read and closed here.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let (pid, me) = (GetCurrentProcessId(), GetCurrentThreadId());
        let mut e: THREADENTRY32 = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snap, &mut e) != 0;
        while more {
            if e.th32OwnerProcessID == pid && e.th32ThreadID != me {
                out.push(e.th32ThreadID);
            }
            more = Thread32Next(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[inline(never)]
    extern "C" fn add(a: u64, b: u64) -> u64 {
        std::hint::black_box(a.wrapping_mul(3).wrapping_add(b))
    }

    #[cfg(windows)]
    static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

    #[cfg(windows)]
    extern "C" fn hooked(a: u64, b: u64) -> u64 {
        let f: extern "C" fn(u64, u64) -> u64 = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
        f(a, b) + 1000
    }

    #[test]
    fn decode_refuses_a_jump_first() {
        // jmp rel8; nop...
        let code = [0xeb, 0x10, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90];
        let i = unsafe { decode(code.as_ptr() as usize, code.len()) };
        assert!(is_branch(&i[0]));
    }

    #[cfg(windows)]
    #[test]
    fn a_function_is_detoured_and_its_start_still_runs() {
        let f = add as *const () as usize;
        assert_eq!(add(2, 3), 9);
        match unsafe { detour_found(f, f + 0x30, hooked as *const () as usize, &ORIGINAL) } {
            Ok(()) => assert_eq!(std::hint::black_box(add as extern "C" fn(u64, u64) -> u64)(2, 3), 1009),
            // A compiler may start this function with something we refuse;
            // the refusal itself is the behaviour under test then.
            Err(DetourError::OtherCode(_)) => {}
            Err(e) => panic!("{e}"),
        }
    }
}
