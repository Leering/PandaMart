//! `larp_loader::detour_found` on hand-made code: a clean function, and one
//! another module's detour already sits on. Here and not beside the loader's
//! own code because the mod's test build runs this package.
#![cfg(windows)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use larp_loader::{DetourError, detour_found};
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, PAGE_READWRITE, VirtualAlloc};

const SIZE: usize = 0x1_0000;
/// lea rax,[rcx+rdx]; add rax,1; ret
const FUNCTION: [u8; 9] = [0x48, 0x8d, 0x04, 0x11, 0x48, 0x83, 0xc0, 0x01, 0xc3];
/// The whole instructions a five-byte jump covers.
const MOVED: usize = 8;

type Function = extern "win64" fn(u64, u64) -> u64;

/// A detour is written with every other thread stopped, so two tests at once
/// could stop each other.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A block of its own, filled with int3, within reach of a rel32 from `by`.
fn block(by: usize, protect: u32) -> usize {
    let base = by & !(SIZE - 1);
    let got = (1..0x4000)
        // SAFETY: asks for fresh memory at a free address; null if taken.
        .map(|step| unsafe { VirtualAlloc((base + step * SIZE) as *const _, SIZE, MEM_COMMIT | MEM_RESERVE, protect) } as usize)
        .find(|&at| at != 0)
        .expect("free memory near the title");
    // SAFETY: ours, writable.
    unsafe { std::ptr::write_bytes(got as *mut u8, 0xcc, SIZE) };
    got
}

/// A stand-in title: a block with `FUNCTION` in it; the function's address.
fn title() -> usize {
    let at = block(0x2_0000_0000, PAGE_EXECUTE_READWRITE) + 0x1000;
    put(at, &FUNCTION);
    at
}

fn put(at: usize, bytes: &[u8]) {
    // SAFETY: inside a writable block of ours.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len()) };
}

fn bytes(at: usize, len: usize) -> Vec<u8> {
    // SAFETY: inside committed memory of ours.
    unsafe { std::slice::from_raw_parts(at as *const u8, len) }.to_vec()
}

fn relative(op: u8, at: usize, to: usize) -> [u8; 5] {
    let rel = i32::try_from(to as i64 - (at as i64 + 5)).expect("within a rel32");
    let mut out = [op; 5];
    out[1..].copy_from_slice(&rel.to_le_bytes());
    out
}

/// jmp [rip+0]; to
fn absolute(to: usize) -> Vec<u8> {
    [&[0xff, 0x25, 0, 0, 0, 0][..], &(to as u64).to_le_bytes()].concat()
}

/// Where the `jmp rel32` at `at` leads.
fn destination(at: usize) -> usize {
    let b = bytes(at, 5);
    assert_eq!(b[0], 0xe9);
    (at + 5).wrapping_add_signed(i32::from_le_bytes([b[1], b[2], b[3], b[4]]) as isize)
}

fn call(at: usize) -> u64 {
    // SAFETY: code of the shape every test here writes.
    std::hint::black_box(unsafe { std::mem::transmute::<usize, Function>(at) })(2, 3)
}

/// Another module's detour of the function at `target` as larp-more-better
/// writes it: relay, moved instructions, and int3 over the rest of the last
/// one. Its hook adds 10 to the title's answer. Returns the relay.
fn theirs(target: usize) -> usize {
    let relay = block(target, PAGE_EXECUTE_READWRITE);
    let (copy, hook) = (relay + 0x20, relay + 0x40);
    put(relay, &absolute(hook));
    put(copy, &FUNCTION[..MOVED]);
    put(copy + MOVED, &absolute(target + MOVED));
    // sub rsp,28h; call copy; add rax,10; add rsp,28h; ret
    put(hook, &[0x48, 0x83, 0xec, 0x28]);
    put(hook + 4, &relative(0xe8, hook + 4, copy));
    put(hook + 9, &[0x48, 0x83, 0xc0, 0x0a, 0x48, 0x83, 0xc4, 0x28, 0xc3]);
    put(target, &relative(0xe9, target, relay));
    put(target + 5, &[0xcc; MOVED - 5]);
    relay
}

fn refused(target: usize) {
    extern "win64" fn never(_: u64, _: u64) -> u64 {
        panic!("a refused hook ran")
    }
    let before = bytes(target, 16);
    let original = AtomicUsize::new(0);
    // SAFETY: code of ours that no thread runs.
    let result = unsafe { detour_found(target, target + 0x30, never as *const () as usize, &original) };
    assert_eq!(result, Err(DetourError::OtherCode(target)));
    assert_eq!(original.load(Ordering::Acquire), 0);
    assert_eq!(bytes(target, 16), before);
}

#[test]
fn a_clean_function_is_detoured_as_before() {
    static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    extern "win64" fn ours(a: u64, b: u64) -> u64 {
        // SAFETY: the trampoline, stored before the hook could run.
        let then = unsafe { std::mem::transmute::<usize, Function>(ORIGINAL.load(Ordering::Acquire)) };
        then(a, b) * 2
    }
    let _alone = alone();
    let target = title();
    let hook = ours as *const () as usize;
    // SAFETY: code of ours that no thread runs.
    assert_eq!(unsafe { detour_found(target, target + 0x30, hook, &ORIGINAL) }, Ok(()));
    let stub = destination(target);
    assert_eq!(bytes(target + 5, 4), FUNCTION[5..]);
    let expected = [absolute(hook), vec![0xcc; 2], FUNCTION[..MOVED].to_vec(), absolute(target + MOVED), vec![0xcc; 26]].concat();
    assert_eq!(bytes(stub, 64), expected);
    assert_eq!(ORIGINAL.load(Ordering::Acquire), stub + 16);
    assert_eq!(call(target), (2 + 3 + 1) * 2);
    // Our own jump is never chained to: the hook would call itself.
    refused(target);
}

#[test]
fn another_modules_detour_is_chained_ours_first() {
    static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    extern "win64" fn ours(a: u64, b: u64) -> u64 {
        // SAFETY: the other module's relay, stored before the hook could run.
        let then = unsafe { std::mem::transmute::<usize, Function>(ORIGINAL.load(Ordering::Acquire)) };
        then(a, b) * 2
    }
    let _alone = alone();
    let target = title();
    let relay = theirs(target);
    assert_eq!(call(target), 2 + 3 + 1 + 10);
    // SAFETY: code of ours that no thread runs.
    assert_eq!(unsafe { detour_found(target, target + 0x30, ours as *const () as usize, &ORIGINAL) }, Ok(()));
    assert_eq!(ORIGINAL.load(Ordering::Acquire), relay);
    assert_eq!(bytes(target + 5, MOVED - 5), [0xcc; MOVED - 5]);
    assert_eq!(bytes(destination(target), 14), absolute(ours as *const () as usize));
    // Doubled last: ours ran around theirs, theirs around the title's.
    assert_eq!(call(target), (2 + 3 + 1 + 10) * 2);
}

#[test]
fn a_jump_inside_the_title_is_refused() {
    let _alone = alone();
    let target = title();
    put(target + 0x2000, &FUNCTION);
    put(target, &relative(0xe9, target, target + 0x2000));
    refused(target);
}

#[test]
fn a_jump_to_memory_that_cannot_run_is_refused() {
    let _alone = alone();
    let target = title();
    let data = block(target, PAGE_READWRITE);
    put(data, &FUNCTION);
    put(target, &relative(0xe9, target, data));
    refused(target);
}
