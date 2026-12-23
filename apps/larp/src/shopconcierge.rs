//! Mina's private office. The script thread checks inventory and time. The room
//! maker receives only a venue and a guest, never a saved entity handle.
use crate::shopcircle::{self, Circle};
use crate::shopclock::Clock;
use crate::shopmoney::money;
use crate::shoprooms::{gallery, rides, social, yacht};
use crate::{modsave, shopentry, shopisland};
use larp_hle::settings::shop::{self as menu, Detail, Live};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

// Identity is session-local. Reloading never revives an old button or ped.
fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(2);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

const OFFICE: u32 = 0x5043_0000;
const EVENTS: u32 = OFFICE + 1;
const CONTACTS: u32 = OFFICE + 2;
const SALES: u32 = OFFICE + 3;
const CAR: u32 = OFFICE + 4;
const HOUSE: u32 = OFFICE + 5;
const SHOW: u32 = OFFICE + 6;
const TERRACE: u32 = OFFICE + 7;
const BOAT: u32 = OFFICE + 8;
const END: u32 = OFFICE + 9;
const INVITE: u32 = OFFICE + 10;
const BID: u32 = OFFICE + 14;
const PAGES: [&str; 4] = ["Mina Park", "Host an event", "Guest list", "Private sales"];
const LOTS: [(u32, &str); 3] = [
    (0x66a6_0ae5, "Banshee"),
    (0x2c9f_e006, "Comet S2"),
    (0x31cd_4faf, "Thrax"),
];
const BIDS: [u32; 3] = [75, 85, 95];

pub(crate) fn guest_name(index: usize) -> &'static str {
    shopcircle::name(index)
}
pub(crate) fn is_ours(key: u32) -> bool {
    (OFFICE..BID + 3).contains(&key)
}
fn label(key: u32) -> &'static str {
    match key {
        OFFICE..=SALES => PAGES[(key - OFFICE) as usize],
        CAR => "Car at my door",
        HOUSE => "House party",
        SHOW => "Car show",
        TERRACE => "Island reception",
        BOAT => "Yacht party",
        END => "Send everyone home",
        INVITE..BID => guest_name((key - INVITE) as usize),
        _ => ["Opening bid", "Raise", "Final offer"][(key - BID) as usize],
    }
}
pub(crate) fn rows() -> Vec<menu::Entry> {
    (OFFICE..BID + 3)
        .map(|key| menu::Entry {
            key,
            name: label(key).into(),
        })
        .collect()
}
pub(crate) fn detail(key: u32) -> Option<Detail> {
    if !is_ours(key) {
        return None;
    }
    let about = match key {
        OFFICE => {
            "Your personal assistant. I can have a car waiting outside your home. Set a destination first."
        }
        EVENTS => {
            "Choose a guest, then book one venue until 6 AM. Walk up to your guest to make the introduction."
        }
        CONTACTS => "People remember who showed up. So do I. Pick a name before you book.",
        SALES => {
            "Leon negotiates on storefronts. Vera sells one car a day. Meet them in person first."
        }
        _ => "",
    };
    let parent = match key {
        OFFICE..=SALES => None,
        CAR => Some(OFFICE),
        HOUSE..=END => Some(EVENTS),
        INVITE..BID => Some(CONTACTS),
        _ => Some(SALES),
    };
    Some(Detail {
        key,
        group: "Private office".into(),
        icon: ' ',
        about: about.into(),
        picture: None,
        picture2: None,
        parent,
        name: Some(label(key).into()),
    })
}
pub(crate) fn loading() -> Vec<(u32, Live)> {
    rows()
        .into_iter()
        .map(|r| {
            (
                r.key,
                Live {
                    disabled: true,
                    price: Some("Loading".into()),
                    button: Some(r.name),
                    ..Live::default()
                },
            )
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Gathering {
    venue: u32,
    start: i64,
    dawn: i64,
    greeted: bool,
}
#[derive(Clone, Copy, Debug, Default)]
struct Desk {
    circle: Circle,
    party: Option<Gathering>,
    event_id: u64,
    offer_id: u32,
    booked_at: Option<std::time::Instant>,
    // Never resume actors before this save's first inventory read.
    verified: bool,
    won_day: Option<i64>,
    quote: Option<Lot>,
}
static STATE: Mutex<Option<Desk>> = Mutex::new(None);
/// No menu, native, property or other subsystem calls while this lock is held.
fn with_desk<R>(f: impl FnOnce(&mut Desk) -> R) -> R {
    let mut lock = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(lock.get_or_insert_with(Desk::default))
}
fn dawn(clock: &Clock) -> Option<i64> {
    if clock.epoch <= 0 || !(0..24).contains(&clock.hours) || !(0..60).contains(&clock.minutes) {
        return None;
    }
    let elapsed =
        (clock.hours - 6).rem_euclid(24) * 3600 + clock.minutes * 60 + clock.epoch.rem_euclid(60);
    Some(clock.epoch + 86400 - elapsed)
}
fn venue_name(venue: u32) -> &'static str {
    if venue == gallery::KEY {
        "Motor Gallery"
    } else if venue == shopisland::KEY {
        "Panda Key"
    } else if let Some(y) = yacht::yacht_of(venue) {
        y.name
    } else {
        shopentry::WAYS
            .iter()
            .find(|w| w.key == venue)
            .map_or("your home", |w| w.name)
    }
}
impl Desk {
    // Only the selected guest and venue have a booking. All other choices
    // stay disabled until the host ends this event or the clock reaches dawn.
    fn booking(&self, key: u32) -> Option<&'static str> {
        let party = self.party?;
        let venue = match party.venue {
            gallery::KEY => SHOW,
            shopisland::KEY => TERRACE,
            k if yacht::yacht_of(k).is_some() => BOAT,
            _ => HOUSE,
        };
        Some(if key == venue || key == INVITE + self.circle.guest() as u32 {
            "Booked"
        } else {
            "Next event"
        })
    }

    fn quote(&mut self, lot: Option<Lot>) {
        if self.quote != lot {
            self.quote = lot;
            self.offer_id = if lot.is_some() {
                (next_id() as u32).max(2)
            } else {
                0
            };
        }
    }
    fn accepts(&self, lot: Lot, id: u32) -> bool {
        id > 1 && self.offer_id == id && self.quote == Some(lot)
    }
    fn save(&self) -> Vec<String> {
        let mut lines = vec![self.circle.save_line()];
        if let Some(p) = self.party {
            lines.push(format!(
                "party 1 {:08x} {} {} {}",
                p.venue,
                p.start,
                p.dawn,
                u8::from(p.greeted)
            ));
        }
        if let Some(day) = self.won_day {
            lines.push(format!("auction 1 {day}"));
        }
        lines
    }
    fn read(lines: &[String]) -> Self {
        let Some(circle) = Circle::validated(lines) else {
            return Self::default();
        };
        let mut parties = modsave::tagged(lines, "party");
        let party = parties.next().and_then(|w| {
            let ["1", venue, start, end, met] = w.as_slice() else {
                return None;
            };
            let venue = u32::from_str_radix(venue, 16).ok()?;
            let start = start.parse::<i64>().ok()?;
            let dawn = end.parse::<i64>().ok()?;
            let greeted = match *met {
                "1" => true,
                "0" => false,
                _ => return None,
            };
            if start <= 0 || dawn <= start || dawn - start > 86400 || parties.next().is_some() {
                return None;
            }
            if greeted && circle.last_venue(circle.guest()) != venue {
                return None;
            }
            if venue != gallery::KEY
                && venue != shopisland::KEY
                && yacht::yacht_of(venue).is_none()
                && !social::available(venue)
            {
                return None;
            }
            Some(Gathering {
                venue,
                start,
                dawn,
                greeted,
            })
        });
        let mut wins = modsave::tagged(lines, "auction");
        let won_day = wins.next().and_then(|w| match w.as_slice() {
            ["1", d] if circle.auction_open() && circle.wins() > 0 && wins.next().is_none() => {
                d.parse::<i64>().ok().filter(|v| *v >= 0)
            }
            _ => None,
        });
        Self {
            party,
            event_id: if party.is_some() { next_id() } else { 0 },
            circle,
            won_day,
            ..Self::default()
        }
    }
    fn greet(&mut self, venue: u32, guest: usize) -> bool {
        let Some(p) = self.party.as_mut() else {
            return false;
        };
        if !self.verified || p.venue != venue || p.greeted || !self.circle.meet(guest, venue) {
            return false;
        }
        p.greeted = true;
        true
    }
    fn expire(&mut self, epoch: i64) -> bool {
        if self
            .party
            .is_some_and(|p| epoch >= p.dawn || epoch < p.start)
        {
            self.party = None;
            true
        } else {
            false
        }
    }
}
pub(crate) fn save_lines() -> Vec<String> {
    with_desk(|d| d.save())
}
pub(crate) fn restore(lines: &[String]) {
    let next = Desk::read(lines);
    with_desk(|d| *d = next);
}
/// # Safety
/// Read only on the room maker's script thread, after the visit throttle.
pub(crate) unsafe fn event(image: usize) -> Option<(u32, usize)> {
    if !modsave::ready() || event_id() == 0 {
        return None;
    }
    // SAFETY: called from the active room maker. Don't wait for the next
    // phone refresh to end a booking after sleeping through sunrise.
    let now = unsafe { crate::shopclock::epoch(image) };
    with_desk(|d| {
        if d.expire(now) {
            tracing::info!("private office: event ended at dawn or after a clock reset");
        }
        d.party
            .filter(|_| d.verified)
            .map(|p| (p.venue, d.circle.guest()))
    })
}
pub(crate) fn event_id() -> u64 {
    with_desk(|d| {
        if d.party.is_some() && d.verified {
            d.event_id
        } else {
            0
        }
    })
}

pub(crate) fn met(venue: u32, guest: usize, id: u64) {
    if !modsave::ready() {
        return;
    }
    let Some(circle) =
        with_desk(|d| (id != 0 && d.event_id == id && d.greet(venue, guest)).then_some(d.circle))
    else {
        return;
    };
    let line = circle.reception(guest);
    tracing::info!(
        "private office: met {} at {venue:08x}. {line} {}",
        guest_name(guest),
        circle.standing()
    );
    menu::status(line);
}
fn percent(price: u32, rate: u32) -> u32 {
    (u64::from(price) * u64::from(rate)).div_ceil(100) as u32
}
pub(crate) fn deal(price: u32) -> u32 {
    percent(price, 100 - with_desk(|d| d.circle.discount()))
}

// The quote remembers its day, list price and save. Revalidate all three
// before charging, and carry the receipt through the normal garage path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lot {
    day: i64,
    car: u32,
    list: u32,
    generation: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Bid {
    pub(crate) car: u32,
    pub(crate) price: u32,
    lot: Lot,
}
fn daily(day: i64) -> (u32, &'static str) {
    LOTS[day.rem_euclid(LOTS.len() as i64) as usize]
}
fn lot(clock: &Clock) -> Option<Lot> {
    let day = dawn(clock)?.div_euclid(86400);
    let car = daily(day).0;
    let list = u32::try_from(menu::price(car)?).ok()?;
    (list > 0 && !menu::free()).then_some(Lot {
        day,
        car,
        list,
        generation: modsave::generation(),
    })
}
impl Lot {
    fn reserve(self) -> u32 {
        [85, 75, 95, 85, 95][self.day.rem_euclid(5) as usize]
    }
    fn belongs_to(self, ready: bool, generation: u64) -> bool {
        ready && self.generation == generation
    }
    fn bid(self, index: usize) -> Result<Bid, &'static str> {
        let rate = *BIDS.get(index).ok_or("Invalid bid.")?;
        if rate < self.reserve() {
            return Err("Dane bid higher. Raise your offer or walk away. No charge.");
        }
        Ok(Bid {
            car: self.car,
            price: percent(self.list, rate),
            lot: self,
        })
    }
}
impl Bid {
    pub(crate) fn current_save(self) -> bool {
        self.lot.belongs_to(modsave::ready(), modsave::generation())
    }
    pub(crate) fn valid_for(self, key: u32, list: u32) -> bool {
        self.car == key
            && self.lot.car == key
            && self.lot.list == list
            && self.price > 0
            && self.price <= list
            && self.lot.generation == modsave::generation()
            && modsave::ready()
            && with_desk(|d| {
                d.quote == Some(self.lot)
                    && d.circle.auction_open()
                    && d.won_day != Some(self.lot.day)
            })
    }
}
pub(crate) fn settled(bid: Bid) {
    if !modsave::ready() || bid.lot.generation != modsave::generation() {
        return;
    }
    with_desk(|d| {
        if d.won_day != Some(bid.lot.day) && d.circle.auction_open() {
            d.circle.win();
            d.won_day = Some(bid.lot.day);
            d.quote(None);
        }
    });
    tracing::info!("private sale: settled {:08x} for {}", bid.car, bid.price);
}
fn home() -> Option<u32> {
    shopentry::inside_home().filter(|k| social::available(*k) && shopentry::owned(*k))
}
fn boat() -> Option<u32> {
    yacht::YACHTS
        .iter()
        .map(|y| y.key)
        .find(|&k| yacht::party_yacht(k).is_some())
}
fn location(key: u32) -> Result<u32, &'static str> {
    match key {
        HOUSE => home().ok_or("Go inside a home you own first."),
        SHOW => shopentry::owned(gallery::KEY)
            .then_some(gallery::KEY)
            .ok_or("Buy the Motor Gallery first."),
        TERRACE => shopisland::has(shopisland::MANSION)
            .then_some(shopisland::KEY)
            .ok_or("Build the island mansion first."),
        BOAT => boat().ok_or("Request your yacht from My Vehicles first."),
        _ => Err("Select a venue."),
    }
}
/// # Safety
/// Run only on the purchase thread with the loaded game image.
pub(crate) unsafe fn act(image: usize, key: u32, offer: u32) -> Option<Bid> {
    if !modsave::ready() || !with_desk(|d| d.verified) {
        menu::status("Mina is checking your file. Try again in a moment.");
        return None;
    }
    // SAFETY: by contract.
    let clock = unsafe { crate::shopclock::now(image) };
    let Some(end) = dawn(&clock) else {
        menu::status("Wait for the game clock to start.");
        return None;
    };
    with_desk(|d| d.expire(clock.epoch));
    let result: String = match key {
        CAR => {
            rides::reserve();
            return None;
        }
        INVITE..BID => with_desk(|d| {
            if d.party.is_some() {
                return "End the current event before changing guests.".into();
            }
            let i = (key - INVITE) as usize;
            match d.circle.invite(i) {
                Ok(()) => format!(
                    "{} is on the list. Choose a venue under Host an event.",
                    guest_name(i)
                ),
                Err(reason) => reason.into(),
            }
        }),
        HOUSE..=BOAT => match location(key) {
            Err(reason) => reason.into(),
            Ok(venue) => {
                let guest = with_desk(|d| {
                    if d.party.is_some() {
                        return None;
                    }
                    d.event_id = next_id();
                    d.booked_at = Some(std::time::Instant::now());
                    d.party = Some(Gathering {
                        venue,
                        start: clock.epoch,
                        dawn: end,
                        greeted: false,
                    });
                    Some(d.circle.guest())
                });
                match guest {
                    Some(i) => format!(
                        "{} will meet you at {}. Last call at 6 AM.",
                        guest_name(i),
                        venue_name(venue)
                    ),
                    None => "You already have an event booked.".into(),
                }
            }
        },
        END => {
            // A double tap on a venue must not dismiss the guests when the
            // phone rebuilds the enabled rows and moves End to the top.
            with_desk(|d| match d.party {
                None => "No event is booked.".into(),
                Some(_)
                    if d.booked_at
                        .is_some_and(|at| at.elapsed().as_millis() < 1500) =>
                {
                    "Mina is confirming the booking.".into()
                }
                Some(_) => {
                    d.party = None;
                    "Mina has sent everyone home.".into()
                }
            })
        }
        k if (BID..BID + 3).contains(&k) => {
            let quote = lot(&clock);
            let desk = with_desk(|d| *d);
            match quote {
                Some(q)
                    if desk.accepts(q, offer)
                        && desk.won_day != Some(q.day)
                        && desk.circle.auction_open() =>
                {
                    let index = (key - BID) as usize;
                    let shown = menu::live(key);
                    let price = money(i64::from(percent(q.list, BIDS[index])));
                    if shown.disabled || shown.price.as_ref() != Some(&price) {
                        "The offer changed. Check Private sales again.".into()
                    } else {
                        match q.bid(index) {
                            Ok(bid) => return Some(bid),
                            Err(reason) => reason.into(),
                        }
                    }
                }
                _ => "This sale isn't open. Check Private sales.".into(),
            }
        }
        _ => return None,
    };
    tracing::info!("private office: {key:08x} {result}");
    menu::status(result);
    None
}

fn page(chip: &str, lines: Vec<String>, links: Vec<(u32, String)>) -> Live {
    Live {
        disabled: true,
        price: Some(chip.into()),
        lines,
        links,
        ..Live::default()
    }
}
fn action(key: u32, lock: Option<&str>, price: Option<String>) -> (u32, Live) {
    (
        key,
        Live {
            disabled: lock.is_some(),
            button: Some(label(key).into()),
            tag: lock.map(str::to_owned),
            price: Some(price.unwrap_or_else(|| "No charge".into())),
            ..Live::default()
        },
    )
}
pub(crate) fn refresh(
    clock: &Clock,
    balance: i64,
    owned: &[u32],
    homes: &[u32],
    stores: &[(u32, bool, u32)],
    view: Option<&crate::shopempire::View>,
) -> Vec<(u32, Live)> {
    if dawn(clock).is_none() {
        return loading();
    }
    let residences = owned.iter().filter(|k| homes.contains(k)).count();
    let cars = owned
        .iter()
        .filter(|&&k| crate::shopvalet::vehicle_model(k).is_some() && yacht::yacht_of(k).is_none())
        .count();
    let firms = stores.iter().filter(|s| s.1).count();
    let takings = stores.iter().filter(|s| s.1).map(|s| i64::from(s.2)).sum();
    let quote = lot(clock);
    let mansion = shopisland::has(shopisland::MANSION);
    let (d, ended, first) = with_desk(|d| {
        let first = !d.verified;
        d.circle.observe(
            balance.max(0) as u64,
            residences,
            firms + view.map_or(0, |v| v.owned),
            cars,
        );
        let ended = d.expire(clock.epoch);
        if d.party.is_some_and(|p| {
            if p.venue == shopisland::KEY {
                !mansion
            } else {
                !owned.contains(&p.venue)
            }
        }) {
            d.party = None;
        }
        d.verified = true;
        d.quote(quote.filter(|q| d.circle.auction_open() && d.won_day != Some(q.day)));
        (*d, ended, first)
    });
    if first {
        tracing::info!(
            "private office: {residences} homes, {firms} stores, {cars} vehicles. {}",
            d.circle.standing()
        );
    }
    if ended {
        tracing::info!("private office: event ended at dawn or after a clock reset");
    }
    let guest = d.circle.guest();
    let event = match d.party {
        None => format!("Next guest: {}. Choose a venue.", guest_name(guest)),
        Some(p) => format!(
            "{} at {} until 6 AM.",
            guest_name(guest),
            venue_name(p.venue)
        ),
    };
    let mut office = vec![
        d.circle.standing(),
        format!("{firms} stores. {} waiting for deposit.", money(takings)),
        event.clone(),
    ];
    let mut links = vec![
        (CONTACTS, "Choose a guest".into()),
        (EVENTS, "Manage events".into()),
        (SALES, "Private sales".into()),
    ];
    if let Some(v) = view.filter(|v| v.owned > 0) {
        office.push(format!(
            "{} in stock. {} owed. {} earned.",
            money(v.value),
            money(v.owed),
            money(v.earned)
        ));
        if let Some((i, op)) = v
            .ops
            .iter()
            .enumerate()
            .find(|(_, op)| op.owned && op.supplies <= op.supply_cap / 5)
        {
            let name = crate::shopempire::OPS
                .get(i)
                .map_or("An operation", |x| x.name);
            office.push(format!("{name} is low on supplies."));
            links.insert(0, (op.key, "Order supplies".into()));
        }
        links.push((v.summary, "Review operations".into()));
    }
    links.extend([
        (rides::CAR, "Chauffeur".into()),
        (rides::AIR, "Helicopter pickup".into()),
    ]);
    if mansion {
        links.push((shopisland::KEY, "Panda Key".into()));
    }
    let inside = home().is_some();
    let mut out = vec![
        (OFFICE, page("On call", office, links)),
        action(CAR, (!inside).then_some("At home"), None),
    ];
    let mut plans = vec![event];
    if let Some(p) = d.party {
        plans.push(if p.greeted {
            d.circle.reception(guest)
        } else {
            "Find your guest for an introduction.".into()
        });
    } else {
        plans.push("Host at home, at your Motor Gallery, at the island mansion or aboard a delivered yacht.".into());
    }
    out.push((
        EVENTS,
        page(
            if d.party.is_some() { "Booked" } else { "Open" },
            plans,
            vec![(CONTACTS, "Guest list".into())],
        ),
    ));
    for (key, missing) in [
        (HOUSE, (!inside).then_some("Go inside")),
        (
            SHOW,
            (!owned.contains(&gallery::KEY)).then_some("Need gallery"),
        ),
        (TERRACE, (!mansion).then_some("Need mansion")),
        (BOAT, boat().is_none().then_some("Call yacht")),
    ] {
        out.push(action(
            key,
            d.booking(key).or(missing),
            None,
        ));
    }
    out.push(action(END, d.party.is_none().then_some("No event"), None));
    let mut contacts = vec![d.circle.standing()];
    for i in 0..4 {
        contacts.push(format!("{}. {}", guest_name(i), d.circle.contact(i)));
        let lock = if !d.circle.can_invite(i) {
            Some("Locked")
        } else {
            d.booking(INVITE + i as u32)
        };
        // Keep enabled indexes stable when a different guest is selected.
        out.push(action(
            INVITE + i as u32,
            lock,
            (i == guest).then(|| "Selected".into()),
        ));
    }
    out.push((
        CONTACTS,
        page("Contacts", contacts, vec![(EVENTS, "Host an event".into())]),
    ));
    let mut offers = vec![];
    let mut sales = vec![(CONTACTS, "Guest list".into())];
    if d.circle.discount() > 0 {
        offers.push(format!(
            "Leon's rate applies automatically. {}% off unowned storefronts.",
            d.circle.discount()
        ));
        if let Some(b) = crate::business::BUSINESSES
            .iter()
            .find(|b| stores.iter().any(|s| s.0 == b.key && !s.1))
        {
            sales.push((b.key, format!("View {}", b.name)));
        }
    }
    let reason = if let Some(q) = d.quote {
        offers.push(format!("{}. List price {}. A winning bid buys the car immediately. You'll need a free garage space.",daily(q.day).1,money(i64::from(q.list))));
        offers.push(if d.circle.visits(3) > 0 {
            format!(
                "Dane let his offer slip. {} wins today's car.",
                money(i64::from(percent(q.list, q.reserve())))
            )
        } else {
            "Beat Dane's offer by 6 AM. Losing bids cost nothing.".into()
        });
        None
    } else if !d.circle.auction_open() {
        Some("Meet Vera")
    } else if quote.is_none() {
        Some("No price")
    } else {
        offers.push("Sold. The next car arrives at 6 AM.".into());
        Some("Sold")
    };
    out.push((
        SALES,
        page(
            if d.quote.is_some() {
                "Bidding"
            } else {
                "Terms"
            },
            offers,
            sales,
        ),
    ));
    for (i, p) in BIDS.iter().enumerate() {
        let (key, mut row) = action(
            BID + i as u32,
            reason,
            d.quote.map(|q| money(i64::from(percent(q.list, *p)))),
        );
        row.offer_id = d.offer_id;
        out.push((key, row));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn clock(epoch: i64, hours: i64, minutes: i64) -> Clock {
        Clock {
            epoch,
            hours,
            minutes,
            day: 1,
        }
    }
    #[test]
    fn crossing_midnight_keeps_the_booking_until_six() {
        let tonight = clock(86400 + 23 * 3600, 23, 0);
        let sunrise = 2 * 86400 + 6 * 3600;
        assert_eq!(dawn(&tonight), Some(sunrise));
        assert_eq!(dawn(&clock(sunrise - 1, 5, 59)), Some(sunrise));
        assert_eq!(dawn(&clock(sunrise, 6, 0)), Some(sunrise + 86400));
        let mut d = Desk {
            party: Some(Gathering {
                venue: gallery::KEY,
                start: tonight.epoch,
                dawn: sunrise,
                greeted: false,
            }),
            verified: true,
            ..Desk::default()
        };
        assert_eq!(d.booking(SHOW), Some("Booked"));
        assert_eq!(d.booking(TERRACE), Some("Next event"));
        assert_eq!(d.booking(INVITE), Some("Booked"));
        assert_eq!(d.booking(INVITE + 1), Some("Next event"));
        assert!(!d.expire(sunrise - 1));
        assert!(!d.greet(shopisland::KEY, 0));
        assert!(!d.greet(gallery::KEY, 2));
        assert!(d.greet(gallery::KEY, 0));
        assert!(!d.greet(gallery::KEY, 0));
        let mut restored = Desk::read(&d.save());
        assert!(!restored.verified);
        restored.verified = true;
        assert!(!restored.greet(gallery::KEY, 0));
        assert_eq!(restored.circle.visits(0), 1);
        assert!(restored.expire(sunrise));
        assert!(restored.party.is_none());
        assert_eq!(restored.booking(SHOW), None);
        assert_eq!(restored.booking(INVITE), None);
        assert!(d.expire(tonight.epoch - 1));
    }
    #[test]
    fn invalid_and_duplicate_events_do_not_resume() {
        let record = "party 1 504d4701 200 300 0".to_string();
        let valid = Circle::default().save_line();
        assert!(Desk::read(std::slice::from_ref(&record)).party.is_none());
        assert!(Desk::read(&[record.clone(), valid.clone()]).party.is_some());
        assert!(
            Desk::read(&[record.clone(), valid.clone(), valid.clone()])
                .party
                .is_none()
        );
        assert!(
            Desk::read(&[record.clone(), record, valid.clone()])
                .party
                .is_none()
        );
        for bad in [
            "party 1 504d4701 200 90000 1",
            "party 1 504d4701 -1 33 0",
            "party 1 22222222 20 50 0",
            "party 1 504d4701 300 200 0",
        ] {
            assert!(
                Desk::read(&[bad.to_string(), valid.clone()])
                    .party
                    .is_none()
            );
        }
    }
    #[test]
    fn offers_expire_on_a_new_car_or_save_even_when_prices_match() {
        let mut d = Desk::default();
        let q = Lot {
            day: 1,
            car: daily(1).0,
            list: 50_000,
            generation: 2,
        };
        d.quote(Some(q));
        let id = d.offer_id;
        assert!(q.belongs_to(true, 2));
        assert!(!q.belongs_to(false, 2));
        assert!(!q.belongs_to(true, 3));
        d.quote(Some(q));
        assert!(d.accepts(q, id));
        assert!(!d.accepts(q, 0));
        let tomorrow = Lot {
            day: 2,
            car: daily(2).0,
            ..q
        };
        d.quote(Some(tomorrow));
        assert!(!d.accepts(tomorrow, id));
        let second = d.offer_id;
        let other = Lot {
            generation: 3,
            ..tomorrow
        };
        d.quote(Some(other));
        assert!(!d.accepts(other, second));
        d.quote(None);
        assert!(!d.accepts(other, d.offer_id));
    }
    #[test]
    fn rate_is_safe_at_the_config_limits() {
        assert_eq!(percent(0, 95), 0);
        assert_eq!(percent(u32::MAX, 100), u32::MAX);
        assert_eq!(percent(1, 85), 1);
        assert_eq!(percent(100000, 85), 85000);
    }
    #[test]
    fn losing_bids_have_no_receipt_and_a_win_survives_reload() {
        let q = Lot {
            day: 2,
            car: daily(2).0,
            list: 200000,
            generation: 0,
        };
        assert!(q.bid(0).is_err());
        assert!(q.bid(1).is_err());
        assert!(q.bid(3).is_err());
        assert_eq!(q.bid(2).unwrap().price, 190000);
        let mut d = Desk::default();
        d.circle.observe(10_000_000, 3, 1, 1);
        d.circle.invite(2).unwrap();
        assert!(d.circle.meet(2, gallery::KEY));
        d.circle.win();
        d.won_day = Some(q.day);
        d.quote = Some(q);
        let restored = Desk::read(&d.save());
        assert_eq!(restored.circle, d.circle);
        assert_eq!(restored.won_day, d.won_day);
        assert!(restored.quote.is_none());
    }
    #[test]
    fn office_actions_never_present_an_unpriced_buy_button() {
        let entries = rows();
        assert_eq!(entries.len(), 17);
        assert_eq!(
            entries
                .iter()
                .filter(|e| detail(e.key).unwrap().parent.is_none())
                .count(),
            4
        );
        for (key, l) in loading() {
            assert!(l.disabled);
            let d = detail(key).unwrap();
            assert_eq!(d.group, "Private office");
            assert!(
                d.parent
                    .is_none_or(|parent| (OFFICE..=SALES).contains(&parent))
            );
            assert!(crate::shopvalet::vehicle_model(key).is_none());
        }
    }
}
