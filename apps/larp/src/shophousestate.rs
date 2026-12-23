//! What happens to the player's own house, step by step, without any call of
//! the game. shophouse.rs carries the steps out. The tests stand in for the
//! game and stop it at every point.
use super::super::plots::Point;
use std::sync::Arc;

/// The preview is offered this near to the middle of a plot. The surveys
/// reach 80 to 100 m to each side. The place to see a house from was up to
/// 91 m away for the houses of the tests.
pub const OFFER: f32 = 100.;
/// A preview goes when the player is this far from both its door and the
/// middle of the plot.
const LEFT: f32 = 120.;
/// It is inspected only with the player within 70 m (shopmansionhome.rs).
const NEAR: f32 = 65.;
/// An owned house is made from here on, as the villa of shopislandclear.rs,
/// and stays up to there.
const BUILT: f32 = super::super::plots::HOUSE_BUILT;
pub const SHOWN: f32 = super::super::plots::HOUSE_SHOWN;
/// During a mission it goes once the player is this far away.
const MISSION: f32 = 100.;
/// Until the next try after a full table or a house that failed.
const RETRY: u64 = 5_000;
/// An owned house that failed this often waits for the player: until they come
/// back or hold the button at its plot.
const TRIES: u32 = 3;
/// How long a reason stands before the prompt comes back.
const READ: u64 = 6_000;
/// The game takes the money of a save a moment before it writes the file
/// (modsave.rs). So long after the last dollar moved a save still tells about
/// the payment, for the money of a moment that no sample of modsave.rs has.
const SEAL: u64 = 10_000;
/// How long a line about a load stands.
const NEWS: u64 = 12_000;

const BLOCKED: &str = "A vehicle is in the way. Move it first.";
const PAYING: &str = "Paying for the home.";
const TO_BUY: &str = "Open PandaMart on your phone to buy this home.";
const TO_CHANGE: &str = "Open PandaMart on your phone to change your home.";
const NO_PHONE: &str = "This home cannot be bought. PandaMart cannot open on your phone.";
const OWNED: &str = "You already own a home on a plot.";
const COMING: &str = "Your money is still coming back. Try again later.";
const POLICE: &str = "Lose the police first.";
const BUSY: &str = "Finish the mission first.";
const DRIVING: &str = "Get out of the vehicle first.";
pub const FULL: &str = "Not enough space here. Come back later.";
const REBUILD: &str = "Hold Y   Build your home again";
const BUILDING: &str = "Building your home.";
/// It has no room in single parts. In a session that wants no models, and in one
/// that can make none.
pub const TOO_LARGE: &str = "Your home is too large for single parts. It is still yours. Set drawn_home_whole_floors to 1 in pandamart.ini and restart the game.";
pub const UPDATE: &str = "Your home could not be built. It is still yours. Update PandaMart to get it back.";
/// It stands of single parts for this visit, and there was no room for all.
const LESS: &str = "Some furniture is missing for now.";
/// The lines at a preview that are true for as long as they show, and are told
/// anew in time (shophud.rs).
pub(crate) const STAND: [&str; 9] = [TO_BUY, TO_CHANGE, NO_PHONE, OWNED, UNREAD, COMING, POLICE, BUSY, DRIVING];
pub const UNREAD: &str = "This save holds a home that needs a newer PandaMart.";
/// The game crashed twice on the way to a house, and nobody has asked for this
/// one yet.
pub const CLOSED: &str = "The game closed while your home was being built. It is still yours. Hold Y at its plot to build it.";
/// The last try of an owned house failed.
pub const NOT_BUILT: &str = "Your home could not be built. It is still yours. Hold Y at its plot to try again.";

/// What the game answers.
pub trait World {
    /// One payment of one price, from the page on the phone (slip.rs).
    type Slip;
    /// A visit or a preview begins, with all the tries the world has for a
    /// house. `asked`: the player held the button for it.
    fn begin(&mut self, asked: bool);
    /// Asks for a house and goes on asking until it answers. `tight` takes the
    /// objects the game has left now and not those of an empty street.
    fn plan(&mut self, what: &What, tight: bool) -> Option<Result<Arc<Design>, String>>;
    /// Has a planned house made. A preview does not go over a vehicle.
    fn raise(&mut self, design: &Arc<Design>, preview: bool) -> Raise;
    /// Whether a vehicle stands on the ground of a house.
    fn blocked(&mut self, design: &Design) -> bool;
    fn work(&mut self) -> Work;
    fn remove(&mut self);
    /// All the money the player has.
    fn cash(&mut self) -> i64;
    /// A press on "Buy" on the page of this plot, at just this price. It is gone
    /// afterwards.
    fn slip(&mut self, plot: &str, price: u32) -> Option<Self::Slip>;
    /// Takes the price that stands on the slip. The ticket of the payment.
    fn charge(&mut self, slip: Self::Slip) -> Result<u64, String>;
    fn refund(&mut self, amount: u32) -> Result<u64, String>;
    /// The money that moved for a ticket, once it is over, and why not all.
    fn moved(&mut self, ticket: u64) -> Option<(i64, String)>;
    /// How much of a price was taken so far. It may come from several stacks.
    fn part(&mut self, ticket: u64) -> i64;
    /// From the start of a payment until it is settled. The save keeps it.
    fn due(&mut self, due: Option<Due>);
    /// What is written down now, or was in the save of this load.
    fn owed(&mut self) -> Option<Due>;
    /// What the player has to know about the save of this load.
    fn news(&mut self) -> Option<String>;
    /// The house in the save, in place of `old`. False when it could not be
    /// written down.
    fn record(&mut self, design: &Arc<Design>, old: Option<&Arc<Deed>>) -> bool;
    fn arrive(&mut self, design: &Design);
    fn tell(&mut self, text: String);
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Raise {
    Started,
    /// The objects of the last house are not all gone yet.
    Waiting,
    /// The table of objects has no room for it.
    Full,
    Blocked,
    /// It has to be planned once more.
    Again,
}

/// How far the builder is with the house it was given.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Work {
    /// Percent of the objects.
    Making(u8),
    Done,
    Failed,
    /// Its floors do not stand or carry nobody. It has to go and to be planned
    /// once more.
    Again,
}

/// Which house to plan.
#[derive(Clone, PartialEq, Debug)]
pub enum What {
    /// The saved drawing on a plot, by its id.
    Preview(&'static str, Arc<Vec<String>>),
    /// The saved drawing on the plot of an owned house, in place of it.
    Change(Arc<Deed>, Arc<Vec<String>>),
    /// The one in the save.
    Owned(Arc<Deed>),
}

/// A purchase as the save keeps it.
#[derive(Clone, PartialEq, Debug)]
pub struct Deed {
    pub plot: String,
    /// The highest price of all the drawings that were built for it. Less is
    /// not paid back, and what was paid once is not paid again.
    pub price: u32,
    /// The place it was built at. Later rules for places do not move it.
    pub door: Point,
    pub yaw: f32,
    pub ground: f32,
    pub street: f32,
    pub arrive: Point,
    /// The drawing with all its choices, as the desk writes it.
    pub drawing: Arc<Vec<String>>,
}

/// A planned house, ready to be made.
#[derive(Debug)]
pub struct Design {
    pub plot: &'static str,
    pub deed: Arc<Deed>,
    /// How to get to the plot, where no road leads.
    pub way: Option<&'static str>,
    /// Everything of the drawing that is not in the house.
    pub without: Vec<String>,
    /// More than that is missing, but only this time.
    pub less: bool,
    pub ground: Footing,
}

/// The ground a house takes up, for the player on it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Footing {
    pub near: [f32; 2],
    pub far: [f32; 2],
    pub top: f32,
}

/// How far a payment is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Asked,
    /// All of it was taken and the house is the player's.
    Paid,
    /// So much was taken for no house and waits to be returned.
    Owed(u32),
    /// It is on its way back.
    Returning(u32),
    Returned(u32),
}

/// Money on its way for a house, or a moment ago.
#[derive(Clone, PartialEq, Debug)]
pub struct Due {
    /// All cash before the payment. While money waits to be returned, what it
    /// will be with it.
    pub before: i64,
    pub cost: u32,
    pub deed: Arc<Deed>,
    pub phase: Phase,
    /// All cash after each part that was taken, and how much was gone then. Not
    /// for the whole price.
    pub parts: Vec<(i64, u32)>,
    /// The house that it takes the place of.
    pub old: Option<Arc<Deed>>,
}

/// One look at the game.
#[derive(Clone, Debug)]
pub struct Seen {
    pub now: u64,
    /// Number of the load, while the state of its save is known.
    pub save: Option<u64>,
    pub at: Point,
    pub on_foot: bool,
    pub mission: bool,
    pub scene: bool,
    pub wanted: bool,
    /// The villa on Panda Key stands or is being made.
    pub villa: bool,
    pub drawing: Option<Arc<Vec<String>>>,
    pub deed: Option<Arc<Deed>>,
    /// The save holds a purchase that this version cannot read.
    pub unread: bool,
    /// The nearest plot and the middle of its ground.
    pub plot: Option<(&'static str, Point)>,
    pub pressed: bool,
    /// PandaMart can show its page on the phone.
    pub phone: bool,
}

/// The preview that can be bought, for its page on the phone.
#[derive(Clone, PartialEq, Debug)]
pub struct Sale {
    pub plot: &'static str,
    pub price: u32,
    /// It takes the place of the owned home.
    pub change: bool,
    pub note: Option<String>,
    /// Why it cannot be paid now.
    pub not: Option<String>,
}

#[derive(Debug)]
enum Stage {
    Planning { tight: bool },
    /// Planned. It waits for the player to leave its ground.
    Clearing { design: Arc<Design>, tight: bool },
    Making(Arc<Design>),
    Standing(Arc<Design>),
}

#[derive(Debug)]
struct House {
    what: What,
    stage: Stage,
}

#[derive(Debug)]
struct Payment {
    ticket: u64,
    design: Arc<Design>,
    cost: u32,
    old: Option<Arc<Deed>>,
}

/// Money to return, in one or more payments.
#[derive(Debug)]
struct Back {
    amount: u32,
    ticket: Option<u64>,
    next: u64,
}

#[derive(Default, Debug)]
pub struct Home {
    save: Option<u64>,
    house: Option<House>,
    payment: Option<Payment>,
    back: Option<Back>,
    /// Whether the prompt of a change at no cost showed last.
    shown: bool,
    sale: Option<Sale>,
    /// When the save may forget the last payment.
    seal: Option<u64>,
    fails: u32,
    wait: u64,
    /// Whether a change of the owned house is being planned.
    trying: bool,
    /// The owned house got its tries for this visit.
    begun: bool,
    /// The last reason of the owned house, which is told once a visit.
    told: Option<String>,
    /// The same until the player is near enough to care.
    untold: Option<String>,
    /// A reason that shows in place of the prompt, and until when.
    reason: Option<(String, u64)>,
    /// A line that shows wherever the player is, and until when.
    news: Option<(String, u64)>,
}

impl Due {
    fn taken(&mut self, part: u32) {
        let left = (self.before - i64::from(part), part);
        if !self.parts.contains(&left) {
            self.parts.push(left);
        }
    }
}

/// Brings what is written down about the payment up to date.
fn note(w: &mut impl World, change: impl FnOnce(&mut Due)) {
    if let Some(mut due) = w.owed() {
        let old = due.clone();
        change(&mut due);
        if due != old {
            w.due(Some(due));
        }
    }
}

/// What the player reads about a finished preview: with the whole list for the
/// phone, and with one that fits the line at the place.
fn about(without: &[String], way: Option<&str>) -> Option<[String; 2]> {
    let short = match without {
        [a, b, rest @ ..] if !rest.is_empty() => format!("{a}, {b} and {} more", rest.len()),
        all => all.join(", "),
    };
    let way = way.map(str::to_owned);
    if without.is_empty() {
        return way.map(|w| [w.clone(), w]);
    }
    let lists = [without.join(", "), short].map(|t| format!("Left out: {t}."));
    Some(lists.map(|t| way.iter().fold(t, |t, w| format!("{t} {w}"))))
}

fn flat(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Design {
    /// Whether a point is on the ground of the house, or `margin` beside it,
    /// anywhere from under the floor to over the roof.
    pub fn holds(&self, p: Point, margin: f32) -> bool {
        let d = &self.deed;
        let (s, c) = d.yaw.to_radians().sin_cos();
        let (x, y) = (p[0] - d.door[0], p[1] - d.door[1]);
        let at = [c * x + s * y, c * y - s * x];
        let Footing { near, far, top } = self.ground;
        (0..2).all(|i| at[i] >= near[i] - margin && at[i] <= far[i] + margin)
            && p[2] >= d.ground - 1. - margin
            && p[2] <= d.door[2] + top + margin
    }
}

impl House {
    fn design(&self) -> Option<&Arc<Design>> {
        match &self.stage {
            Stage::Planning { .. } => None,
            Stage::Clearing { design, .. } | Stage::Making(design) | Stage::Standing(design) => Some(design),
        }
    }

    fn made(&self) -> bool {
        matches!(self.stage, Stage::Making(_) | Stage::Standing(_))
    }

    fn preview(&self) -> bool {
        !matches!(self.what, What::Owned(_))
    }

    /// The owned house that a preview takes the place of.
    fn old(&self) -> Option<&Arc<Deed>> {
        if let What::Change(old, _) = &self.what { Some(old) } else { None }
    }
}

/// What a house costs. Only the increase, where it takes the place of `old`.
fn cost(deed: &Deed, old: Option<&Arc<Deed>>) -> u32 {
    deed.price.saturating_sub(old.map_or(0, |o| o.price))
}

pub fn not_bought(old: Option<&Arc<Deed>>) -> &'static str {
    if old.is_some() { "Home not changed" } else { "Home not bought" }
}

impl Home {
    /// Whether every piece was there at the last look.
    pub fn stands(&self) -> bool {
        self.house.as_ref().is_some_and(|h| matches!(h.stage, Stage::Standing(_)))
    }

    /// What the phone's page sells, as of the last look.
    pub fn sale(&self) -> Option<&Sale> {
        self.sale.as_ref()
    }

    /// Whether anything stands, is being made or is being paid for.
    pub fn idle(&self) -> bool {
        self.house.is_none() && self.payment.is_none() && self.back.is_none()
    }

    /// One look at the game. The answer is the line for the player and how
    /// far its place is.
    pub fn step(&mut self, s: &Seen, w: &mut impl World) -> Option<(f32, String)> {
        self.sale = None;
        if s.save.is_none() || s.save != self.save {
            // Another save has its own money and its own house. The payment
            // of the old one is of no meaning here.
            self.drop_house(w);
            if self.payment.take().is_some() {
                tracing::warn!("house: the save changed during the payment, its ticket is dropped");
            }
            *self = Self { save: s.save, ..Self::default() };
            if s.save.is_some() {
                if let Some(Due { phase: Phase::Owed(amount), .. }) = w.owed() {
                    self.back = Some(Back { amount, ticket: None, next: s.now });
                }
                if let Some(text) = w.news() {
                    self.announce(s.now, text, w);
                }
            }
            return None;
        }
        let line = self.look(s, w);
        self.news.take_if(|n| s.now >= n.1);
        let Some((text, _)) = &self.news else { return line };
        // It hides the prompt.
        self.shown = false;
        Some((0., text.clone()))
    }

    fn look(&mut self, s: &Seen, w: &mut impl World) -> Option<(f32, String)> {
        let shown = std::mem::take(&mut self.shown);
        if self.seal.is_some_and(|t| s.now >= t) {
            self.seal = None;
            w.due(None);
        }
        if self.settle(s, w) {
            // The deed shows at the next look.
            return self.spoken(s).map(|t| (0., t));
        }
        self.give_back(s, w);
        if let Some(line) = self.keep(s, shown, w) {
            return line;
        }
        self.offer(s, w)
    }

    fn drop_house(&mut self, w: &mut impl World) {
        if self.house.take().is_some_and(|h| h.made()) {
            w.remove();
        }
    }

    /// A line at the place, and the same in the phone.
    fn say(&mut self, now: u64, text: impl Into<String>, w: &mut impl World) {
        let text = text.into();
        w.tell(text.clone());
        self.reason = Some((text, now + READ));
    }

    /// A line that does not wait for the player to come to a plot.
    fn announce(&mut self, now: u64, text: impl Into<String>, w: &mut impl World) {
        let text = text.into();
        w.tell(text.clone());
        self.news = Some((text, now + NEWS));
    }

    /// Once the payment is over. Every way out of here leaves the house and
    /// the money taken, or no house and the money on its way back. True when
    /// the house changed hands.
    fn settle(&mut self, s: &Seen, w: &mut impl World) -> bool {
        let Some(p) = &self.payment else { return false };
        let Some((moved, why)) = w.moved(p.ticket) else {
            let part = u32::try_from(w.part(p.ticket)).unwrap_or(0);
            if part > 0 && part < p.cost {
                note(w, |due| due.taken(part));
            }
            return false;
        };
        let Payment { design, cost, old, .. } = self.payment.take().expect("looked at above");
        let taken = u32::try_from(-moved).unwrap_or(0);
        if taken == cost && self.own(&design, old.as_ref(), s, w) {
            return true;
        }
        let no = not_bought(old.as_ref());
        if taken == 0 {
            w.due(None);
            self.say(s.now, format!("{no}: {why}. Nothing was taken."), w);
            return false;
        }
        tracing::warn!("house: {taken} of {cost} taken and nothing recorded, giving it back");
        note(w, |due| {
            due.taken(taken);
            due.phase = Phase::Owed(taken);
        });
        self.back = Some(Back { amount: taken, ticket: None, next: s.now });
        self.say(s.now, format!("{no}. Your money is coming back."), w);
        false
    }

    /// The paid house is the player's from here on, or false.
    fn own(&mut self, design: &Arc<Design>, old: Option<&Arc<Deed>>, s: &Seen, w: &mut impl World) -> bool {
        if !w.record(design, old) {
            return false;
        }
        note(w, |due| due.phase = Phase::Paid);
        self.seal = Some(s.now + SEAL);
        let done = if old.is_some() { "changed" } else { "bought" };
        tracing::info!("house: {} {done} for {}", design.plot, cost(&design.deed, old));
        (self.wait, self.fails) = (0, 0);
        if let Some(h) = &mut self.house {
            h.what = What::Owned(design.deed.clone());
        }
        self.say(s.now, if old.is_some() { "Home changed." } else { "The home is yours." }, w);
        true
    }

    fn give_back(&mut self, s: &Seen, w: &mut impl World) {
        let Some(b) = &mut self.back else { return };
        if let Some(ticket) = b.ticket {
            let Some((moved, why)) = w.moved(ticket) else { return };
            let came = u32::try_from(moved).unwrap_or(0).min(b.amount);
            b.amount -= came;
            b.ticket = None;
            b.next = s.now + RETRY;
            if b.amount == 0 {
                self.back = None;
                self.seal = Some(s.now + SEAL);
                note(w, |due| {
                    if let Phase::Returning(n) = due.phase {
                        due.phase = Phase::Returned(n);
                    }
                });
                self.announce(s.now, "Your money is back.", w);
                return;
            }
            tracing::warn!("house: {came} came back, {} is still owed: {why}", b.amount);
        }
        // Nothing of ours moves now. Whatever else the player earns or spends
        // is no part of the debt.
        let before = w.cash() + i64::from(b.amount);
        note(w, |due| (due.phase, due.before) = (Phase::Owed(b.amount), before));
        if s.now < b.next {
            return;
        }
        // First, because it may be over when `refund` returns.
        note(w, |due| due.phase = Phase::Returning(b.amount));
        match w.refund(b.amount) {
            Ok(ticket) => b.ticket = Some(ticket),
            Err(why) => {
                tracing::warn!("house: the refund waits: {why}");
                b.next = s.now + RETRY;
                note(w, |due| due.phase = Phase::Owed(b.amount));
            }
        }
    }

    /// Looks after the house there is, or starts the owned one. None when
    /// there is no house to speak of.
    #[allow(clippy::option_option)]
    fn keep(&mut self, s: &Seen, shown: bool, w: &mut impl World) -> Option<Option<(f32, String)>> {
        let Some(house) = &self.house else {
            let deed = s.deed.as_ref()?;
            let away = flat(s.at, deed.door);
            let free = !(s.mission || s.scene || s.villa);
            let here = away <= OFFER;
            let offers = here && free && s.on_foot;
            let asked = offers && s.pressed && self.fails >= TRIES;
            if away > SHOWN || asked {
                (self.fails, self.wait, self.begun) = (0, 0, false);
                (self.told, self.untold) = (None, None);
            }
            if away <= BUILT && free && self.fails < TRIES && s.now >= self.wait {
                if !std::mem::replace(&mut self.begun, true) {
                    w.begin(asked);
                }
                self.house = Some(House { what: What::Owned(deed.clone()), stage: Stage::Planning { tight: false } });
                if asked {
                    self.say(s.now, BUILDING, w);
                }
                self.advance(s, false, w);
            }
            if !here {
                return Some(None);
            }
            // The reason of the last failure.
            if let Some(why) = self.untold.take() {
                self.say(s.now, why, w);
            }
            let line = self.spoken(s).map(|t| (0., t));
            let waits = offers && self.fails >= TRIES;
            return Some(line.or_else(|| waits.then(|| (away.min(5.), REBUILD.into()))));
        };
        let mine = !house.preview();
        // The deed changed without a load, which nothing here does.
        if matches!(&house.what, What::Owned(d) | What::Change(d, _) if s.deed.as_ref() != Some(d)) {
            self.drop_house(w);
            return Some(None);
        }
        let door = match &house.what {
            What::Owned(d) => Some(d.door),
            What::Preview(..) | What::Change(..) => house.design().map(|d| d.deed.door),
        };
        let mut away = door.map_or(f32::MAX, |p| flat(s.at, p));
        if !mine && let Some((_, middle)) = s.plot {
            away = away.min(flat(s.at, middle));
        }
        // Nothing takes a house away from under the player or out of a
        // payment. A mission lets it stand until they have left.
        if self.payment.is_none() {
            let gone = away > if mine { SHOWN } else { LEFT };
            let made_way = (s.mission || s.villa) && away > MISSION;
            let started = !house.made() && (s.mission || s.scene || s.villa);
            if gone || made_way || started {
                self.drop_house(w);
                return Some(None);
            }
            if !mine && !self.fresh(s) {
                self.step_off(s, w);
                self.drop_house(w);
                self.say(s.now, "The drawing has changed. Preview it again.", w);
                return Some(self.spoken(s).map(|t| (0., t)));
            }
        }
        let line = self.advance(s, shown, w);
        Some(line.map(|l| (away.min(5.), l)))
    }

    /// Whether the preview is still the saved drawing. Its price is part of
    /// the design, and the numbers it comes from are read once at the start.
    fn fresh(&self, s: &Seen) -> bool {
        let Some(h) = &self.house else { return false };
        match &h.what {
            What::Preview(_, drawing) | What::Change(_, drawing) => s.drawing.as_ref() == Some(drawing),
            What::Owned(_) => true,
        }
    }

    /// The player leaves the floors of a house that has to go. They are moved
    /// at no other time.
    fn step_off(&self, s: &Seen, w: &mut impl World) {
        if let Some(h) = &self.house
            && h.made()
            && let Some(d) = h.design()
            && d.holds(s.at, 0.5)
        {
            w.arrive(d);
        }
    }

    /// The house goes for now and `text` says why. An owned one is tried again
    /// until `TRIES` of its tries are used up, and only then the player reads
    /// about it. A full table may have room again in a moment, so it uses none.
    fn fail(&mut self, text: &str, uses: u32, s: &Seen, w: &mut impl World) {
        self.step_off(s, w);
        let mine = self.house.as_ref().is_some_and(|h| !h.preview());
        self.drop_house(w);
        self.wait = s.now + RETRY;
        if !mine {
            self.say(s.now, text, w);
            return;
        }
        self.fails += uses;
        let last = uses == 0 || self.fails >= TRIES;
        if last && self.told.as_deref() != Some(text) {
            self.told = Some(text.into());
            self.untold = self.told.clone();
        }
    }

    /// The house goes and its drawing is planned once more. The world builds it
    /// in another way then.
    fn again(&mut self, s: &Seen, w: &mut impl World) {
        self.step_off(s, w);
        if let Some(house) = &mut self.house {
            w.remove();
            house.stage = Stage::Planning { tight: false };
        }
    }

    /// The next step of the house there is, and what the player reads.
    fn advance(&mut self, s: &Seen, shown: bool, w: &mut impl World) -> Option<String> {
        let house = self.house.as_mut()?;
        let mine = !house.preview();
        let bad = if mine { NOT_BUILT } else { "This drawing cannot be built here." };
        let step_back = |d: &Design| d.holds(s.at, 2.).then(|| "Step back from the plot.".to_owned());
        match &house.stage {
            Stage::Planning { tight } => {
                let tight = *tight;
                match w.plan(&house.what, tight) {
                    None if !mine => return Some("Building the preview: 0 %".into()),
                    None => {}
                    Some(Ok(design)) => house.stage = Stage::Clearing { design, tight },
                    // Without the objects of the moment it ends the same way
                    // each time.
                    Some(Err(why)) => self.fail(&why, if tight { 1 } else { TRIES }, s, w),
                }
            }
            Stage::Clearing { design, tight } => {
                // Room for the shoulders beside the marble.
                if let Some(line) = step_back(design) {
                    return Some(line);
                }
                let (design, tight) = (design.clone(), *tight);
                match w.raise(&design, !mine) {
                    Raise::Started => house.stage = Stage::Making(design),
                    Raise::Waiting if !mine => return Some("Building the preview: 0 %".into()),
                    Raise::Waiting => {}
                    Raise::Full if !tight => house.stage = Stage::Planning { tight: true },
                    Raise::Full => self.fail(FULL, 0, s, w),
                    Raise::Blocked => self.fail(BLOCKED, 1, s, w),
                    Raise::Again => house.stage = Stage::Planning { tight },
                }
            }
            Stage::Making(design) => match w.work() {
                Work::Making(part) if !mine => {
                    if let Some(line) = step_back(design) {
                        return Some(line);
                    }
                    if flat(s.at, design.deed.door) > NEAR {
                        return Some("Walk to the home to finish the preview.".into());
                    }
                    // In quarters. The game prints each new line anew.
                    return Some(format!("Building the preview: {} %", part - part % 25));
                }
                Work::Making(_) => {}
                Work::Done => {
                    let design = design.clone();
                    let lines = if mine { None } else { about(&design.without, design.way) };
                    let less = design.less;
                    house.stage = Stage::Standing(design);
                    (self.fails, self.told) = (0, None);
                    if let Some([whole, short]) = lines {
                        let less = if less { format!("{LESS} ") } else { String::new() };
                        w.tell(format!("{less}{whole}"));
                        self.reason = Some((format!("{less}{short}"), s.now + READ));
                    } else if less {
                        self.say(s.now, LESS, w);
                    }
                }
                Work::Failed => self.fail(bad, 1, s, w),
                Work::Again => self.again(s, w),
            },
            Stage::Standing(design) => {
                let design = design.clone();
                let old = house.old().cloned();
                let price = cost(&design.deed, old.as_ref());
                // Never in the middle of a payment, which has its own end.
                match w.work() {
                    _ if self.payment.is_some() => {
                        // One more press on "Buy" is no second payment.
                        drop(w.slip(design.plot, price));
                        self.sell(&design, old.as_ref(), Some(PAYING));
                        return Some(PAYING.into());
                    }
                    Work::Done if mine => return self.change(&design, s, w),
                    Work::Done => {
                        let no = self.refusal(old.as_ref(), s);
                        // What costs money is bought on the phone, where the
                        // price stands. A hold at the plot never pays.
                        if price > 0 && s.phone {
                            if let Some(slip) = w.slip(design.plot, price) {
                                self.pay(&design, old.as_ref(), slip, s, w);
                            }
                            self.sell(&design, old.as_ref(), if self.payment.is_some() { Some(PAYING) } else { no });
                        } else if price == 0 && s.pressed && s.on_foot && shown {
                            self.take(&design, old.as_ref(), s, w);
                        }
                        let reason = self.spoken(s);
                        if reason.is_some() || price == 0 && !s.on_foot {
                            return reason;
                        }
                        let first = old.is_none();
                        self.shown = price == 0;
                        return Some(match no {
                            _ if price == 0 => format!("Hold Y   {} home at no cost", if first { "Buy" } else { "Change" }),
                            _ if !s.phone => NO_PHONE.into(),
                            Some(no) => no.into(),
                            None if first => TO_BUY.into(),
                            None => TO_CHANGE.into(),
                        });
                    }
                    // A piece was lost and is on its way again.
                    Work::Making(_) => house.stage = Stage::Making(design),
                    Work::Failed => self.fail(bad, 1, s, w),
                    Work::Again => self.again(s, w),
                }
            }
        }
        self.spoken(s)
    }

    /// The way from an owned house to a preview of the drawing that was saved
    /// since. The house goes once the new one is planned, and it comes back
    /// unless the change is bought.
    fn change(&mut self, design: &Arc<Design>, s: &Seen, w: &mut impl World) -> Option<String> {
        let reason = self.spoken(s);
        let drawing = s.drawing.as_ref().filter(|d| **d != design.deed.drawing);
        let near = flat(s.at, design.deed.door) <= NEAR && !design.holds(s.at, 2.);
        let Some(drawing) = drawing.filter(|_| near && s.on_foot && !(s.mission || s.scene || s.villa)) else {
            self.trying = false;
            return reason;
        };
        if s.pressed && self.back.is_none() && !self.trying {
            (self.trying, self.reason) = (true, None);
            // The old one has used up none of these, should it come back.
            self.begun = false;
            w.begin(true);
        }
        if !self.trying {
            return Some(reason.unwrap_or_else(|| "Hold Y   Preview changes".into()));
        }
        let what = What::Change(design.deed.clone(), drawing.clone());
        let Some(answer) = w.plan(&what, false) else { return Some("Building the preview: 0 %".into()) };
        self.trying = false;
        match answer {
            Err(why) => self.say(s.now, why, w),
            // The car in the garage would fall.
            Ok(_) if w.blocked(design) => self.say(s.now, BLOCKED, w),
            Ok(design) => {
                self.drop_house(w);
                self.house = Some(House { what, stage: Stage::Clearing { design, tight: false } });
            }
        }
        self.spoken(s)
    }

    fn sell(&mut self, design: &Design, old: Option<&Arc<Deed>>, not: Option<&str>) {
        self.sale = Some(Sale {
            plot: design.plot,
            price: cost(&design.deed, old),
            change: old.is_some(),
            note: about(&design.without, design.way).map(|[whole, _]| whole),
            not: not.map(str::to_owned),
        });
    }

    /// Why nothing can be bought or changed now.
    fn refusal(&self, old: Option<&Arc<Deed>>, s: &Seen) -> Option<&'static str> {
        if s.deed.as_ref() != old {
            Some(OWNED)
        } else if s.unread {
            Some(UNREAD)
        } else if self.back.is_some() {
            Some(COMING)
        } else if s.wanted {
            Some(POLICE)
        } else if s.mission || s.scene {
            Some(BUSY)
        } else if !s.on_foot {
            Some(DRIVING)
        } else {
            None
        }
    }

    /// A change at no cost, by one hold at the plot.
    fn take(&mut self, design: &Arc<Design>, old: Option<&Arc<Deed>>, s: &Seen, w: &mut impl World) {
        if let Some(no) = self.refusal(old, s) {
            self.say(s.now, no, w);
        } else if !self.own(design, old, s, w) {
            self.say(s.now, format!("{}. The save did not take it.", not_bought(old)), w);
        }
    }

    /// Everything that can be refused is refused before the money moves, and the
    /// slip is void then.
    fn pay<W: World>(&mut self, design: &Arc<Design>, old: Option<&Arc<Deed>>, slip: W::Slip, s: &Seen, w: &mut W) {
        if let Some(no) = self.refusal(old, s) {
            self.say(s.now, no, w);
            return;
        }
        let cost = cost(&design.deed, old);
        // Written down first. Some payments are over when `charge` returns.
        let last = w.owed();
        let before = w.cash();
        let deed = design.deed.clone();
        w.due(Some(Due { before, cost, deed, phase: Phase::Asked, parts: Vec::new(), old: old.cloned() }));
        match w.charge(slip) {
            Ok(ticket) => {
                self.seal = None;
                self.payment = Some(Payment { ticket, design: design.clone(), cost, old: old.cloned() });
            }
            Err(why) => {
                w.due(last);
                self.say(s.now, format!("{}. {why}", not_bought(old)), w);
            }
        }
    }

    fn spoken(&mut self, s: &Seen) -> Option<String> {
        if self.reason.as_ref().is_some_and(|r| s.now >= r.1) {
            self.reason = None;
        }
        self.reason.as_ref().map(|r| r.0.clone())
    }

    /// The way to a first house.
    fn offer(&mut self, s: &Seen, w: &mut impl World) -> Option<(f32, String)> {
        let (id, middle) = s.plot?;
        let drawing = s.drawing.as_ref()?;
        let away = flat(s.at, middle);
        if away > OFFER || s.mission || s.scene || s.villa || !s.on_foot {
            return None;
        }
        if s.unread {
            return Some((away.min(5.), UNREAD.into()));
        }
        if s.pressed && s.now >= self.wait && self.back.is_none() {
            self.reason = None;
            w.begin(true);
            self.house = Some(House { what: What::Preview(id, drawing.clone()), stage: Stage::Planning { tight: false } });
            return None;
        }
        let text = self.spoken(s).unwrap_or_else(|| "Hold Y   Preview home".into());
        Some((away.min(5.), text))
    }
}

/// What a load finds of a payment that was still on its way when its save was
/// written.
#[derive(Clone, PartialEq, Debug)]
pub enum Settled {
    Nothing,
    House(Arc<Deed>),
    Back(u32),
}

/// `cash` is the money in the save. `sure` when these lines were taken with
/// just that much money (modsave.rs), which it does once a second and never
/// while a payment is out. The phase tells everything then. Otherwise the money
/// is from a moment before the lines, and what is in doubt goes to the player.
pub fn settled(due: &Due, cash: i64, sure: bool) -> Settled {
    let gone = due.before - cash;
    // Small change can move beside it, such as a wage or a wallet that was
    // picked up.
    let near = i64::from(due.cost / 20);
    // Never more than was taken.
    let back = |most: u32| if gone <= near { Settled::Nothing } else { Settled::Back(gone.min(i64::from(most)) as u32) };
    if let Some(&(_, taken)) = due.parts.iter().find(|p| !sure && p.0 == cash) {
        return Settled::Back(taken);
    }
    match due.phase {
        Phase::Paid if !sure && gone == 0 => Settled::Nothing,
        // Other money may have come or gone since.
        Phase::Paid => Settled::House(due.deed.clone()),
        Phase::Owed(_) if !sure && gone.abs() <= near => Settled::Nothing,
        Phase::Owed(n) => Settled::Back(n),
        Phase::Returned(_) if sure => Settled::Nothing,
        Phase::Returning(n) | Phase::Returned(n) => back(n),
        Phase::Asked if gone >= i64::from(due.cost) - near => Settled::House(due.deed.clone()),
        Phase::Asked => back(due.cost),
    }
}
