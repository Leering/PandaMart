//! My Vehicles can deliver a factory vehicle on bare hubs. Only repair the
//! exact broken parts list on the player's matching personal vehicle.
use super::{
    APPLY_PRESET, DOES_EXIST, GET_COORDS, ON_GROUND, PRESETS, array_u32, call, copy, items_on, unplace,
};
use crate::modaddr::{Addr, vise};
use crate::shop::{self, INVENTORY_ID_FROM_PED};
use std::sync::{LazyLock, Mutex};

const SPEED: Addr = vise::ENTITY::GET_ENTITY_SPEED;
const IN_CAR: Addr = vise::PED::IS_PED_IN_VEHICLE; // Same seat test as shoprides.
const DEAD: Addr = vise::PED::IS_PED_DEAD_OR_DYING;
const SEAT_FREE: Addr = vise::VEHICLE::IS_VEHICLE_SEAT_FREE;
const TYRE_BURST_IS: Addr = vise::VEHICLE::IS_VEHICLE_TYRE_BURST;

struct Repair {
    name: &'static str,
    spec: u32,
    model: u64,
    preset: u32,
    // Exactly the same parts with and without ADVANCED_TRACKER.
    broken: [(usize, u64); 2],
}

// Runs 081515 and 082637 produced the same 126 parts on the purple D10.
const D10: Repair = Repair {
    name: "D10",
    spec: 0xe7f2_4dfc,
    model: 0x96f7_9e5e_3405_b7e9,
    preset: 0xfd43_4ea4,
    broken: [(126, 0x4e0f_ba66_b573_74f7), (125, 0xb0d8_ea0c_9173_194c)],
};

// Delivery 222732 had the same 137 parts in three samples after tracker
// removal. Both the delivered car and the stock control listed this preset.
const FURIA: Repair = Repair {
    name: "Furia",
    spec: 0x7a06_8821,
    model: 0x53a3_f4ae_497e_0c3b,
    preset: shop::joaat(b"furia_base_spec_preset0"),
    broken: [(138, 0x6abc_6f07_fcad_1f7d), (137, 0xc843_871f_e05a_1a34)],
};

// Paid Jubilee, delivery runs 064000 and 064511. Match the complete
// unordered list. Paint, plate or part count alone cannot identify it.
const JUBILEE: Repair = Repair {
    name: "Jubilee",
    spec: 0x5f94_64ca,
    model: 0xdfed_afe6_af05_44ca,
    preset: shop::joaat(b"jubilee_base_spec_preset0"),
    broken: [(141, 0x4eaa_a1f6_215c_ad87), (140, 0x14fb_7b1a_704c_0708)],
};

const REPAIRS: &[Repair] = &[D10, FURIA, JUBILEE];

/// A new showroom copy can start on bare hubs just like a delivery.
pub(super) fn gallery_repair(spec: u32, parts: &mut [u32]) -> Option<u32> {
    REPAIRS.iter().find(|r| r.spec == spec && r.incomplete(parts)).map(|r| r.preset)
}

impl Repair {
    fn incomplete(&self, parts: &mut [u32]) -> bool {
        self.broken.iter().any(|&(len, _)| parts.len() == len)
            && self.broken.contains(&(parts.len(), parts_hash(parts)))
    }
}

fn parts_hash(parts: &mut [u32]) -> u64 {
    parts.sort_unstable();
    parts.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &id| {
        (hash ^ u64::from(id)).wrapping_mul(0x100_0000_01b3)
    })
}

// Delivery 224040 had these exact parts after the preset, before and after
// tracker removal. Never settle a different build or a car already in use.
fn restored_furia(count: usize, hash: u64) -> bool {
    matches!((count, hash), (148, 0x59e8_141e_9488_7de2) | (147, 0x8187_c0fc_131c_63f7))
}

fn can_settle(speed: f32, driver_free: bool, passenger_free: bool) -> bool {
    (0.0..=0.1).contains(&speed) && driver_free && passenger_free
}

/// # Safety
/// The caller holds a live Furia on the maker thread. Read only in lot tests.
unsafe fn tyre_probe(image: usize, h: [u64; 2], phase: &str) {
    let check = image + TYRE_BURST_IS;
    if check == 0 {
        return;
    }
    let mut masks = [0u8; 2];
    for (on_rim, mask) in masks.iter_mut().enumerate() {
        // SAFETY: same six wheel indices and two-cell handle as shoplotcopy.
        for k in 0..6u64 {
            if unsafe { call(check, &[h[0], h[1], k, on_rim as u64])[0] } & 0xff != 0 {
                *mask |= 1 << k;
            }
        }
    }
    tracing::info!(
        "delivery: Furia {phase} handle {:x}:{:x} tyres {:02x} rims {:02x}",
        h[0], h[1], masks[0], masks[1]
    );
}

// Order is left front, right front, left rear, right rear. Reject wheels
// sharing a fallback bone, which would give plausible-looking zero spread.
fn wheel_bones(ids: [i32; 4]) -> bool {
    ids.iter().enumerate().all(|(i, id)| *id > 0 && !ids[..i].contains(id))
}

/// Read the four hubs against map collision in a private lot inspection.
/// The paired stock and delivered cars must be on the same pavement.
///
/// # Safety
/// Live Furia handle from inspect_furia, on the maker thread.
unsafe fn wheel_clearances(image: usize, h: [u64; 2], center: [f32; 3]) {
    use super::super::{LOS_PROBE, SHAPE_RESULT, dist, gymmotion::{BONE_INDEX, BONE_POSITION}, ray};
    if [BONE_INDEX, BONE_POSITION, LOS_PROBE, SHAPE_RESULT].into_iter().any(|a| image + a == 0) {
        return;
    }
    let wheels = [shop::joaat(b"wheel_lf"), shop::joaat(b"wheel_rf"),
        shop::joaat(b"wheel_lr"), shop::joaat(b"wheel_rr")];
    // SAFETY: same bone calls as gymmotion. Probe static map only.
    unsafe {
        let ids = wheels.map(|k| call(image + BONE_INDEX, &[h[0], h[1], u64::from(k)])[0] as i32);
        let height = |[x, y, z]: [f32; 3]| {
            ray(image, [x, y, z + 0.65], [x, y, z - 1.5], 1)
                .map(|(_, p)| z - p[2]).filter(|dz| dz.is_finite())
        };
        let body = height(center);
        let mut hubs = [None; 4];
        if wheel_bones(ids) {
            for (i, id) in ids.into_iter().enumerate() {
                let point = unplace(&call(image + BONE_POSITION, &[h[0], h[1], id as u64]));
                if dist(center, point) < 3. {
                    hubs[i] = height(point);
                }
            }
        }
        tracing::info!("delivery: Furia heights {:x}:{:x} body {body:?} bones {ids:?} LF RF LR RR {hubs:?}", h[0], h[1]);
    }
}

/// Read-only comparison of a My Vehicles Furia and the inspection bay's
/// stock car. Only the explicit LARP_LOT_TEST peek command calls this.
///
/// # Safety
/// The caller just read these items from this live vehicle on the maker thread.
pub(super) unsafe fn inspect_furia(image: usize, model: u64, h: [u64; 2], items: &[u32]) {
    if model != FURIA.model || image + PRESETS == 0 || image + super::ITEM_SLOT == 0 {
        return;
    }
    let mut parts = items.to_vec();
    let hash = parts_hash(&mut parts);
    let mut out = 0u64;
    // SAFETY: the same per-item slot query and preset array as the lot look
    // test, without applying a preset or editing any part of either vehicle.
    unsafe {
        let (owner, item) = copy::tie_of(image, h);
        call(image + PRESETS, &[h[0], h[1], &mut out as *mut u64 as u64]);
        let presets = array_u32(out);
        let slots: Vec<_> = parts.iter().map(|&part| {
            let slot = call(image + super::ITEM_SLOT, &[u64::from(part)])[0] as u32;
            format!("{slot:08x}:{part:08x}")
        }).collect();
        tracing::info!(
            "delivery: Furia check {owner:08x} {:08x}:{:08x}, {} parts, hash {hash:016x}, presets [{}], slot:item [{}]",
            item[2], item[3], parts.len(), super::hexes(&presets), slots.join(" ")
        );
        tyre_probe(image, h, "peek");
        // Read all three on the same tick as the tyres. A complete parts
        // list at the dealer does not rule out later suspension damage.
        if image + SPEED != 0 && image + GET_COORDS != 0 && image + copy::BODY_GET != 0 {
            let speed = f32::from_bits(call(image + SPEED, &h)[0] as u32);
            let body = f32::from_bits(call(image + copy::BODY_GET, &h)[0] as u32);
            let [x, y, z] = unplace(&call(image + GET_COORDS, &[h[0], h[1], 1]));
            if super::super::switch("LARP_FURIA_HUBS").as_deref() == Some("1")
                && [x, y, z].iter().all(|v| v.is_finite())
            {
                wheel_clearances(image, h, [x, y, z]);
            }
            tracing::info!(
                "delivery: Furia motion {:x}:{:x} at ({x:.2} {y:.2} {z:.2}) speed {speed:.2} body {body:.1}",
                h[0], h[1]
            );
        }
    }
}

/// One private control on a separate, empty, unregistered studio car.
/// No drive logic or player delivery calls this function.
///
/// # Safety
/// Caller passes only the handle returned by the current stretch trial's
/// own vehicle task, on the maker thread.
pub(in crate::shoprooms) unsafe fn furia_control(image: usize, h: [u64; 2], match_tracker: bool) {
    if h == [0; 2] || super::super::switch("LARP_SHOP_VEHICLE_AUDIT").as_deref() != Some("1")
        || super::super::switch("LARP_LOT_TEST").is_none()
        || [DOES_EXIST, super::super::GET_ENTITY_MODEL, GET_COORDS, SPEED, SEAT_FREE,
            super::MOD_ITEMS, PRESETS, APPLY_PRESET].into_iter().any(|a| image + a == 0)
    {
        return;
    }
    // SAFETY: fresh test entity. Reject a changed identity, either occupied
    // seat, movement, an inventory tie or an unavailable model preset.
    unsafe {
        if call(image + DOES_EXIST, &h)[0] & 0xff == 0
            || call(image + super::super::GET_ENTITY_MODEL, &h)[0] != FURIA.model
            || copy::tie_of(image, h) != (0, [0; 4])
        {
            return;
        }
        let at = unplace(&call(image + GET_COORDS, &[h[0], h[1], 1]));
        let speed = f32::from_bits(call(image + SPEED, &h)[0] as u32);
        let free = |seat| call(image + SEAT_FREE, &[h[0], h[1], seat])[0] & 0xff != 0;
        if !(super::super::dist(at, [-31.4, 25.4, 2.19]) < 1.0)
            || !can_settle(speed, free(u64::from(u32::MAX)), free(0))
        {
            return;
        }
        let mut out = 0u64;
        call(image + PRESETS, &[h[0], h[1], &mut out as *mut u64 as u64]);
        let mut parts = items_on(image, h);
        if parts.is_empty() || !array_u32(out).contains(&FURIA.preset) {
            return;
        }
        let before = parts_hash(&mut parts);
        if match_tracker {
            // The independent factory control retained the tracker. Only
            // match the delivery if that exact preset finished loading.
            if parts.len() == 148 && restored_furia(parts.len(), before)
                && let Some((old, new)) = shop::registration::Tracker::default().check_vehicle(image, h)
            {
                tracing::info!("Furia control: {:x}:{:x} tracker {old:08x} -> {new:08x}", h[0], h[1]);
            }
            return;
        }
        call(image + APPLY_PRESET, &[h[0], h[1], u64::from(FURIA.preset)]);
        tracing::info!("Furia control: {:x}:{:x} before {} parts hash {before:016x}, requested {:08x}",
            h[0], h[1], parts.len(), FURIA.preset);
    }
}

#[derive(Default)]
struct Watch {
    generation: u64,
    next: u64,
    vehicles: Vec<Seen>,
    registration: shop::registration::Watch,
}

struct Seen {
    handle: [u64; 2],
    item: [u32; 4],
    model: u64,
    first_sample: u64,
    stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Confirm,
    ReadBack { sent: u64, retried: bool },
    Retry,
    Settle,
    Done,
}

impl Stage {
    // A preset can still be streaming at the next 1.5 s poll. Give it two
    // polls before permitting one retry, and never retry a changed kit.
    fn observe(self, first: u64, now: u64, incomplete: bool) -> Self {
        match self {
            Self::Confirm if !incomplete => Self::Done,
            Self::ReadBack { .. } | Self::Retry if !incomplete => Self::Settle,
            Self::ReadBack { .. } | Self::Retry if now.saturating_sub(first) >= 12_000 => Self::Done,
            Self::ReadBack { sent, .. } if now.saturating_sub(sent) < 3_000 => self,
            Self::ReadBack { retried: false, .. } => Self::Retry,
            Self::ReadBack { retried: true, .. } => Self::Done,
            _ => self,
        }
    }
}

/// # Safety
/// Called from the rooms maker thread inside the game's script context.
pub(in crate::shoprooms) unsafe fn tick(image: usize, me: [u64; 2], now: u64) {
    static WATCH: LazyLock<Mutex<Watch>> = LazyLock::new(Default::default);
    let Ok(mut watch) = WATCH.try_lock() else {
        return;
    };
    let generation = crate::modsave::generation();
    if watch.generation != generation {
        *watch = Watch {
            generation,
            ..Default::default()
        };
    }
    // The maker already owns the pickup checks. Never scan the vehicle
    // pool just for a marker. Discard stale handles before reading a pose.
    crate::shopvalet::follow(me, generation, |h, model| unsafe {
        use crate::shopvalet::Observation;
        if image + IN_CAR == 0 || image + GET_COORDS == 0
            || call(image + DEAD, &[me[0], me[1], 1])[0] & 255 != 0
            || call(image + DOES_EXIST, &h)[0] & 255 == 0
            || call(image + super::super::GET_ENTITY_MODEL, &h)[0] != model
            || call(image + IN_CAR, &[me[0], me[1], h[0], h[1], 0, 0, 0])[0] & 255 != 0 {
            return Observation::Finished;
        }
        if crate::shopmap::already_marked(image, h) { return Observation::StockMarker; }
        Observation::Track(unplace(&call(image + GET_COORDS, &[h[0], h[1], 1])))
    });
    if now < watch.next || !crate::modsave::ready() {
        return;
    }
    watch.next = now + 1500;
    // SAFETY: the game supplies the player and current inventory. Check each
    // live handle's inventory tie before reading or changing its setup.
    unsafe {
        let inv = call(image + INVENTORY_ID_FROM_PED, &[me[0], me[1]])[0] as u32;
        if inv & 0xf000_0000 != 0xc000_0000 {
            return;
        }
        let owned = shop::children(image, inv, shop::personal_storage());
        watch.registration.refresh(image, inv, generation, now, &owned);
        if !owned.iter().any(|v| REPAIRS.iter().any(|r| r.spec == v.id)) {
            watch.vehicles.clear();
            if watch.registration.empty() {
                return;
            }
        }
        watch
            .vehicles
            .retain(|v| call(image + DOES_EXIST, &v.handle)[0] & 0xff != 0);
        let at = unplace(&call(image + GET_COORDS, &[me[0], me[1], 1]));
        watch.registration.boats.phone(crate::shop::now_ms(), at);
        let range = if watch.registration.boats.pending() { 250.0 } else { 100.0 };
        let near = super::super::vehicles_near(image, at, range);
        for &(model, pos, entry) in &near {
            if !watch.registration.tracks(model) {
                continue;
            }
            let h = super::super::entity_handle(image, entry);
            if h == [0; 2] {
                continue;
            }
            let (owner, tie) = copy::tie_of(image, h);
            if owner != inv || tie == [0; 4] {
                continue;
            }
            let boat = watch.registration.delivered_boat(image, inv, tie, model);
            if let Some(order) = boat {
                if generation == crate::modsave::generation() && crate::modsave::ready() {
                    watch.registration.boats.poll(image, generation, now, order, h, at, pos, &near);
                }
            }
            // The pending order can be farther out than a garage vehicle.
            // Check its tracker while the exact personal hull is in view.
            if boat.is_none() && (at[0] - pos[0]).hypot(at[1] - pos[1]) >= 100.0 {
                continue;
            }
            // Isolate part ordering in the private Furia comparison. Keep
            // owner registration live, deferring only tracker removal while
            // the exact empty-hub kit is being confirmed and replaced.
            let repair = REPAIRS.iter().find(|r| r.model == model);
            let preset_first = model == FURIA.model && repair.is_some()
                && super::super::switch("LARP_FURIA_PRESET_FIRST").as_deref() == Some("1")
                && super::super::switch("LARP_SHOP_VEHICLE_AUDIT").as_deref() == Some("1")
                && super::super::switch("LARP_LOT_TEST").is_some();
            let defer_tracker = preset_first && image + super::MOD_ITEMS != 0
                && image + PRESETS != 0 && image + APPLY_PRESET != 0
                && !watch.vehicles.iter().any(|v| v.handle == h && v.item[2..] == tie[2..] && v.stage != Stage::Confirm)
                && FURIA.incomplete(&mut items_on(image, h));
            if defer_tracker {
                tracing::info!("Furia trial: defer tracker {:08x}:{:08x} until preset", tie[2], tie[3]);
            }
            // Use the canonical inventory GUID and require the purchase's
            // current serial and personal storage on every observation.
            let Some((item, spec)) = watch.registration.live(image, generation, inv, h, tie, model, defer_tracker) else {
                continue;
            };
            let Some(repair) = repair else { continue };
            if spec != repair.spec || image + PRESETS == 0 || image + APPLY_PRESET == 0 {
                continue;
            }
            let name = repair.name;
            let known = watch
                .vehicles
                .iter_mut()
                .find(|v| v.handle == h && v.item == item && v.model == model);
            if known.as_ref().is_some_and(|v| v.stage == Stage::Done || v.first_sample == now) {
                continue;
            }
            let mut parts = items_on(image, h);
            if std::env::var_os("LARP_LOT_TEST").is_some() {
                let hash = parts_hash(&mut parts);
                tracing::info!(
                    "delivery: {name} check {:08x}:{:08x}, {} parts, hash {hash:016x}",
                    item[2],
                    item[3],
                    parts.len()
                );
            }
            if parts.is_empty() {
                continue;
            }
            let Some(v) = known else {
                // Wait for a second sample so that streaming has time to finish.
                if repair.incomplete(&mut parts) {
                    tracing::info!(
                        "delivery: {name} {:08x}:{:08x} has the incomplete factory setup",
                        item[2],
                        item[3]
                    );
                    watch.vehicles.push(Seen {
                        handle: h,
                        item,
                        model,
                        first_sample: now,
                        stage: Stage::Confirm,
                    });
                }
                continue;
            };
            let incomplete = repair.incomplete(&mut parts);
            let previous = v.stage;
            v.stage = previous.observe(v.first_sample, now, incomplete);
            if matches!(previous, Stage::ReadBack { .. }) {
                tracing::info!(
                    "delivery: {name} {:08x}:{:08x} after preset: {} parts, original fault {incomplete}",
                    item[2], item[3], parts.len()
                );
            }
            if v.stage == Stage::Done && incomplete {
                tracing::warn!("delivery: {name} {:08x}:{:08x} still incomplete, stopping repair", item[2], item[3]);
            }
            if matches!(v.stage, Stage::ReadBack { .. } | Stage::Done) {
                continue;
            }
            if v.stage == Stage::Settle {
                v.stage = Stage::Done;
                if model != FURIA.model || now.saturating_sub(v.first_sample) > 12_000
                    || !restored_furia(parts.len(), parts_hash(&mut parts))
                    || image + SPEED == 0 || image + SEAT_FREE == 0 || image + ON_GROUND == 0
                {
                    continue;
                }
                let speed = f32::from_bits(call(image + SPEED, &h)[0] as u32);
                let free = |seat| call(image + SEAT_FREE, &[h[0], h[1], seat])[0] & 0xff != 0;
                let driver = free(u64::from(u32::MAX));
                let passenger = free(0);
                let testing = std::env::var_os("LARP_LOT_TEST").is_some();
                if testing {
                    tyre_probe(image, h, "after preset");
                    tracing::info!("delivery: Furia speed {speed:.3}, free driver {driver} passenger {passenger}");
                }
                if !can_settle(speed, driver, passenger) {
                    // Wait briefly for a delivery driver to leave. The native
                    // is attempted only once, even if it reports failure.
                    v.stage = Stage::Settle;
                    continue;
                }
                // Repeat the empty, repaired delivery on the same test route
                // without invoking ON_GROUND. All other repair steps match.
                if preset_first && super::super::switch("LARP_FURIA_SKIP_SETTLE").as_deref() == Some("1") {
                    tracing::info!("Furia trial: omit grounding {:08x}:{:08x}", item[2], item[3]);
                    continue;
                }
                if generation == crate::modsave::generation() && crate::modsave::ready() {
                    let grounded = call(image + ON_GROUND, &[h[0], h[1], 0, 0, 0])[0] & 0xff != 0;
                    tracing::info!("delivery: Furia {:08x}:{:08x} grounded {grounded}", item[2], item[3]);
                    if testing {
                        tyre_probe(image, h, "after grounding");
                    }
                }
                continue;
            }
            let retried = v.stage == Stage::Retry;
            if retried {
                if image + SPEED == 0 || image + SEAT_FREE == 0 {
                    continue;
                }
                let speed = f32::from_bits(call(image + SPEED, &h)[0] as u32);
                let free = |seat| call(image + SEAT_FREE, &[h[0], h[1], seat])[0] & 0xff != 0;
                if !can_settle(speed, free(u64::from(u32::MAX)), free(0)) {
                    continue;
                }
            }
            let mut out = 0u64;
            call(image + PRESETS, &[h[0], h[1], &mut out as *mut u64 as u64]);
            let presets = array_u32(out);
            let preset = repair.preset;
            if !presets.contains(&preset) || crate::modsave::generation() != generation || !crate::modsave::ready() {
                if std::env::var_os("LARP_LOT_TEST").is_some() {
                    tracing::info!("delivery: {name} available presets {presets:x?}");
                }
                continue;
            }
            // One retry at most per live car. No writes to the garage record,
            // no replacement vehicle, no charge, and no changes to other kits.
            if model == FURIA.model && std::env::var_os("LARP_LOT_TEST").is_some() {
                tyre_probe(image, h, "before preset");
            }
            call(image + APPLY_PRESET, &[h[0], h[1], u64::from(preset)]);
            v.stage = Stage::ReadBack { sent: now, retried };
            tracing::info!(
                "delivery: {name} {:08x}:{:08x} applied factory preset {preset:08x}",
                item[2],
                item[3]
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jubilee_repairs_only_the_stripped_delivery() {
        let mut kit = vec![
            0x0158_6b95, 0x7681_81ad, 0x240d_ea09, 0x8f6c_99f0, 0xa86b_1720, 0x3359_84e0, 0x3a5e_7f0c,
            0x3649_db33, 0xf1cf_0d89, 0xc59a_03ab, 0x0d4b_6f95, 0xfa62_e35f, 0x2954_c7e7, 0xf993_25a2,
            0x5475_68b0, 0xa47c_7007, 0x05f5_0f71, 0xe4b5_3d8d, 0xbc9e_52e4, 0x582a_e550, 0x13df_a405,
            0x1771_567a, 0x5e7b_5550, 0x89f8_8ab3, 0x674d_1aa8, 0xbcf1_51cd, 0x2a99_048e, 0x19e5_4102,
            0xc37b_fb6b, 0x785d_7af9, 0x78a6_86bb, 0x80a3_06cf, 0x0f6f_331d, 0x9dbf_0777, 0x808c_9b0c,
            0xa1d8_4d71, 0x9745_2b3f, 0x1da7_6c59, 0x7a40_ad30, 0x172c_c303, 0xf95b_2eb3, 0xaacc_e8a4,
            0x5b57_d780, 0xc387_adfc, 0x4f1b_49cc, 0xe07e_9b46, 0xb8a8_476e, 0xbc61_f4c6, 0xe3ce_7611,
            0x02d4_1a6b, 0x7088_76eb, 0xfc70_2453, 0x67d5_3b08, 0xd249_43b1, 0xc4a6_8e95, 0xaf0d_24ea,
            0x6cdf_7baa, 0x00d3_4c67, 0x1a07_23f2, 0xeaa8_af33, 0x232b_e68a, 0x4dbc_b422, 0x1296_d630,
            0x94b4_b4bc, 0x94dd_81f3, 0x1dfb_7dd6, 0xf9c2_70bb, 0x0baf_33d1, 0x008b_11db, 0xf805_cc9d,
            0x5f43_12f0, 0x502b_23b2, 0x6a65_8aff, 0x1053_55cd, 0x68f8_21b8, 0x9cb3_ddf1, 0xc5b6_704a,
            0xff4b_7662, 0xb206_57f0, 0xb244_e1a6, 0xc1f7_362b, 0x6a51_4e40, 0x05d4_4796, 0x362a_596f,
            0xbe39_32fb, 0xd362_85c3, 0x946d_e78b, 0x94c0_4466, 0xf827_3c61, 0x670f_8d4c, 0x288a_c35c,
            0x39c9_2275, 0x78bb_df09, 0x1ce2_69db, 0x1c06_d296, 0x19ac_f96a, 0xebb5_63de, 0x7ade_d864,
            0xd8f6_1c7f, 0x7062_ded2, 0x81c0_c69b, 0xb652_a0bb, 0xf3dd_47ef, 0x42f9_fbfd, 0x18b0_78d1,
            0x86dc_1a2a, 0x310b_ca53, 0x4359_8a94, 0x0180_c1fb, 0x5b4d_a05c, 0x70ba_620a, 0xa56c_d96e,
            0xce9f_0cf4, 0x99f1_6c5d, 0x6e48_e7fb, 0x5dbe_22d4, 0x9457_c153, 0xa364_dfcd, 0x876f_6d18,
            0x19f4_9b7b, 0x83f1_7461, 0xde6c_6db6, 0x3d6b_5b2b, 0x951d_9c0c, 0xd888_2d17, 0xb683_1b62,
            0x7520_77dc, 0xe609_39ae, 0xd885_09b0, 0x7aa9_e314, 0xe494_ebe3, 0xf69f_a05f, 0x70ac_d1f4,
            0x1b4d_3416, 0x1a13_bcb2, 0x118e_c0a0, 0x41f7_625a, 0xf2cd_8e3e, 0x14d5_ca7f, 0xdc67_eca1,
        ];
        kit.reverse();
        assert_eq!(JUBILEE.preset, 0xff09_083b);
        assert_eq!(crate::shopvalet::vehicle_model(JUBILEE.spec), Some(JUBILEE.model));
        assert_eq!(gallery_repair(JUBILEE.spec, &mut kit), Some(JUBILEE.preset));
        assert_eq!(gallery_repair(D10.spec, &mut kit), None);
        kit.push(shop::joaat(b"advanced_tracker"));
        assert!(JUBILEE.incomplete(&mut kit));
        kit[0] ^= 1;
        assert!(!JUBILEE.incomplete(&mut kit));
        kit.retain(|&id| id != shop::joaat(b"advanced_tracker"));
        assert_eq!(gallery_repair(JUBILEE.spec, &mut kit), None);
    }

    #[test]
    fn unchanged_fault_waits_for_streaming_and_gets_at_most_one_retry() {
        let first = Stage::ReadBack { sent: 1_500, retried: false };
        assert_eq!(first.observe(0, 3_000, true), first);
        assert_eq!(first.observe(0, 4_500, true), Stage::Retry);
        assert_eq!(Stage::Retry.observe(0, 6_000, true), Stage::Retry);
        assert_eq!(Stage::Retry.observe(0, 12_000, true), Stage::Done);
        let second = Stage::ReadBack { sent: 6_000, retried: true };
        assert_eq!(second.observe(0, 7_500, true), second);
        assert_eq!(second.observe(0, 9_000, true), Stage::Done);
        assert_eq!(Stage::Done.observe(0, 10_500, true), Stage::Done);
    }

    #[test]
    fn changed_kit_stops_preset_writes_even_when_waiting_for_an_empty_car() {
        assert_eq!(Stage::Confirm.observe(0, 1_500, false), Stage::Done);
        let sent = Stage::ReadBack { sent: 1_500, retried: false };
        assert_eq!(sent.observe(0, 3_000, false), Stage::Settle);
        assert_eq!(Stage::Retry.observe(0, 6_000, false), Stage::Settle);
        assert_eq!(Stage::Settle.observe(0, 7_500, true), Stage::Settle);
    }

    #[test]
    fn hub_measurements_require_four_distinct_valid_bones() {
        assert!(wheel_bones([8, 9, 41, 44]));
        assert!(!wheel_bones([-1, 9, 41, 44]));
        assert!(!wheel_bones([8, 0, 41, 44]));
        assert!(!wheel_bones([8, 9, 41, 8]));
    }

    #[test]
    fn delivery_ids_match_the_catalogue() {
        assert_eq!(shop::spec_item_of("coquette4"), Some(D10.spec));
        assert_eq!(super::super::mm3("coquette4"), D10.model);
        assert_eq!(shop::spec_item_of("furia"), Some(FURIA.spec));
        assert_eq!(super::super::mm3("furia"), FURIA.model);
        assert_eq!(FURIA.preset, 0x6b3f_801d);
    }

    #[test]
    fn wheel_repair_survives_tracker_removal_and_ignores_repaired_builds() {
        assert!(D10.broken.contains(&(126, 0x4e0f_ba66_b573_74f7)));
        assert!(D10.broken.contains(&(125, 0xb0d8_ea0c_9173_194c)));
        assert!(!D10.broken.contains(&(125, 0x4e0f_ba66_b573_74f7)));
        assert!(!D10.broken.contains(&(125, 0xb0d8_ea0c_9173_194d)));
        assert!(!D10.broken.contains(&(154, 0x7897_6a49_1f20_5de9)));
        assert!(!D10.broken.contains(&(153, 0x16ef_202a_4bc1_61be)));
    }

    #[test]
    fn furia_repair_only_recognizes_the_observed_bare_hubs_build() {
        // Delivered Furia 4b6f418f:f9244c61 in 222732, after registration.
        let mut parts = vec![
            0x008b_11db, 0x00d3_4c67, 0x0180_c1fb, 0x0495_9dfa, 0x05f5_0f71, 0x0baf_33d1, 0x0d11_951a,
            0x0d4b_6f95, 0x0f6f_331d, 0x1168_2522, 0x1340_8eec, 0x13df_a405, 0x16f1_ee64, 0x172c_c303,
            0x1770_f17b, 0x1771_567a, 0x19ac_f96a, 0x19e5_4102, 0x19f4_9b7b, 0x19ff_8570, 0x1a07_23f2,
            0x1be8_bba4, 0x1e3e_70d2, 0x1f73_b2e9, 0x232b_e68a, 0x23fe_509b, 0x288a_c35c, 0x2954_c7e7,
            0x2a99_048e, 0x2b2c_47f5, 0x3720_0b18, 0x3a5e_7f0c, 0x3d6b_5b2b, 0x4063_7ecb, 0x40c3_f7a5,
            0x4260_a2ca, 0x497d_f35a, 0x4dbc_b422, 0x502b_23b2, 0x51e5_10e0, 0x5298_eae0, 0x53d7_6233,
            0x565b_d799, 0x582a_e550, 0x5b57_d780, 0x5dbe_22d4, 0x5e7b_5550, 0x5f43_12f0, 0x60f5_21da,
            0x642a_68ca, 0x6628_6d32, 0x670f_8d4c, 0x674d_1aa8, 0x69b4_0d18, 0x6d55_1860, 0x6e48_e7fb,
            0x6ea8_7d37, 0x6f6a_13c6, 0x70ba_620a, 0x717f_85ba, 0x7307_0847, 0x7520_77dc, 0x76ea_e703,
            0x785d_7af9, 0x78a6_86bb, 0x7a1f_0e14, 0x7a40_ad30, 0x7aa9_e314, 0x80a3_06cf, 0x81c0_c69b,
            0x83f1_7461, 0x86dc_1a2a, 0x8882_20fe, 0x89f8_8ab3, 0x946d_e78b, 0x94a4_acd7, 0x94b4_b4bc,
            0x94c0_4466, 0x951d_9c0c, 0x96a6_407d, 0x9745_2b3f, 0x974f_f7fa, 0x99f1_6c5d, 0x9aa0_f688,
            0x9c54_408e, 0x9dbf_0777, 0xa186_4125, 0xa47c_7007, 0xa63d_93e7, 0xaa51_91b0, 0xaacc_e8a4,
            0xb2bf_a7a8, 0xb50a_23fb, 0xb55b_92f2, 0xb652_a0bb, 0xb683_1b62, 0xb8a8_476e, 0xbc61_f4c6,
            0xbc9e_52e4, 0xbcf1_51cd, 0xbde8_ec6f, 0xc015_8197, 0xc37b_fb6b, 0xc387_adfc, 0xc796_2957,
            0xcba0_e700, 0xcc64_de5b, 0xce9f_0cf4, 0xcf24_9d8e, 0xcf38_e03f, 0xd2a8_6560, 0xd2f9_d6bd,
            0xd86b_e49e, 0xd885_09b0, 0xd888_2d17, 0xd8f6_1c7f, 0xdddc_3d13, 0xde2f_9a81, 0xde3b_ab4f,
            0xde6c_6db6, 0xe07e_9b46, 0xe2ef_ae02, 0xe4b5_3d8d, 0xe609_39ae, 0xea46_4acf, 0xebca_8308,
            0xec94_531e, 0xee6a_04e0, 0xf10e_9612, 0xf1cf_0d89, 0xf20d_3e14, 0xf2bb_1c3a, 0xf3dd_47ef,
            0xf5ad_699f, 0xf71d_ec9c, 0xf805_cc9d, 0xf827_3c61,
        ];
        parts.reverse();
        assert!(FURIA.incomplete(&mut parts));
        assert!(!D10.incomplete(&mut parts));
        parts.push(shop::joaat(b"advanced_tracker"));
        assert!(FURIA.incomplete(&mut parts));
        parts[0] ^= 1;
        assert!(!FURIA.incomplete(&mut parts));
        parts.retain(|&id| id != shop::joaat(b"advanced_tracker"));
        assert!(!FURIA.incomplete(&mut parts));
        assert!(!FURIA.broken.contains(&(145, 0xaaa7_7424_32a1_cb51)));
        assert!(!FURIA.broken.contains(&(144, 0xfbda_08d2_0a2f_67df)));
    }

    #[test]
    fn grounding_only_targets_the_repaired_stationary_empty_furia() {
        assert!(restored_furia(148, 0x59e8_141e_9488_7de2));
        assert!(restored_furia(147, 0x8187_c0fc_131c_63f7));
        assert!(!restored_furia(147, 0x8187_c0fc_131c_63f6));
        assert!(!restored_furia(137, 0xc843_871f_e05a_1a34));
        assert!(can_settle(0.0, true, true));
        assert!(!can_settle(0.0, false, true));
        assert!(!can_settle(0.0, true, false));
        assert!(!can_settle(0.11, true, true));
        assert!(!can_settle(f32::NAN, true, true));
    }

    #[test]
    fn a_part_count_alone_never_selects_a_repair() {
        assert!(!D10.incomplete(&mut [0; 126]));
        assert!(!D10.incomplete(&mut [0; 152]));
        assert!(!FURIA.incomplete(&mut [0; 137]));
        assert!(!FURIA.incomplete(&mut [0; 138]));
        assert_eq!(parts_hash(&mut [1, 3, 2]), parts_hash(&mut [2, 1, 3]));
        assert_ne!(parts_hash(&mut [1, 3, 2]), parts_hash(&mut [1, 3, 4]));
    }
}
