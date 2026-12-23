//! Read-only player garage selection. The platform vehicles are disposable,
//! unregistered props created on the same script thread as the parking lot.
//! No delivery, save, storage, inventory-write or real-vehicle operation here.
use crate::modaddr::{internal, vise};
use super::{
    ADD_MOD_ITEM, APPLY_PRESET, CREATE_VEHICLE, DELETE_VEHICLE, DOES_EXIST, ENGINE_ON, FREEZE, HAS_MODEL_LOADED,
    MISSION_ENTITY, MOD_COMPONENT, MOD_ITEMS, MODEL_RELEASE, PRESETS, REQUEST_MODEL, SET_COORDS_NO_OFFSET,
    SET_ROTATION, TASK_PIN, TASK_UNPIN, VEHICLE_OF_HANDLE, array_u32, call, copy, delivery, dims, items_on, kit_items,
    place, poll, read, start_vehicle, u32_at, u64_at, vehicle_pool,
};
use crate::{modaddr::Addr, modsave, shop, shopmoney, shopphone, shoprooms, shopvalet};
use std::sync::Mutex;

type Entity = [u64; 2];
type Pad = [f32; 4];
type Guid = [u32; 4];

const MAX: usize = crate::shoprooms::gallery::CAPACITY;
const RADIUS: f32 = 3.9;
const DOORS_LOCKED: Addr = vise::VEHICLE::SET_VEHICLE_DOORS_LOCKED;
const INVINCIBLE: Addr = vise::ENTITY::SET_ENTITY_INVINCIBLE;
const SEAT_FREE: Addr = vise::VEHICLE::IS_VEHICLE_SEAT_FREE;
const PASSENGERS: Addr = vise::VEHICLE::GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Car {
    guid: Guid,
    spec: u32,
    model: u64,
    build: u32,
    purchase: bool,
    lift: f32,
}

impl Car {
    // Registration priority and the measured bounding box can settle after
    // streaming. Neither one identifies a different vehicle.
    fn current(self, cars: &[Car]) -> Option<Car> {
        cars.iter().copied().find(|c| c.guid == self.guid && c.spec == self.spec && c.model == self.model)
    }
}

// Require the full swept rectangle to fit even with an off-centre pivot.
// Exclude two-wheelers, quads and service equipment by size as well.
fn fit((lo, hi): ([f32; 3], [f32; 3])) -> Option<f32> {
    let radius = lo[0].abs().max(hi[0].abs()).hypot(lo[1].abs().max(hi[1].abs()));
    ((1.55..=2.8).contains(&(hi[0] - lo[0]))
        && (3.2..=6.9).contains(&(hi[1] - lo[1]))
        && (0.85..=2.6).contains(&(hi[2] - lo[2]))
        && (0.08..=1.75).contains(&-lo[2])
        && radius <= RADIUS)
        .then_some(-lo[2])
}

fn player_record(item: shop::Item, property: u32, data: &[u64; 14]) -> Option<bool> {
    if shop::registration::parked_purchase(item, property, data) {
        return Some(true);
    }
    // The player's cars registered by the game have different serials.
    // Require a real stored build in addition to a parked state and bay.
    // A home may still reference an earlier property after a garage move.
    (item.count == 1
        && item.guid[0] == 0x8000_0000
        && item.guid[2..] != [0; 2]
        && data[0] != 0
        && (data[1] >> 32) as u32 == item.slot
        && data[2] >> 32 != 0
        && data[5] as u32 != 0
        && data[4] as u32 != 0
        && matches!(data[4] >> 32, 0x20 | 0x30 | 0x60 | 0x70))
    .then_some(false)
}

// First show a range of distinct owned models, then further individual
// purchases of the same model. The same GUID never fills two turntables.
fn preferred(mut cars: Vec<Car>) -> Vec<Car> {
    cars.sort_by_key(|car| (!car.purchase, car.guid));
    let mut first = Vec::<Car>::new();
    let mut rest = Vec::<Car>::new();
    for car in cars {
        if first.iter().chain(&rest).any(|c| c.guid == car.guid) {
            continue;
        }
        if first.iter().any(|c| c.model == car.model) {
            rest.push(car);
        } else {
            first.push(car);
        }
    }
    first.extend(rest);
    first
}

/// Same root and player-only garage container as My Vehicles. Only called
/// on entry or a slow refresh, never on the animation path.
unsafe fn scan(image: usize, inventory: u32) -> Option<Vec<Car>> {
    use shop::{children, joaat, player_bays};
    let mut cars = Vec::new();
    // SAFETY: the maker thread provides this player's loaded inventory.
    unsafe {
        if !shopmoney::inventory_ready(image, inventory) {
            return None;
        }
        let root = shopmoney::top_item(image, inventory)?;
        let personal = children(image, inventory, shop::personal_storage());
        for col in children(image, inventory, root) {
            if col.parent != root || col.slot != 0x7802_a00f || !matches!(col.id, 0xbad2_e902 | shop::SECOND_COLLECTION)
            {
                continue;
            }
            for home in children(image, inventory, col.guid) {
                if home.parent != col.guid || home.id == 0 {
                    continue;
                }
                for holder in children(image, inventory, home.guid) {
                    if holder.parent != home.guid || holder.slot != joaat(b"slotid_garage_container") {
                        continue;
                    }
                    for garage in children(image, inventory, holder.guid) {
                        if garage.parent != holder.guid {
                            continue;
                        }
                        let Some(n) = player_bays(holder.slot, &garage) else { continue };
                        for item in children(image, inventory, garage.guid) {
                            if item.parent != garage.guid
                                || !shop::VEHICLE_SLOTS[..n].contains(&item.slot)
                                || personal.iter().any(|v| v.guid == item.guid)
                                || shopphone::aircraft_spec(item.id)
                                || shoprooms::yacht::water::boat_spec(item.id)
                            {
                                continue;
                            }
                            let Some(model) = shopvalet::vehicle_model(item.id) else { continue };
                            let Some(data) = shop::data_of(image, inventory, item.guid) else { continue };
                            let Some(purchase) = player_record(item, home.id, &data) else { continue };
                            let Some(lift) = dims(image, model).and_then(fit) else { continue };
                            cars.push(Car {
                                guid: item.guid,
                                spec: item.id,
                                model,
                                build: data[4] as u32,
                                purchase,
                                lift,
                            });
                        }
                    }
                }
            }
        }
        if shopmoney::top_item(image, inventory) != Some(root) {
            return None;
        }
    }
    Some(preferred(cars))
}

struct Look {
    kit: [u32; 2],
    items: Vec<u32>,
    plate: [u8; 8],
}

// Same read-only list and offsets as copy::audit_stored_build and
// copy::game_state. Calling game_state would allocate a new save record.
// Read the existing list twice and reject an ambiguous or unstable key.
fn saved(image: usize, key: u32) -> Option<Look> {
    if key == 0 || image + copy::STATES == 0 {
        return None;
    }
    let at = image + copy::STATES;
    let head = read(at, 16)?;
    let n = u32_at(&head, 4) as usize;
    if !(1..=4096).contains(&n) || n > u32_at(&head, 0) as usize {
        return None;
    }
    let list = u64_at(&head, 8) as usize;
    let ptrs = read(list, n * 8)?;
    let mut found = None;
    for i in 0..n {
        let p = (u64_at(&ptrs, i * 8) as usize).checked_add(0x10)?;
        if u32_at(&read(p, 4)?, 0) == key && found.replace(p).is_some() {
            return None;
        }
    }
    let p = found?;
    let bytes = read(p, 0x58)?;
    let count = u32_at(&bytes, 0x14) as usize;
    if u32_at(&bytes, 0) != key || !(1..=512).contains(&count) || count > u32_at(&bytes, 0x10) as usize {
        return None;
    }
    let items_at = u64_at(&bytes, 0x18) as usize;
    let items = read(items_at, count * 4)?;
    if read(at, 16)? != head
        || read(list, n * 8)? != ptrs
        || read(p, bytes.len())? != bytes
        || read(items_at, items.len())? != items
    {
        return None;
    }
    Some(Look {
        kit: [u32_at(&bytes, 8), u32_at(&bytes, 12)],
        items: (0..count).map(|i| u32_at(&items, i * 4)).collect(),
        plate: bytes[0x50..0x58].try_into().ok()?,
    })
}

fn additions(look: &Look, kit: [u32; 2], installed: &[u32], offered: &[u32]) -> Option<Vec<u32>> {
    if kit[0] == 0 || kit != look.kit || installed.is_empty() {
        return None;
    }
    let mut add = Vec::new();
    for &part in &look.items {
        if part != 0 && !installed.contains(&part) && offered.contains(&part) && !add.contains(&part) {
            add.push(part);
        }
    }
    Some(add)
}

fn valid_plate(text: &[u8; 8]) -> bool {
    text.iter().any(u8::is_ascii_alphanumeric) && text.iter().all(|c| c.is_ascii_alphanumeric() || *c == b' ')
}

#[derive(Clone, Copy)]
struct Display {
    car: Car,
    handle: Entity,
    pad: Pad,
    dress_at: u64,
    repaired: bool,
}

impl Display {
    fn refresh(&mut self, cars: &[Car], now: u64) -> bool {
        let Some(next) = self.car.current(cars) else { return false };
        if self.car.build != next.build && self.dress_at == u64::MAX {
            // A stock preview may acquire its first saved build in place.
            // Dressing only adds parts, so never layer builds or leave the
            // old plate behind when a dressed vehicle returns to stock.
            if self.car.build != 0 { return false; }
            self.dress_at = now;
        }
        self.car = next;
        true
    }
}

struct Job {
    car: Car,
    bay: usize,
    pad: Pad,
    since: u64,
    task: Option<(usize, [u64; 4])>,
    cancelled: bool,
}

#[derive(Default)]
struct Gallery {
    owner: (u64, Entity, u32),
    refresh_at: u64,
    hold_displays: bool,
    cars: Vec<Car>,
    displays: [Option<Display>; MAX],
    job: Option<Job>,
    motion: Option<Box<MotionProbe>>,
}

// Only enabled by the private car survey. Read the pose BEFORE the next
// write, so a correction cannot hide a displacement between callbacks.
#[derive(Default)]
struct MotionProbe {
    last: [Option<(Entity, [f32; 3], f32)>; MAX],
    frames: usize,
    samples: usize,
    drift: f32,
    error: f32,
    step: f32,
    last_frame: Option<u32>,
    missed: u32,
    previous_step: Option<f32>,
    step_change: f32,
}

fn angle_error(a: f32, b: f32) -> f32 {
    ((a - b + 180.).rem_euclid(360.) - 180.).abs()
}

impl MotionProbe {
    fn record(&mut self, i: usize, h: Entity, at: [f32; 3], yaw: f32, next: f32) {
        if let Some((old, origin, expected)) = self.last[i]
            && old == h
        {
            self.samples += 1;
            self.drift = self.drift.max(shoprooms::dist(at, origin));
            self.error = self.error.max(angle_error(yaw, expected));
            let step = angle_error(next, expected);
            self.step = self.step.max(step);
            if i == 0 && let Some(previous) = self.previous_step.replace(step) {
                self.step_change = self.step_change.max((step - previous).abs());
            }
            self.last[i] = Some((h, origin, next));
        } else {
            self.last[i] = Some((h, at, next));
        }
    }

    fn finish_frame(&mut self, frame: u32) {
        if let Some(prev) = self.last_frame.replace(frame) {
            self.missed = self.missed.saturating_add(frame.wrapping_sub(prev).saturating_sub(1));
        }
        self.frames += 1;
        if self.frames == 120 {
            tracing::info!(
                "gallery: motion {} reads in 120 frames, drift {:.4}m, heading error {:.3}, step {:.3}, change {:.3}, missed {}",
                self.samples, self.drift, self.error, self.step, self.step_change, self.missed
            );
            *self = Self {
                last: self.last, last_frame: self.last_frame, previous_step: self.previous_step,
                ..Self::default()
            };
        }
    }
}

static STATE: Mutex<Option<Gallery>> = Mutex::new(None);

fn same_pad(a: Pad, b: Pad) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 0.01)
}

fn supported(image: usize) -> bool {
    [
        CREATE_VEHICLE,
        DELETE_VEHICLE,
        super::lot::VEHICLE_RELEASE,
        TASK_PIN,
        TASK_UNPIN,
        REQUEST_MODEL,
        MODEL_RELEASE,
        HAS_MODEL_LOADED,
        DOES_EXIST,
        shoprooms::GET_ENTITY_MODEL,
        MISSION_ENTITY,
        FREEZE,
        INVINCIBLE,
        DOORS_LOCKED,
        ENGINE_ON,
        SET_COORDS_NO_OFFSET,
        SET_ROTATION,
        SEAT_FREE,
        PASSENGERS,
        VEHICLE_OF_HANDLE,
        MOD_COMPONENT,
        internal::SHADER_COMPONENT,
        internal::VEHICLE_EXTENSION, // shader and vehicle extension for copy::tie_of
        shoprooms::MODEL_DIMENSIONS,
    ]
    .into_iter()
    .all(|a| image + a != 0)
}

unsafe fn live(image: usize, handle: Entity, model: u64) -> bool {
    unsafe {
        handle[0] != 0
            && call(image + DOES_EXIST, &handle)[0] & 255 != 0
            && call(image + shoprooms::GET_ENTITY_MODEL, &handle)[0] == model
    }
}

unsafe fn empty(image: usize, [a, b]: Entity) -> bool {
    unsafe {
        let seats = call(image + PASSENGERS, &[a, b])[0] as i32;
        (0..=15).contains(&seats)
            && (-1..seats).all(|s| call(image + SEAT_FREE, &[a, b, s as u32 as u64])[0] & 255 != 0)
    }
}

unsafe fn retire(image: usize, h: Entity, model: u64) {
    // Never locate by model or proximity. Only our creation task supplies
    // handles. Re-check for a seat occupant and inventory tie before deletion.
    unsafe {
        if !live(image, h, model) || copy::tie_of(image, h) != (0, [0; 4]) {
            return;
        }
        let mut holder = h;
        if empty(image, h) {
            call(image + MISSION_ENTITY, &[h[0], h[1], 1, 1]);
            call(image + DELETE_VEHICLE, &[holder.as_mut_ptr() as u64]);
        } else {
            call(image + FREEZE, &[h[0], h[1], 0]);
            call(image + INVINCIBLE, &[h[0], h[1], 0]);
            call(image + DOORS_LOCKED, &[h[0], h[1], 1]);
            call(image + super::lot::VEHICLE_RELEASE, &[holder.as_mut_ptr() as u64]);
        }
    }
}

unsafe fn rotate(image: usize, [a, b]: Entity, heading: f32) {
    let r = place([0., 0., heading.to_radians()]);
    unsafe {
        call(image + SET_ROTATION, &[a, b, r[0], r[1], 2, 1]);
    }
}

/// Follow the turntables on the host frame clock. No inventory or asset
/// work here, and never wait for a maker tick that is already in progress.
///
/// # Safety
/// Called once per game frame from the active script context.
pub(in crate::shoprooms) unsafe fn animate(image: usize, headings: &[f32; MAX], trace: Option<u32>) {
    const ROTATION: Addr = vise::ENTITY::GET_ENTITY_ROTATION;
    let Ok(mut state) = STATE.try_lock() else { return };
    let Some(g) = state.as_mut() else { return };
    if image == 0 || !modsave::ready() || g.owner.0 != modsave::generation() {
        return;
    }
    let mut probe = (trace.is_some() && image + super::GET_COORDS != 0 && image + ROTATION != 0)
        .then(|| g.motion.get_or_insert_with(Default::default));
    for (i, (slot, &heading)) in g.displays.iter().zip(headings).enumerate() {
        let Some(d) = slot else { continue };
        // SAFETY: the maker cannot retire this handle while locked. Verify
        // that streaming still leaves a vehicle of the expected model.
        unsafe {
            if heading.is_finite() && live(image, d.handle, d.car.model) {
                if let Some(p) = probe.as_mut() {
                    let [a, b] = d.handle;
                    let at = super::unplace(&call(image + super::GET_COORDS, &[a, b, 1]));
                    let yaw = super::unplace(&call(image + ROTATION, &[a, b, 2]))[2].to_degrees();
                    if at.iter().all(|n| n.is_finite()) && yaw.is_finite() {
                        p.record(i, d.handle, at, yaw, heading);
                    }
                }
                rotate(image, d.handle, heading);
            }
        }
    }
    if let (Some(p), Some(frame)) = (probe, trace) {
        p.finish_frame(frame);
    }
}

unsafe fn position(image: usize, display: &Display) {
    let [a, b] = display.handle;
    let [x, y, z, _] = display.pad;
    // Known-safe height before the full car and its suspension have streamed.
    let p = place([x, y, z + display.car.lift]);
    unsafe {
        call(image + SET_COORDS_NO_OFFSET, &[a, b, p[0], p[1], 0, 0, 0, 0]);
    }
}

fn on_pad([x,y,z,_]: Pad, lift: f32, at: [f32;3]) -> bool {
    (at[0] - x).hypot(at[1] - y) < 0.02 && (at[2] - z - lift).abs() < 0.09
}

// A model's bounding box can extend below the tires. Settle only our
// completed, empty replica. Reject snaps to the flat floor or street below.
unsafe fn seat_wheels(image: usize, d: &Display, heading: f32) {
    if image + super::ON_GROUND == 0 || image + super::GET_COORDS == 0 { return; }
    let [a,b] = d.handle;
    unsafe {
        let grounded = call(image + super::ON_GROUND, &[a,b,0,0,0])[0] & 255 != 0;
        let at = super::unplace(&call(image + super::GET_COORDS, &[a,b,1]));
        let accept = grounded && on_pad(d.pad, d.car.lift, at);
        if !accept { position(image,d); }
        rotate(image,d.handle,heading);
        tracing::info!("gallery: wheels {:08x} correction {:.3}, accepted {accept}", d.car.spec, at[2]-d.pad[2]-d.car.lift);
    }
}

unsafe fn dress(image: usize, d: &mut Display, now: u64) {
    let [a, b] = d.handle;
    d.dress_at = u64::MAX;
    // SAFETY: called only on this newly made and still untied display
    // after streaming. Never remove a wheel, bumper or any stock component.
    unsafe {
        if image + MOD_ITEMS == 0 {
            return;
        }
        let mut parts = items_on(image, d.handle);
        if let Some(preset) = delivery::gallery_repair(d.car.spec, &mut parts) {
            if !d.repaired && image + PRESETS != 0 && image + APPLY_PRESET != 0 {
                let mut slot = 0u64;
                call(image + PRESETS, &[a, b, &mut slot as *mut u64 as u64]);
                if array_u32(slot).contains(&preset) {
                    call(image + APPLY_PRESET, &[a, b, u64::from(preset)]);
                    d.repaired = true;
                    d.dress_at = now + 1500;
                    return;
                }
            }
            tracing::warn!("gallery: incomplete factory build {:08x}", d.car.spec);
            return;
        }
        if d.repaired {
            position(image, d);
        }
        let Some(look) = saved(image, d.car.build) else { return };
        let Some((_, component, _)) = copy::parts(image, d.handle) else { return };
        let Some(data) = read(component, 0x354) else { return };
        let kit = [u32_at(&data, 0x2e0), u32_at(&data, 0x350)];
        let (_, options) = kit_items(image, d.handle);
        let Some(add) = additions(&look, kit, &parts, &options) else { return };
        for part in &add {
            call(image + ADD_MOD_ITEM, &[a, b, u64::from(*part)]);
        }
        let plate = valid_plate(&look.plate)
            && [internal::PLATE_DATA, internal::PLATE_SET, internal::PLATE_APPLY, internal::LOCK, internal::UNLOCK, internal::COMMAND_LOCK]
                .into_iter()
                .all(|v| image + v != 0)
            && copy::plate_put(image, d.handle, &look.plate);
        tracing::info!(
            "gallery: saved build {:08x} matched, {} additions requested, plate {plate}",
            d.car.spec,
            add.len()
        );
    }
}

impl Gallery {
    // Drain the old owner's displays and pinned job before accepting a new
    // inventory, even if the next save happens to contain identical GUIDs.
    fn change_owner(&mut self, owner: (u64, Entity, u32)) -> bool {
        if self.owner == owner { return false; }
        self.owner = owner;
        self.cars.clear();
        self.hold_displays = false;
        self.refresh_at = 0;
        self.displays.iter().any(Option::is_some) || self.job.is_some()
    }

    fn snapshot(&mut self, snapshot: Option<Vec<Car>>, now: u64, pads: usize) {
        if let Some(cars) = snapshot {
            if self.refresh_at == 0 || cars != self.cars {
                tracing::info!("gallery: {} eligible parked cars, {} pads", cars.len(), pads);
            }
            self.cars = cars;
            self.hold_displays = false;
            self.refresh_at = now + 8000;
        } else {
            // One missed scan keeps only existing replicas for a 1 s retry.
            // Empty the spawn list immediately so a second miss retires them.
            self.hold_displays = !self.cars.is_empty();
            self.cars.clear();
            self.refresh_at = now + 1000;
        }
    }

    // Fill the lowest vacancy with a spare car. If none is available, leave
    // the gap until another car is parked or the gallery reopens. This keeps
    // visible cars on their own floors. One GUID can occupy just one pad.
    fn next_display(&self, pads: usize) -> Option<(usize, Car)> {
        let bay = self.displays.iter().take(pads).position(Option::is_none)?;
        let car = self.cars.iter().copied().find(|c| {
            !self.displays.iter().flatten().any(|v| v.car.guid == c.guid)
        })?;
        Some((bay, car))
    }

    // One pending creation, even on exit.
    unsafe fn update(&mut self, image: usize, native: usize, pads: &[Pad], now: u64) -> usize {
        unsafe {
            for (i, slot) in self.displays.iter_mut().enumerate() {
                let Some(d) = slot else { continue };
                let h = d.handle;
                if !live(image, h, d.car.model) {
                    *slot = None;
                    continue;
                }
                if pads.get(i).is_none_or(|&pad| !same_pad(pad, d.pad))
                    || (!self.hold_displays && !d.refresh(&self.cars, now))
                {
                    retire(image, h, d.car.model);
                    *slot = None;
                    tracing::info!("gallery: retired display {}", i + 1);
                    continue;
                }
                if !self.hold_displays && now >= d.dress_at && copy::tie_of(image, h) == (0, [0; 4]) && empty(image, h) {
                    dress(image, d, now);
                    if d.dress_at == u64::MAX {
                        seat_wheels(image, d, pads[i][3]);
                    }
                }
            }
            if let Some(mut job) = self.job.take() {
                if !job.cancelled && let Some(car) = job.car.current(&self.cars)
                    && pads.get(job.bay).is_some_and(|&p| same_pad(p, job.pad))
                {
                    job.car = car;
                    job.pad = pads[job.bay];
                } else {
                    job.cancelled = true;
                }
                if self.advance(image, native, &mut job, now) {
                    call(image + MODEL_RELEASE, &[job.car.model]);
                } else {
                    self.job = Some(job);
                }
            } else if let Some((i, car)) = self.next_display(pads.len())
                && shoprooms::spawn_allowed(image)
                && vehicle_pool(image).is_none_or(|(used, cap)| used + 8 < cap)
            {
                call(image + REQUEST_MODEL, &[car.model]);
                self.job = Some(Job { car, bay: i, pad: pads[i], since: now, task: None, cancelled: false });
            }
        }
        self.displays.iter().flatten().count()
    }

    unsafe fn advance(&mut self, image: usize, native: usize, j: &mut Job, now: u64) -> bool {
        let car = j.car;
        // A cancelled task must still be polled until it relinquishes the pin.
        unsafe {
            if let Some((task, pin)) = &mut j.task {
                let Some((h, status)) = poll(image, *task, pin, j.since, now) else { return false };
                if j.cancelled {
                    retire(image, h, car.model);
                    return true;
                }
                if status != 5
                    || !live(image, h, car.model)
                    || copy::tie_of(image, h) != (0, [0; 4])
                    || !empty(image, h)
                {
                    retire(image, h, car.model);
                    self.cars.retain(|&c| c != car);
                    tracing::warn!("gallery: could not make display {:08x}, status {status}", car.spec);
                    return true;
                }
                let [a, b] = h;
                let d = Display { car, handle: h, pad: j.pad, dress_at: now + 1200, repaired: false };
                call(image + MISSION_ENTITY, &[a, b, 1, 1]);
                call(image + DOORS_LOCKED, &[a, b, 2]);
                call(image + INVINCIBLE, &[a, b, 1]);
                call(image + ENGINE_ON, &[a, b, 0, 1, 0]);
                call(image + FREEZE, &[a, b, 1]);
                position(image, &d);
                rotate(image, h, j.pad[3]);
                self.displays[j.bay] = Some(d);
                tracing::info!(
                    "gallery: display {} spec {:08x} at {:.2?}, lift {:.3}, saved build {}",
                    j.bay + 1,
                    car.spec,
                    j.pad,
                    car.lift,
                    car.build != 0
                );
                return true;
            }
            if j.cancelled {
                return true;
            }
            if now.saturating_sub(j.since) < 10_000 {
                if call(image + HAS_MODEL_LOADED, &[car.model])[0] & 255 == 0 || !shoprooms::spawn_allowed(image) {
                    return false;
                }
                j.task = start_vehicle(image, native, car.model, j.pad);
                if j.task.is_some() {
                    j.since = now;
                    return false;
                }
            }
            self.cars.retain(|&c| c != car);
            tracing::warn!("gallery: failed to load display {:08x}", car.spec);
            true
        }
    }
}

/// Call every maker tick. Each active pad holds [x, y, surface z, heading
/// degrees]. Pass an empty slice on exit to drain any pinned creation.
///
/// # Safety
/// The rooms maker thread must own the active title script context.
pub(in crate::shoprooms) unsafe fn tick(image: usize, native: usize, me: Entity, now: u64, pads: &[Pad]) -> usize {
    let Ok(mut state) = STATE.try_lock() else { return 0 };
    if state.is_none() && pads.is_empty() {
        return 0;
    }
    let mut pads = &pads[..pads.len().min(MAX)];
    if !modsave::ready() || me == [0; 2] || pads.iter().flatten().any(|v| !v.is_finite()) {
        pads = &[];
    }
    if state.is_none() && (pads.is_empty() || !supported(image)) {
        return 0;
    }
    let g = state.get_or_insert_with(Gallery::default);
    // SAFETY: all inventory access and creation happen in this maker tick.
    unsafe {
        let inv = if pads.is_empty() { 0 } else { call(image + shop::INVENTORY_ID_FROM_PED, &me)[0] as u32 };
        let owner = (modsave::generation(), me, inv);
        if g.change_owner(owner) { pads = &[]; }
        if !pads.is_empty() && now >= g.refresh_at {
            g.snapshot(scan(image, inv), now, pads.len());
        }
        let shown = g.update(image, native, pads, now);
        if pads.is_empty() && g.job.is_none() {
            *state = None;
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stock() -> Display {
        Display {
            car: Car { guid: [1; 4], spec: 1, model: 2, build: 0, purchase: false, lift: 0.5 },
            handle: [3, 7], pad: [0.; 4], dress_at: u64::MAX, repaired: false,
        }
    }

    #[test]
    fn all_three_floors_share_one_roster_and_fill_lowest_vacancy_first() {
        assert_eq!(MAX, 18);
        let mut g = Gallery::default();
        // Several purchases of one model, plus a duplicate inventory row.
        let mut cars: Vec<_> = (1..=18).map(|id| Car { guid: [id; 4], ..stock().car }).collect();
        cars.push(cars[0]);
        g.snapshot(Some(preferred(cars)), 0, MAX);
        for i in 0..MAX {
            assert!(g.next_display(i).is_none());
            let (bay, car) = g.next_display(MAX).unwrap();
            assert_eq!(bay, i);
            assert_eq!(car.guid, [i as u32 + 1; 4]);
            g.displays[bay] = Some(Display { car, ..stock() });
        }
        assert!(g.next_display(MAX).is_none());
        let sold = g.displays[1].take().unwrap().car;
        g.cars.retain(|car| car.guid != sold.guid);
        assert!(g.next_display(MAX).is_none());
        assert_eq!(g.displays[17].unwrap().car.guid, [18; 4]);
        let spare = Car { guid: [19; 4], ..sold };
        g.cars.push(spare);
        assert_eq!(g.next_display(MAX), Some((1, spare)));
    }

    #[test]
    fn stacked_pads_never_accept_another_floors_car_or_ground_hit() {
        let lower = [1., 2., 14.16, 90.];
        let upper = [1., 2., 18.16, 90.];
        assert!(!same_pad(lower, upper));
        assert!(!on_pad(upper, 0.5, [1., 2., 14.66]));
        assert!(!on_pad(lower, 0.5, [1., 2., 18.66]));
        assert!(on_pad(upper, 0.5, [1., 2., 18.66]));
    }

    #[test]
    fn a_refresh_keeps_the_same_car_but_never_layers_saved_builds() {
        let mut d = stock();
        let registered = Car { purchase: true, lift: 0.501, ..d.car };
        assert!(d.refresh(&[registered], 20));
        assert_eq!(d.car, registered);
        assert_eq!(d.dress_at, u64::MAX);
        let built = Car { build: 9, ..registered };
        assert!(d.refresh(&[built], 30));
        assert_eq!(d.dress_at, 30);
        let newer = Car { build: 10, ..built };
        assert!(d.refresh(&[newer], 40)); // no parts applied yet
        assert_eq!(d.car, newer);
        assert_eq!(d.handle, [3, 7]);
        d.dress_at = u64::MAX;
        assert!(d.refresh(&[newer], 50));
        assert_eq!(d.dress_at, u64::MAX);
        for other in [registered, built, Car { guid: [2; 4], ..newer },
            Car { spec: 3, ..newer }, Car { model: 5, ..newer }]
        {
            assert!(!d.refresh(&[other], 60));
        }
        assert!(!d.refresh(&[], 70));
    }

    #[test]
    fn only_an_unavailable_snapshot_gets_one_retry_without_new_spawns() {
        let mut g = Gallery::default();
        let mut d = stock();
        g.snapshot(Some(vec![d.car]), 0, 6);
        g.snapshot(None, 8000, 6);
        assert!(g.hold_displays && g.cars.is_empty());
        assert_eq!(g.refresh_at, 9000);
        g.snapshot(None, 9000, 6);
        assert!(!g.hold_displays && !d.refresh(&g.cars, 9000));
        g.snapshot(Some(vec![d.car]), 10000, 6);
        g.snapshot(None, 18000, 6);
        g.snapshot(Some(vec![d.car]), 19000, 6);
        assert!(!g.hold_displays && d.refresh(&g.cars, 19000));
        g.snapshot(Some(Vec::new()), 27000, 6);
        assert!(!g.hold_displays && !d.refresh(&g.cars, 27000));
    }

    #[test]
    fn changing_save_player_or_inventory_cancels_the_hold() {
        let owner = (1, [2, 3], 4);
        for next in [(2, [2, 3], 4), (1, [2, 5], 4), (1, [2, 3], 6)] {
            let mut g = Gallery::default();
            assert!(!g.change_owner(owner));
            g.displays[0] = Some(stock());
            g.snapshot(Some(vec![stock().car]), 0, 6);
            g.snapshot(None, 8000, 6);
            assert!(!g.change_owner(owner) && g.hold_displays);
            assert!(g.change_owner(next));
            assert!(!g.hold_displays && g.cars.is_empty());
            assert_eq!(g.refresh_at, 0);
        }
    }

    #[test]
    fn grounding_keeps_the_display_on_its_own_platform() {
        let pad = [5., -6., 14.158, 121.];
        assert!(on_pad(pad,0.55,[5.,-6.,14.66]));
        assert!(!on_pad(pad,0.55,[5.,-6.,14.60]));
        assert!(!on_pad(pad,0.55,[5.,-6.,5.60]));
        assert!(!on_pad(pad,0.55,[6.,-6.,14.66]));
        assert!(!on_pad(pad,0.55,[5.,-6.,f32::NAN]));
    }

    #[test]
    fn rotating_envelope_rejects_oversize_and_off_centre_models() {
        assert_eq!(fit(([-1.12, -2.5, -0.41], [1.12, 2.25, 1.0])), Some(0.41));
        for bad in [
            ([-1.26, -5.2, -0.35], [1.26, 5.0, 2.1]),
            ([-1.10, -0.9, -0.4], [1.10, 4.1, 1.1]),
            ([-0.4, -1.2, -0.3], [0.4, 1.4, 1.3]),
            ([-1.0, -2.1, f32::NAN], [1.0, 2.0, 1.1]),
        ] {
            assert!(fit(bad).is_none());
        }
        assert!(same_pad([0., 1., 2., 359.], [0., 1., 2., 1.]));
        assert!(!same_pad([0., 1., 2., 3.], [0., 1., 3., 3.]));
    }

    #[test]
    fn only_real_parked_cars_with_matching_slots_supply_previews() {
        let item = shop::Item {
            id: 0x66a6_0ae5,
            guid: [0x8000_0000, 0, 3, 4],
            slot: shop::VEHICLE_SLOTS[0],
            count: 1,
            parent: [2; 4],
        };
        let mut data = [0; 14];
        data[0] = 1;
        data[1] = u64::from(item.slot) << 32;
        data[2] = 3 << 32;
        data[4] = (0x70 << 32) | 77;
        data[5] = 90;
        assert_eq!(player_record(item, 90, &data), Some(false));
        data[4] = (0x860 << 32) | 77;
        assert_eq!(player_record(item, 90, &data), None);
        data[4] = 0x60 << 32;
        assert_eq!(player_record(item, 90, &data), None);
        data[2] = u64::from(item.guid[3] ^ 0x5bd1_e995) << 32;
        assert_eq!(player_record(item, 90, &data), Some(true));
        data[1] = 0;
        assert_eq!(player_record(item, 90, &data), None);
    }

    #[test]
    fn one_guid_cannot_fill_multiple_pads() {
        let a = Car { guid: [1; 4], spec: 1, model: 2, build: 0, purchase: true, lift: 0.5 };
        let b = Car { guid: [2; 4], ..a };
        let c = Car { guid: [3; 4], model: 3, spec: 4, purchase: false, ..a };
        assert_eq!(preferred(vec![c, b, a, a]), vec![a, c, b]);
    }

    #[test]
    fn appearance_requires_matching_kit_and_only_offered_additions() {
        let look = Look { kit: [5, 6], items: vec![0, 9, 10, 10, 11, 12], plate: *b"AW4  17K" };
        assert!(valid_plate(&look.plate));
        assert!(!valid_plate(&[0; 8]));
        assert_eq!(additions(&look, [5, 7], &[9], &[9, 10]), None);
        assert_eq!(additions(&look, look.kit, &[], &[9, 10]), None);
        assert_eq!(additions(&look, look.kit, &[9, 18], &[9, 10, 11]), Some(vec![10, 11]));
    }
}
