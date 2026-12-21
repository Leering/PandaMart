//! A watch on the title's own money requests, for research (Q6, 2026-12-19).
//! On only with `LARP_Q6_MONEYLOG=1`; otherwise nothing is installed.
//!
//! Each watched inventory native is detoured: its arguments, and the memory
//! they point to (two levels deep), are logged before the call, and its
//! results after. A call is logged when currency_cash appears anywhere in
//! that memory, or always for the transaction-info natives. The aim is to
//! see how the title's scripts file a payment: the add request's
//! destination and placement for cash, and the transaction info (the name a
//! payment shows under in the phone's Transactions) they set on it.
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

#[cfg(target_os = "linux")]
use larp_loader::win::{GetCurrentProcess, ReadProcessMemory};
#[cfg(windows)]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(process: isize, at: usize, to: *mut u8, len: usize, read: *mut usize) -> i32;
}

#[repr(C)]
struct Context {
    args: *mut u64,
    results: *mut u64,
    argc: i32,
    reserved: u32,
}

const CASH: u32 = 0x7c40_7083;
/// Lines left to write, so a busy script cannot fill the log.
static LEFT: AtomicU32 = AtomicU32::new(3000);

fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    if at < 0x1_0000 || at >> 47 != 0 || len == 0 || len > 0x1000 {
        return None;
    }
    let mut to = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: writes at most `len` bytes into `to`; fails, not faults.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, to.as_mut_ptr(), len, &mut got) };
    (ok != 0 && got == len).then_some(to)
}

fn looks_like_pointer(v: u64) -> bool {
    (0x1_0000..0x8000_0000_0000).contains(&v) && v & 7 == 0
}

fn hex(b: &[u8]) -> String {
    b.chunks(8).map(|c| {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        format!("{:016x}", u64::from_le_bytes(w))
    }).collect::<Vec<_>>().join(" ")
}

/// The memory at `v` (0x100 bytes), at each pointer in it (0x60 bytes) and
/// at each pointer in those (0x40 bytes).
fn dump(v: u64, out: &mut String, cash: &mut bool) {
    let Some(top) = read(v as usize, 0x100) else { return };
    if top.windows(4).any(|w| w == CASH.to_le_bytes()) { *cash = true; }
    out.push_str(&format!("\n    [{v:#x}] {}", hex(&top)));
    for (i, c) in top.chunks(8).enumerate() {
        let p = u64::from_le_bytes(c.try_into().unwrap_or([0; 8]));
        if !looks_like_pointer(p) || p == v { continue }
        let Some(inner) = read(p as usize, 0x60) else { continue };
        if inner.windows(4).any(|w| w == CASH.to_le_bytes()) { *cash = true; }
        out.push_str(&format!("\n      +{:#x} -> [{p:#x}] {}", i * 8, hex(&inner)));
        for (j, c2) in inner.chunks(8).enumerate() {
            let q = u64::from_le_bytes(c2.try_into().unwrap_or([0; 8]));
            // (the type objects' own links and code addresses say nothing)
            if !looks_like_pointer(q) || q == p || q == v || q >> 40 == 0x7f { continue }
            if let Some(deep) = read(q as usize, 0x40) {
                if deep.windows(4).any(|w| w == CASH.to_le_bytes()) { *cash = true; }
                out.push_str(&format!("\n        +{:#x}+{:#x} -> [{q:#x}] {}", i * 8, j * 8, hex(&deep)));
            }
        }
    }
}

fn watch(name: &str, always: bool, seen: &AtomicU32, context: *mut Context, original: usize) {
    // SAFETY: the title calls a handler with a live context.
    let (args, argc) = unsafe { ((*context).args, (*context).argc.clamp(0, 8) as usize) };
    let mut text = String::new();
    let mut cash = false;
    let mut raw = Vec::new();
    for i in 0..argc.max(4) {
        // SAFETY: the title's argument cells; a short read is refused by read().
        let v = read(args as usize + i * 8, 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap_or([0; 8])));
        raw.push(v);
        if looks_like_pointer(v) { dump(v, &mut text, &mut cash); }
    }
    // SAFETY: the handler as it was (the detour's trampoline).
    let handler: extern "win64" fn(*mut Context) = unsafe { std::mem::transmute(original) };
    handler(context);
    // Every call of a native for its first 40 calls, then only those that
    // touch cash (or every one for the always-logged natives).
    let first = seen.fetch_add(1, Ordering::Relaxed) < 40;
    if !(always || cash || first) || LEFT.load(Ordering::Relaxed) == 0 { return }
    LEFT.fetch_sub(1, Ordering::Relaxed);
    // SAFETY: as above, the results cells.
    let results = unsafe { read((*context).results as usize, 16) }.map(|b| hex(&b)).unwrap_or_default();
    let thread = std::thread::current().id();
    tracing::info!("q6 money: {name} on {thread:?}: args {raw:x?} -> results {results}{text}");
}

macro_rules! watched {
    ($($hook:ident, $orig:ident, $rva:expr, $name:expr, $always:expr;)*) => {
        $(
            static $orig: AtomicUsize = AtomicUsize::new(0);
            #[cfg(not(target_os = "linux"))]
            extern "win64" fn $hook(context: *mut Context) {
                static SEEN: AtomicU32 = AtomicU32::new(0);
                watch($name, $always, &SEEN, context, $orig.load(Ordering::Acquire));
            }
        )*
        #[cfg(not(target_os = "linux"))]
        const ALL: &[(extern "win64" fn(*mut Context), &AtomicUsize, usize, &str)] = &[$(($hook, &$orig, $rva, $name)),*];
    };
}

watched! {
    commit_item_change, O_COMMIT_ITEM_CHANGE, 0x3e8_9820, "_INVENTORY_COMMIT_ITEM_CHANGE", false;
    commit_item_request, O_COMMIT_ITEM_REQUEST, 0x3e8_98e0, "_INVENTORY_COMMIT_ITEM_REQUEST", false;
    commit_items, O_COMMIT_ITEMS, 0x3e8_99a0, "_INVENTORY_COMMIT_ITEMS", false;
    set_transaction_info, O_SET_TRANSACTION_INFO, 0x3e8_b290, "_INVENTORY_SET_TRANSACTION_INFO", true;
    set_transaction_collection_info, O_SET_TRANSACTION_COLLECTION_INFO, 0x3e8_b350, "_INVENTORY_SET_TRANSACTION_ITEM_COLLECTION_INFO", true;
    transfer_item, O_TRANSFER_ITEM, 0x3e8_b650, "_INVENTORY_TRANSFER_ITEM", false;
    spend_item, O_SPEND_ITEM, 0x3e8_b4d0, "_INVENTORY_SPEND_ITEM", false;
    move_item, O_MOVE_ITEM, 0x3e8_afa0, "_INVENTORY_MOVE_INVENTORY_ITEM", false;
    sell_item, O_SELL_ITEM, 0x3e8_b110, "_INVENTORY_SELL_ITEM", false;
    add_item_by_guid, O_ADD_ITEM_BY_GUID, 0x3e8_9270, "_INVENTORY_ADD_ITEM_BY_GUID", false;
    consume_item, O_CONSUME_ITEM, 0x3e8_9b20, "_INVENTORY_CONSUME_ITEM_REQUEST", false;
    commit_buy_award, O_COMMIT_BUY_AWARD, 0x3e8_9760, "_INVENTORY_COMMIT_BUY_AWARD", true;
    create_collection, O_CREATE_COLLECTION, 0x3e8_9be0, "_INVENTORY_CREATE_ITEM_COLLECTION_BY_REQUEST", true;
    stat_money_earned, O_STAT_MONEY_EARNED, 0x446_41c0, "STATS::_STAT_LOG_MONEY_EARNED", true;
    stat_paid_in_cash, O_STAT_PAID_IN_CASH, 0x446_4470, "STATS::_STAT_PAID_IN_CASH", true;
}

/// Installs the watch when `LARP_Q6_MONEYLOG=1`. Called once with the title's image.
#[allow(unused_variables)]
pub(crate) fn install(image: usize) {
    if std::env::var("LARP_Q6_MONEYLOG").as_deref() != Ok("1") || image == 0 {
        return;
    }
    #[cfg(not(target_os = "linux"))]
    for (hook, orig, rva, name) in ALL {
        // The RVAs of build 1.0.2.1 (the one the resolver's keys name), used
        // as they are; the detour refuses code that does not decode as a prologue.
        let at = image + *rva;
        // SAFETY: native handlers of this build (the VISE map's RVAs); the
        // displaced bytes are decoded and refused if they branch.
        match unsafe { larp_loader::detour_found(at, at + 0x30, *hook as usize, orig) } {
            Ok(()) => tracing::info!("q6 money: watching {name} at title+{:#x}", rva),
            Err(e) => tracing::warn!("q6 money: {name} at title+{:#x} not watched: {e}", rva),
        }
    }
}
