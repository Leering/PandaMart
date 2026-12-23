//! A purchase from the first look to the save, stopped at every point.
use super::deed::Records;
use super::state::*;
use super::super::architect;
use super::super::mansionplan::{self as drawn, edit::Layout};
use std::sync::Arc;

const START: i64 = 9_000_000;
const PRICE: u32 = 2_400_000;
const FIELD: [f32; 3] = [0., 0., 10.];
const DOOR: [f32; 3] = [0., 0., 11.];
/// In front of the house, and far from everything.
const LAWN: [f32; 3] = [0., -30., 10.];
const AWAY: [f32; 3] = [5_000., 0., 10.];

/// Drawings of the desk, each one 2 m wider than the last.
fn draft(n: u8) -> Arc<Vec<String>> {
    Arc::new(architect::lines_of(&[Layout::blank(16 + 2 * n, 14, drawn::Design::default().garage)]))
}

struct Job {
    ticket: u64,
    /// Still to move, below zero for a payment.
    left: i64,
    moved: i64,
}

/// What the save file holds.
#[derive(Clone)]
struct File {
    cash: i64,
    lines: Vec<String>,
    /// The lines were taken with just that much money.
    sure: bool,
}

/// The game, its money and its save.
struct Game {
    now: u64,
    save: u64,
    at: [f32; 3],
    /// The middle of the plot.
    field: [f32; 3],
    cash: i64,
    rec: Records,
    job: Option<Job>,
    over: Vec<(u64, i64)>,
    next: u64,
    price: u32,
    drawing: Option<Arc<Vec<String>>>,
    plan: Result<Vec<String>, String>,
    less: bool,
    way: Option<&'static str>,
    raise: Raise,
    /// A vehicle stands on the ground of the house.
    vehicle: bool,
    work: Work,
    /// How often all tries were given.
    begun: u32,
    /// The player held the button for the last ones.
    asked: bool,
    /// Houses that were raised.
    raised: u32,
    /// Houses that were raised and not removed.
    standing: i32,
    parts: u8,
    mission: bool,
    scene: bool,
    wanted: bool,
    villa: bool,
    drives: bool,
    pressed: bool,
    /// PandaMart can be on the phone, and the price "Buy" was pressed at there.
    phone: bool,
    slip: Option<u32>,
    records: bool,
    /// The most that one payment takes.
    purse: i64,
    charges: Vec<u32>,
    told: Vec<String>,
    arrivals: u32,
}

impl Game {
    fn new() -> Self {
        Self {
            now: 1,
            save: 1,
            at: LAWN,
            field: FIELD,
            cash: START,
            rec: Records::default(),
            job: None,
            over: Vec::new(),
            next: 0,
            price: PRICE,
            drawing: Some(draft(1)),
            plan: Ok(Vec::new()),
            less: false,
            way: None,
            raise: Raise::Started,
            vehicle: false,
            work: Work::Making(0),
            begun: 0,
            asked: false,
            raised: 0,
            standing: 0,
            parts: 0,
            mission: false,
            scene: false,
            wanted: false,
            villa: false,
            drives: false,
            pressed: false,
            phone: true,
            slip: None,
            records: true,
            purse: i64::MAX,
            charges: Vec::new(),
            told: Vec::new(),
            arrivals: 0,
        }
    }

    fn seen(&self) -> Seen {
        Seen {
            now: self.now,
            save: Some(self.save),
            at: self.at,
            on_foot: !self.drives,
            mission: self.mission,
            scene: self.scene,
            wanted: self.wanted,
            villa: self.villa,
            drawing: self.drawing.clone(),
            deed: self.rec.home.clone(),
            unread: !self.rec.kept.is_empty(),
            plot: Some(("watson", self.field)),
            pressed: self.pressed,
            phone: self.phone,
        }
    }

    /// The player does what the line or the page says: "Buy" on the phone where
    /// it is offered, or else a hold of Y.
    fn confirm(&mut self, h: &Home) {
        match h.sale().filter(|s| s.not.is_none()) {
            Some(s) => self.slip = Some(s.price),
            None => self.pressed = true,
        }
    }

    /// One look, then a third of the money that is on its way moves.
    fn step(&mut self, h: &mut Home) -> Option<String> {
        let seen = self.seen();
        self.pressed = false;
        let line = h.step(&seen, self);
        // The page has gone or shows another price.
        self.slip.take_if(|p| h.sale().filter(|s| s.not.is_none()).is_none_or(|s| s.price != *p));
        self.now += 500;
        if self.standing > 0 && matches!(self.work, Work::Making(_)) {
            self.parts += 1;
            self.work = if self.parts < 4 { Work::Making(self.parts * 25) } else { Work::Done };
        }
        if let Some(j) = &mut self.job {
            let part = j.left.signum() * (j.left.abs().min(i64::from(PRICE) / 3)).min(self.purse);
            j.left -= part;
            j.moved += part;
            self.cash += part;
            self.purse = self.purse.saturating_sub(part.abs());
            if j.left == 0 || part == 0 {
                let j = self.job.take().unwrap();
                self.over.push((j.ticket, j.moved));
            }
        }
        line.map(|l| l.1)
    }

    fn file(&self) -> File {
        // modsave.rs takes none while a payment is out.
        File { cash: self.cash, lines: self.rec.lines(), sure: self.job.is_none() && self.over.is_empty() }
    }

    /// The game is loaded from a file. Objects, payments and tickets are gone.
    fn load(&mut self, f: &File) {
        self.save += 1;
        self.cash = f.cash;
        self.job = None;
        self.over.clear();
        self.rec = Records::read(&f.lines);
        self.rec.settle(f.cash, f.sure);
    }

    fn deed(&self, price: u32, drawing: &Arc<Vec<String>>) -> Arc<Deed> {
        Arc::new(Deed {
            plot: "watson".into(),
            price,
            door: DOOR,
            yaw: 0.,
            ground: 9.5,
            street: 9.6,
            arrive: LAWN,
            drawing: drawing.clone(),
        })
    }

    /// The house and what was paid for it.
    fn fair(&self) -> bool {
        self.cash == START - self.rec.home.as_ref().map_or(0, |d| i64::from(d.price))
    }
}

impl World for Game {
    type Slip = u32;

    fn begin(&mut self, asked: bool) {
        self.begun += 1;
        self.asked = asked;
    }

    fn plan(&mut self, what: &What, _: bool) -> Option<Result<Arc<Design>, String>> {
        let deed = match what {
            What::Owned(d) => d.clone(),
            What::Preview(_, drawing) => self.deed(self.price, drawing),
            What::Change(old, drawing) => self.deed(self.price.max(old.price), drawing),
        };
        let ground = Footing { near: [-14., -6.], far: [14., 20.], top: 12. };
        let less = self.less;
        Some(self.plan.clone().map(|without| Arc::new(Design { plot: "watson", way: self.way, deed, without, less, ground })))
    }

    fn raise(&mut self, _: &Arc<Design>, _: bool) -> Raise {
        if self.raise == Raise::Started {
            assert_eq!(self.standing, 0, "one house at a time");
            (self.standing, self.parts, self.work) = (1, 0, Work::Making(0));
            self.raised += 1;
        }
        self.raise
    }

    fn blocked(&mut self, _: &Design) -> bool {
        self.vehicle
    }

    fn work(&mut self) -> Work {
        self.work
    }

    fn remove(&mut self) {
        assert_eq!(self.standing, 1);
        self.standing = 0;
    }

    fn cash(&mut self) -> i64 {
        self.cash
    }

    fn slip(&mut self, plot: &str, price: u32) -> Option<u32> {
        assert_eq!(plot, "watson");
        self.slip.take().filter(|&p| p == price)
    }

    fn charge(&mut self, price: u32) -> Result<u64, String> {
        assert!(self.rec.due.is_some(), "paid before it was written down");
        assert!(self.job.is_none());
        assert!((self.standing, self.work) == (1, Work::Done), "paid for a house that does not stand");
        self.charges.push(price);
        self.next += 1;
        self.job = Some(Job { ticket: self.next, left: -i64::from(price), moved: 0 });
        Ok(self.next)
    }

    fn refund(&mut self, amount: u32) -> Result<u64, String> {
        if self.job.is_some() {
            return Err("busy".into());
        }
        self.purse = i64::MAX;
        self.next += 1;
        self.job = Some(Job { ticket: self.next, left: amount.into(), moved: 0 });
        Ok(self.next)
    }

    fn moved(&mut self, ticket: u64) -> Option<(i64, String)> {
        let i = self.over.iter().position(|o| o.0 == ticket)?;
        Some((self.over.remove(i).1, "not enough money".into()))
    }

    fn part(&mut self, ticket: u64) -> i64 {
        self.job.as_ref().filter(|j| j.ticket == ticket).map_or(0, |j| -j.moved)
    }

    fn news(&mut self) -> Option<String> {
        self.rec.news.take()
    }

    fn due(&mut self, due: Option<Due>) {
        self.rec.due = due;
    }

    fn owed(&mut self) -> Option<Due> {
        self.rec.due.clone()
    }

    fn record(&mut self, design: &Arc<Design>, old: Option<&Arc<Deed>>) -> bool {
        let free = self.records && self.rec.home.as_ref() == old && self.rec.kept.is_empty();
        if free {
            self.rec.home = Some(design.deed.clone());
        }
        free
    }

    fn arrive(&mut self, _: &Design) {
        self.arrivals += 1;
    }

    fn tell(&mut self, text: String) {
        self.told.push(text);
    }
}

/// Steps until the line is there.
fn until(g: &mut Game, h: &mut Home, line: &str) {
    for _ in 0..60 {
        if g.step(h).is_some_and(|l| l.contains(line)) {
            return;
        }
    }
    panic!("never read {line:?}, told {:?}", g.told);
}

fn press(g: &mut Game, h: &mut Home) {
    g.confirm(h);
    g.step(h);
}

/// The line of a preview that can be bought.
const PROMPT: &str = "Open PandaMart on your phone to buy this home.";

/// The preview stands and can be bought.
fn previewed() -> (Game, Home) {
    let (mut g, mut h) = (Game::new(), Home::default());
    until(&mut g, &mut h, "Hold Y   Preview home");
    press(&mut g, &mut h);
    until(&mut g, &mut h, PROMPT);
    (g, h)
}

fn rest(g: &mut Game, h: &mut Home) {
    for _ in 0..60 {
        g.step(h);
    }
}

#[test]
fn a_preview_is_free_and_a_purchase_costs_what_it_said() {
    let (mut g, mut h) = previewed();
    assert_eq!((g.cash, g.charges.len(), g.file().lines.len()), (START, 0, 0));
    press(&mut g, &mut h);
    rest(&mut g, &mut h);
    assert_eq!((g.cash, &g.charges[..]), (START - i64::from(PRICE), &[PRICE][..]));
    assert_eq!((g.rec.home.as_ref().unwrap().price, g.standing), (PRICE, 1));
    // It cannot be bought again, here or as a second house.
    press(&mut g, &mut h);
    rest(&mut g, &mut h);
    assert!(g.charges.len() == 1 && g.fair() && g.rec.due.is_none());
}

/// A home was bought by holds of Y while no picture showed its price (run
/// homescout-20261222-172935-155). At a price a hold does nothing now, whatever
/// the line says and however often it comes.
#[test]
fn a_hold_at_the_plot_never_pays() {
    let starts: [fn() -> (Game, Home); 2] = [previewed, || redrawn(PRICE + MORE)];
    for start in starts {
        for phone in [true, false] {
            let (mut g, mut h) = start();
            g.phone = phone;
            g.told.clear();
            let had = (g.cash, g.rec.home.clone());
            for _ in 0..200 {
                g.pressed = true;
                g.step(&mut h);
                assert!(g.charges.is_empty() && g.rec.due.is_none() && g.told.is_empty());
            }
            assert_eq!((g.cash, g.rec.home.clone(), h.stands()), (had.0, had.1, true));
        }
    }
}

#[test]
fn the_phone_sells_only_what_stands_here() {
    let (mut g, mut h) = previewed();
    let sale = h.sale().unwrap();
    assert_eq!((sale.plot, sale.price, sale.change, sale.not.as_deref()), ("watson", PRICE, false, None));
    // Another price on the page pays nothing, and the press is gone.
    g.slip = Some(PRICE - 1);
    rest(&mut g, &mut h);
    assert!(g.charges.is_empty() && g.slip.is_none());
    // Two presses, one after the other and one during the payment, pay once.
    press(&mut g, &mut h);
    assert_eq!(h.sale().unwrap().not.as_deref(), Some("Paying for the home."));
    g.slip = Some(PRICE);
    rest(&mut g, &mut h);
    assert_eq!((&g.charges[..], g.slip), (&[PRICE][..], None));
    // Nothing is for sale at an owned home, on the way there or far away.
    assert_eq!(h.sale(), None);
    let (mut g, mut h) = previewed();
    g.at = AWAY;
    g.step(&mut h);
    assert_eq!(h.sale(), None);
    // Why it cannot be paid is on the page and on the line.
    let (mut g, mut h) = previewed();
    g.wanted = true;
    let line = g.step(&mut h);
    assert_eq!(line.as_deref(), Some("Lose the police first."));
    assert_eq!(h.sale().unwrap().not, line);
    let (mut g, mut h) = previewed();
    g.drives = true;
    let line = g.step(&mut h);
    assert_eq!(line.as_deref(), Some("Get out of the vehicle first."));
    assert_eq!(h.sale().unwrap().not, line);
    g.slip = Some(PRICE);
    rest(&mut g, &mut h);
    assert!(g.charges.is_empty() && g.slip.is_none());
    // Without a page on the phone there is no sale.
    let (mut g, mut h) = previewed();
    g.phone = false;
    assert_eq!(g.step(&mut h).as_deref(), Some("This home cannot be bought. PandaMart cannot open on your phone."));
    assert_eq!(h.sale(), None);
}

/// Everything that can come between the prompt and the record.
#[derive(Clone, Copy, Debug)]
enum Stop {
    /// The save written at this moment is loaded, later or at once.
    Now,
    /// The same with the money of the look before, which is how the game
    /// writes a save.
    Torn,
    /// An older save from before the preview.
    Older,
    /// The player dies and wakes up far away.
    Death,
    Mission,
    Scene,
    Wanted,
    Villa,
    /// Other objects took the room and the house loses its pieces.
    Full,
    Record,
    Redrawn,
    Poor,
}

#[test]
fn stopped_at_any_point_it_is_a_paid_house_or_the_money_is_back() {
    use Stop::*;
    let mut outcomes = [0; 2];
    for stop in [Now, Torn, Older, Death, Mission, Scene, Wanted, Villa, Full, Record, Redrawn, Poor] {
        for after in 0..34 {
            for later in [false, true] {
                let (mut g, mut h) = previewed();
                let old = Game::new().file();
                let mut before = g.cash;
                // Paid, or half of it paid and then given back.
                if matches!(stop, Torn) && later {
                    g.purse = 1_200_000;
                }
                g.confirm(&h);
                for _ in 0..after {
                    before = g.cash;
                    g.step(&mut h);
                }
                match stop {
                    Now | Torn | Older => {
                        let f = match stop {
                            Now => g.file(),
                            Torn => File { cash: before, sure: false, ..g.file() },
                            _ => old,
                        };
                        if later {
                            rest(&mut g, &mut h);
                        }
                        g.load(&f);
                    }
                    Death => g.at = AWAY,
                    Mission => g.mission = true,
                    Scene => g.scene = true,
                    Wanted => g.wanted = true,
                    Villa => g.villa = true,
                    Full => (g.work, g.raise) = (Work::Failed, Raise::Full),
                    Record => g.records = false,
                    Redrawn => g.drawing = Some(draft(2)),
                    Poor => g.purse = 1_000_000,
                }
                rest(&mut g, &mut h);
                let what = format!("{stop:?} after {after}, {later}: {} {:?}", g.cash, g.told);
                assert!(g.fair() && g.rec.due.is_none() && g.job.is_none(), "{what}");
                assert!(g.charges.iter().all(|&c| c == PRICE), "{what}");
                assert!(g.charges.len() <= 1 || matches!(stop, Now | Torn | Older), "{what}");
                outcomes[usize::from(g.rec.home.is_some())] += 1;
                // And the save written then holds the same.
                let f = g.file();
                g.load(&f);
                rest(&mut g, &mut h);
                assert!(g.fair(), "loaded again, {what}");
            }
        }
    }
    assert!(outcomes.iter().all(|&n| n > 50), "{outcomes:?}");
}

/// One look at a payment, for a save the game takes then.
struct Look {
    cash: i64,
    /// What came in or went out beside the payment so far.
    other: i64,
    lines: Vec<String>,
    /// How many payments had ended, as shopmoney.rs counts them.
    ended: u64,
    /// The payment is out or has ended without an answer.
    out: bool,
    /// modsave.rs takes a sample when a payment has ended, and once a second.
    sampled: bool,
}

/// The price is charged while other money comes and goes: `moves` says how
/// much, and at which look.
fn paying(start: fn() -> (Game, Home), purse: i64, moves: &[(usize, i64)]) -> Vec<Look> {
    let (mut g, mut h) = start();
    g.purse = purse;
    g.confirm(&h);
    let (mut looks, mut other, mut ended, mut fresh) = (Vec::new(), 0, 0, true);
    for n in 0..44 {
        if n > 0 {
            let before = g.over.len();
            g.step(&mut h);
            if g.over.len() > before {
                (ended, fresh) = (ended + 1, false);
            }
        }
        let m: i64 = moves.iter().filter(|m| m.0 == n).map(|m| m.1).sum();
        (g.cash, other) = (g.cash + m, other + m);
        let out = g.job.is_some() || !g.over.is_empty();
        let sampled = !out && (!fresh || n % 2 == 0);
        fresh |= sampled;
        looks.push(Look { cash: g.cash, other, lines: g.rec.lines(), ended, out, sampled });
    }
    looks
}

/// The title takes the money of a save up to a few seconds before the mod
/// writes its lines, or the game is closed right after. This goes through the
/// file of modsave.rs, at every moment of a purchase or a change, of one that
/// ends half paid, and of the refund after it. A large sum comes in or is spent
/// meanwhile, or both. The player has the house and paid its price, or has
/// their money, and in both cases the other sum counts in full.
#[test]
fn a_save_in_the_middle_of_a_payment_has_the_house_or_the_money() {
    const LARGE: i64 = 960_000;
    let sums: [&[i64]; 5] = [&[], &[LARGE], &[-LARGE], &[LARGE, -500_000], &[-500_000, LARGE]];
    for (start, cost) in [(previewed as fn() -> (Game, Home), PRICE), (|| redrawn(PRICE + MORE), MORE)] {
        for purse in [i64::MAX, i64::from(cost) / 2] {
            let mut outcomes = [0; 2];
            let mut doubts = [0; 2];
            for sum in sums {
                for at in 0..if sum.is_empty() { 1 } else { 30 } {
                    let moves: Vec<_> = sum.iter().enumerate().map(|(i, &m)| (at + 3 * i, m)).collect();
                    let looks = paying(start, purse, &moves);
                    for (n, l) in looks.iter().enumerate() {
                        let last = looks[..=n].iter().rposition(|l| l.sampled).unwrap();
                        let total = (looks[last].ended == l.ended).then_some(looks[last].cash);
                        let samples: Vec<_> =
                            looks[..=last].iter().rev().filter(|l| l.sampled).map(|l| (l.cash, l.lines.clone())).collect();
                        // Four seconds are eight looks.
                        for (k, saved) in looks[..=n].iter().enumerate().rev().take(8) {
                            let (lines, sure) = crate::modsave::reread(&l.lines, total, &samples, saved.cash);
                            let (mut g, mut h) = (Game::new(), Home::default());
                            g.load(&File { cash: saved.cash, lines, sure });
                            for _ in 0..60 {
                                if g.rec.due.is_some() {
                                    g.step(&mut h);
                                }
                            }
                            assert!(g.rec.due.is_none() && g.job.is_none());
                            let bought = g.rec.home.as_ref().map_or(0, |d| i64::from(d.price));
                            let wrong = g.cash + bought - START - saved.other;
                            if wrong != 0 {
                                // Money that moved while the payment was out,
                                // which no sample has. It is the game's own,
                                // because shopmoney.rs takes one payment at a
                                // time. The other sum or the price is in doubt.
                                let mixed = moves.iter().any(|&(m, _)| looks[m].out || m > 0 && looks[m - 1].out);
                                // Or spent right after a refund, before the
                                // next sample. The player keeps the sum.
                                let spent = moves.iter().any(|&(m, sum)| m > last && sum < 0);
                                assert!(
                                    !sure
                                        && (mixed && (-LARGE..=i64::from(cost)).contains(&wrong)
                                            || spent && (0..=LARGE).contains(&wrong)),
                                    "cost {cost}, purse {purse}, {moves:?}, saved at {n} with the money of {k}: {wrong} {:?}",
                                    g.told
                                );
                                doubts[usize::from(wrong > 0)] += 1;
                                continue;
                            }
                            outcomes[usize::from(bought > 0 && (cost == PRICE || drawn(&g) == 2))] += 1;
                        }
                    }
                }
            }
            println!("cost {cost}, purse {purse}: {outcomes:?}, too little and too much in doubt {doubts:?}");
            assert!(outcomes[0] > 100 && (outcomes[1] > 100) == (purse == i64::MAX), "{outcomes:?}");
            assert!((doubts[0] + doubts[1]) * 50 < outcomes[0] + outcomes[1], "{doubts:?} of {outcomes:?}");
        }
    }
}

#[test]
fn nothing_is_charged_when_the_house_or_the_player_is_not_ready() {
    let tests: [(fn(&mut Game), &str); 4] = [
        (|g| g.wanted = true, "Lose the police first."),
        (|g| g.mission = true, "Finish the mission first."),
        (|g| g.scene = true, "Finish the mission first."),
        (|g| g.rec.kept = vec!["pm_house 9 home".into()], "needs a newer PandaMart"),
    ];
    for (change, line) in tests {
        let (mut g, mut h) = previewed();
        change(&mut g);
        press(&mut g, &mut h);
        assert!(g.told.last().unwrap().contains(line), "{:?}", g.told);
        rest(&mut g, &mut h);
        assert!(g.charges.is_empty() && g.fair());
        // Nor afterwards, without another press.
        (g.wanted, g.mission, g.scene, g.rec.kept) = (false, false, false, vec![]);
        rest(&mut g, &mut h);
        assert!(g.charges.is_empty() && h.sale().is_some_and(|s| s.not.is_none()));
    }
    // While it is still being built.
    let (mut g, mut h) = (Game::new(), Home::default());
    until(&mut g, &mut h, "Preview home");
    press(&mut g, &mut h);
    until(&mut g, &mut h, "Building the preview");
    press(&mut g, &mut h);
    assert!(g.charges.is_empty());
    // A price that changed behind the prompt is not the one that is charged.
    let (mut g, mut h) = previewed();
    g.price += 5_000;
    press(&mut g, &mut h);
    assert_eq!(g.charges, [PRICE]);
}

#[test]
fn a_changed_drawing_shows_the_prompt_again() {
    for change in [|g: &mut Game| g.drawing = Some(draft(2)), |g: &mut Game| g.drawing = None] {
        let (mut g, mut h) = previewed();
        change(&mut g);
        press(&mut g, &mut h);
        assert!(g.charges.is_empty() && g.standing == 0 && h.idle());
        assert!(g.told.last().unwrap().contains("Preview it again."));
    }
}

#[test]
fn a_preview_goes_with_the_player_and_with_a_load() {
    let (mut g, mut h) = previewed();
    g.at = [0., -119., 10.];
    g.step(&mut h);
    assert_eq!(g.standing, 1);
    g.at = [0., -121., 10.];
    g.step(&mut h);
    assert!(g.standing == 0 && h.idle() && g.file().lines.is_empty());

    let (mut g, mut h) = previewed();
    let f = g.file();
    g.load(&f);
    rest(&mut g, &mut h);
    assert!(g.standing == 0 && h.idle() && g.cash == START);
}

/// The house may stand at one end of the plot and the player at the other.
#[test]
fn a_preview_waits_for_a_player_on_its_plot() {
    let (mut g, mut h) = (Game::new(), Home::default());
    (g.field, g.at) = ([-70., 0., 10.], [-140., 0., 10.]);
    until(&mut g, &mut h, "Hold Y   Preview home");
    press(&mut g, &mut h);
    until(&mut g, &mut h, "Walk to the home to finish the preview.");
    assert_eq!(g.standing, 1);
    g.at = [-40., -20., 10.];
    until(&mut g, &mut h, PROMPT);
}

/// A house is not begun while pieces of the last one are still there.
#[test]
fn a_new_house_waits_until_the_old_one_is_gone() {
    let (mut g, mut h) = (Game::new(), Home::default());
    g.raise = Raise::Waiting;
    until(&mut g, &mut h, "Hold Y   Preview home");
    press(&mut g, &mut h);
    rest(&mut g, &mut h);
    assert!(g.standing == 0 && !h.idle() && g.told.is_empty());
    g.raise = Raise::Started;
    until(&mut g, &mut h, PROMPT);
    let (mut g, mut h) = (Game::new(), Home::default());
    g.load(&owned().0.file());
    g.raise = Raise::Waiting;
    rest(&mut g, &mut h);
    assert!(g.standing == 0 && g.told.is_empty());
    g.raise = Raise::Started;
    rest(&mut g, &mut h);
    assert_eq!(g.standing, 1);
}

#[test]
fn without_a_drawing_or_far_from_a_plot_nothing_happens() {
    for (drawing, at) in [(None, LAWN), (Some(draft(1)), AWAY)] {
        let (mut g, mut h) = (Game::new(), Home::default());
        (g.drawing, g.at) = (drawing, at);
        for _ in 0..10 {
            g.pressed = true;
            assert_eq!(g.step(&mut h), None);
            assert!(h.idle());
        }
        assert!(g.told.is_empty() && g.standing == 0 && g.file().lines.is_empty());
    }
}

fn owned() -> (Game, Home) {
    let (mut g, mut h) = previewed();
    press(&mut g, &mut h);
    rest(&mut g, &mut h);
    assert!(g.rec.home.is_some());
    (g, h)
}

#[test]
fn a_home_comes_and_goes_with_the_player() {
    let (mut g, mut h) = owned();
    g.at = [0., -349., 10.];
    g.step(&mut h);
    assert_eq!(g.standing, 1);
    g.at = [0., -351., 10.];
    g.step(&mut h);
    assert_eq!(g.standing, 0);
    g.at = [0., -300., 10.];
    rest(&mut g, &mut h);
    assert_eq!(g.standing, 0);
    g.at = [0., -270., 10.];
    rest(&mut g, &mut h);
    assert_eq!((g.standing, g.arrivals), (1, 0));
    // A save from before it has no house.
    let old = Game::new().file();
    g.load(&old);
    rest(&mut g, &mut h);
    assert_eq!((g.standing, g.cash), (0, START));
}

/// The save of a player with another house.
fn other() -> File {
    let mut g = owned().0;
    let deed = Deed { drawing: draft(2), ..(**g.rec.home.as_ref().unwrap()).clone() };
    g.rec.home = Some(Arc::new(deed));
    g.file()
}

/// Whatever comes to an owned house at any moment, one stands or none, and it
/// is back when that is over.
#[test]
fn an_owned_house_comes_back_after_everything() {
    type Change = fn(&mut Game);
    let changes: [(&str, Change, [bool; 2]); 7] = [
        // The house of a player in front of it, and of one 250 m away.
        ("load", |g| g.load(&g.file()), [true, true]),
        ("death", |g| g.at = AWAY, [false, false]),
        ("mission", |g| g.mission = true, [true, false]),
        ("scene", |g| g.scene = true, [true, true]),
        ("villa", |g| g.villa = true, [true, false]),
        ("full", |g| (g.work, g.raise) = (Work::Failed, Raise::Full), [false, false]),
        ("other", |g| g.load(&other()), [true, true]),
    ];
    let bought = owned().0.file();
    for (name, change, stays) in changes {
        for after in 0..14 {
            for (start, stays) in [LAWN, [0., -250., 10.]].into_iter().zip(stays) {
                let (mut g, mut h) = (Game::new(), Home::default());
                g.load(&bought);
                g.at = start;
                for _ in 0..after {
                    g.step(&mut h);
                }
                change(&mut g);
                rest(&mut g, &mut h);
                let what = format!("{name} after {after} at {start:?}");
                // The third look begins the house. One that was not begun
                // waits for the end of a mission, a scene or a visit to the
                // villa.
                let stands = stays && (after > 2 || matches!(name, "load" | "other"));
                assert_eq!(g.standing, i32::from(stands), "{what}");
                (g.mission, g.scene, g.villa, g.raise, g.at) = (false, false, false, Raise::Started, start);
                rest(&mut g, &mut h);
                assert!(g.standing == 1 && g.arrivals == 0 && g.fair() && g.charges.is_empty(), "{what}");
            }
        }
    }
}

const REBUILD: &str = "Hold Y   Build your home again";

/// The same save at a new start, with its owner 250 m away. The house is made
/// from there on, and no line shows.
fn coming() -> (Game, Home) {
    let (mut g, h) = (Game::new(), Home::default());
    g.load(&owned().0.file());
    (g.at, g.begun) = ([0., -250., 10.], 0);
    (g, h)
}

#[test]
fn a_house_that_cannot_be_planned_waits_for_the_button_or_the_next_visit() {
    const WHY: &str = "Your home needs a newer PandaMart. It is still yours.";
    for button in [true, false] {
        let (mut g, mut h) = coming();
        g.plan = Err(WHY.into());
        for _ in 0..120 {
            assert_eq!(g.step(&mut h), None);
        }
        // One look is enough, and the player hears of it when they are there.
        assert!(h.idle() && g.begun == 1 && g.told.is_empty(), "{} {:?}", g.begun, g.told);
        g.at = LAWN;
        assert_eq!(g.step(&mut h).as_deref(), Some(WHY));
        until(&mut g, &mut h, REBUILD);
        type Flag = fn(&mut Game) -> &mut bool;
        let flags: [Flag; 4] = [|g| &mut g.mission, |g| &mut g.scene, |g| &mut g.villa, |g| &mut g.drives];
        for change in flags {
            *change(&mut g) = true;
            g.pressed = true;
            assert_eq!(g.step(&mut h), None);
            *change(&mut g) = false;
            assert_eq!(g.step(&mut h).as_deref(), Some(REBUILD));
        }
        // The reason of another try is told anew.
        g.pressed = true;
        assert_eq!(g.step(&mut h).as_deref(), Some(WHY));
        assert_eq!((g.begun, g.told.iter().filter(|t| *t == WHY).count()), (2, 2), "{:?}", g.told);
        until(&mut g, &mut h, REBUILD);
        g.plan = Ok(Vec::new());
        rest(&mut g, &mut h);
        assert_eq!((g.standing, g.begun), (0, 2));
        if button {
            g.pressed = true;
            assert_eq!(g.step(&mut h).as_deref(), Some("Building your home."));
        } else {
            g.at = AWAY;
            g.step(&mut h);
            g.at = LAWN;
        }
        rest(&mut g, &mut h);
        assert!(g.standing == 1 && g.begun == 3 && g.asked == button && g.fair());
        assert!(g.step(&mut h).is_none(), "nothing to do any more");
    }
}

/// Objects that never come, at each of three houses in a row.
#[test]
fn only_the_last_house_that_failed_tells_the_player() {
    let (mut g, mut h) = coming();
    g.at = LAWN;
    while g.raised < 3 || g.standing > 0 {
        assert!(g.told.is_empty(), "{:?}", g.told);
        if g.standing > 0 {
            g.work = Work::Failed;
        }
        g.step(&mut h);
    }
    until(&mut g, &mut h, REBUILD);
    assert_eq!(g.told, ["Your home could not be built. It is still yours. Hold Y at its plot to try again."]);
    // They are one visit. The button is another.
    assert_eq!((g.raised, g.begun, g.standing), (3, 1, 0));
    g.pressed = true;
    rest(&mut g, &mut h);
    assert_eq!((g.raised, g.begun, g.standing), (4, 2, 1));
}

#[test]
fn a_house_that_has_to_be_planned_again_is_the_same_house() {
    let (mut g, mut h) = coming();
    g.raise = Raise::Again;
    rest(&mut g, &mut h);
    g.raise = Raise::Started;
    rest(&mut g, &mut h);
    assert_eq!((g.raised, g.begun, g.standing), (1, 1, 1));
    assert!(g.told.is_empty(), "{:?}", g.told);
}

#[test]
fn a_house_with_less_furniture_says_so_once() {
    let (mut g, mut h) = coming();
    (g.less, g.plan) = (true, Ok(vec!["the garden".into()]));
    rest(&mut g, &mut h);
    assert_eq!((g.standing, &g.told[..]), (1, &["Some furniture is missing for now.".to_owned()][..]));

    let (mut g, mut h) = (Game::new(), Home::default());
    (g.less, g.plan) = (true, Ok(vec!["the garden".into()]));
    until(&mut g, &mut h, "Preview home");
    press(&mut g, &mut h);
    until(&mut g, &mut h, "Some furniture is missing for now. Left out: the garden.");
    // It is for this visit only, so the page of the home does not have it.
    g.step(&mut h);
    assert_eq!(h.sale().unwrap().note.as_deref(), Some("Left out: the garden."));
}

#[test]
fn a_mission_waits_until_the_player_has_left() {
    for scene in [false, true] {
        let (mut g, mut h) = owned();
        // On the floor of the hall.
        g.at = [0., 8., 11.];
        (g.mission, g.scene, g.wanted) = (true, scene, true);
        rest(&mut g, &mut h);
        assert_eq!((g.standing, g.arrivals), (1, 0));
        g.at = [0., -99., 10.];
        rest(&mut g, &mut h);
        assert_eq!(g.standing, 1);
        g.at = [0., -101., 10.];
        rest(&mut g, &mut h);
        assert_eq!((g.standing, g.arrivals), (0, 0));
        g.at = LAWN;
        rest(&mut g, &mut h);
        assert_eq!(g.standing, 0);
        (g.mission, g.scene, g.wanted) = (false, false, false);
        rest(&mut g, &mut h);
        assert_eq!(g.standing, 1);
    }
}

#[test]
fn a_failed_house_goes_and_the_player_stands_on_the_ground() {
    let (mut g, mut h) = owned();
    g.at = [0., 8., 11.];
    (g.work, g.raise) = (Work::Failed, Raise::Full);
    g.step(&mut h);
    assert_eq!((g.standing, g.arrivals), (0, 1));
    g.at = LAWN;
    // The home stays bought and comes back when there is room.
    rest(&mut g, &mut h);
    assert!(g.standing == 0 && g.fair() && g.rec.home.is_some());
    g.raise = Raise::Started;
    rest(&mut g, &mut h);
    assert_eq!(g.standing, 1);
    // One reason and not one for every try.
    assert_eq!(g.told.iter().filter(|t| t.contains("Not enough space")).count(), 1, "{:?}", g.told);
}

#[test]
fn nothing_is_built_onto_the_player() {
    let (mut g, mut h) = (Game::new(), Home::default());
    g.at = [0., 8., 10.];
    press(&mut g, &mut h);
    press(&mut g, &mut h);
    until(&mut g, &mut h, "Step back from the plot.");
    rest(&mut g, &mut h);
    assert_eq!(g.standing, 0);
    g.at = LAWN;
    until(&mut g, &mut h, PROMPT);
}

#[test]
fn a_refused_drawing_says_why_and_can_be_tried_again() {
    let (mut g, mut h) = (Game::new(), Home::default());
    g.plan = Err("Make the house smaller.".into());
    until(&mut g, &mut h, "Preview home");
    press(&mut g, &mut h);
    until(&mut g, &mut h, "Make the house smaller.");
    g.plan = Ok(vec!["the garage".into(), "the furniture of the gym".into()]);
    until(&mut g, &mut h, "Hold Y   Preview home");
    press(&mut g, &mut h);
    until(&mut g, &mut h, "Left out: the garage, the furniture of the gym.");
    assert_eq!(g.arrivals, 0);
    // The phone says it too, for as long as the home can be bought there.
    g.step(&mut h);
    let note = h.sale().unwrap().note.clone();
    assert_eq!(note.as_deref(), Some("Left out: the garage, the furniture of the gym."));
    until(&mut g, &mut h, PROMPT);
    assert_eq!(h.sale().unwrap().note, note);

    let (mut g, mut h) = (Game::new(), Home::default());
    g.plan = Ok(["the garage", "the furniture of the bar", "some furniture of the hall"].map(String::from).to_vec());
    until(&mut g, &mut h, "Preview home");
    press(&mut g, &mut h);
    until(&mut g, &mut h, "Left out: the garage, the furniture of the bar and 1 more.");
    assert!(g.told.contains(&"Left out: the garage, the furniture of the bar, some furniture of the hall.".to_owned()));
}

#[test]
fn a_preview_on_an_island_says_how_to_get_there() {
    const WAY: &str = "Reach this plot by boat or helicopter.";
    for (without, line) in [(vec![], WAY.to_owned()), (vec!["the garage".to_owned()], format!("Left out: the garage. {WAY}"))] {
        let (mut g, mut h) = (Game::new(), Home::default());
        (g.way, g.plan) = (Some(WAY), Ok(without));
        until(&mut g, &mut h, "Preview home");
        press(&mut g, &mut h);
        until(&mut g, &mut h, &line);
        assert_eq!(g.told, [line]);
        until(&mut g, &mut h, PROMPT);
    }
}

#[test]
fn a_vehicle_in_the_way_refuses_the_preview() {
    let (mut g, mut h) = (Game::new(), Home::default());
    g.raise = Raise::Blocked;
    until(&mut g, &mut h, "Preview home");
    press(&mut g, &mut h);
    until(&mut g, &mut h, "A vehicle is in the way. Move it first.");
    assert!(g.standing == 0 && h.idle());
}

#[test]
fn a_save_keeps_a_home_it_cannot_read() {
    let (g, _) = owned();
    let good = g.file().lines;
    let read = |lines: &[String]| Records::read(lines);
    assert_eq!(read(&good).lines(), good);
    assert_eq!(read(&good), g.rec);
    let with = |a: &str, b: &str| good.iter().map(|l| l.replace(a, b)).collect::<Vec<_>>();
    for bad in [with("pm_house 1", "pm_house 2"), with("watson", "bluelake"), good[..good.len() - 1].to_vec(), with("2400000", "x")] {
        let r = read(&bad);
        assert!(r.home.is_none() && r.news.is_some() && r.lines() == bad, "{bad:?}");
    }
    // Lines of other things are none of ours.
    assert_eq!(read(&["pm_housekeeper 1".into(), "pm_architect 2 draft 1".into()]), Records::default());
}

#[test]
fn a_payment_in_a_save_is_settled_by_its_money() {
    use Phase::*;
    let (g, _) = owned();
    let deed = g.rec.home.clone().unwrap();
    let house = || Settled::House(deed.clone());
    let part = 800_000;
    let left = START - i64::from(part);
    let due = |phase| Due { before: START, cost: PRICE, deed: deed.clone(), phase, parts: vec![(left, part)], old: None };
    let price = i64::from(PRICE);
    let of = |phase, cash| settled(&due(phase), cash, false);
    assert_eq!(of(Asked, START), Settled::Nothing);
    assert_eq!(of(Asked, START - price), house());
    assert_eq!(of(Asked, left), Settled::Back(part));
    // A wage was paid beside it.
    assert_eq!(of(Asked, START - price - 500), house());
    // The money of a moment before the lines.
    assert_eq!((of(Paid, START), of(Paid, left)), (Settled::Nothing, Settled::Back(part)));
    assert_eq!((of(Owed(PRICE), START - price), of(Returned(PRICE), START - price)), (Settled::Back(PRICE), Settled::Back(PRICE)));
    assert_eq!((of(Owed(PRICE), left), of(Returned(PRICE), left)), (Settled::Back(part), Settled::Back(part)));
    assert_eq!((of(Owed(PRICE), START), of(Returned(PRICE), START)), (Settled::Nothing, Settled::Nothing));
    // Never more comes back than was taken.
    assert_eq!(of(Owed(part), START - 5_000_000), Settled::Back(part));
    // Nor less, when something else came in just now, but only the rest when
    // it is on its way back.
    assert_eq!(of(Owed(PRICE), START - price + 960_000), Settled::Back(PRICE));
    assert_eq!(of(Returning(PRICE), START - price + 960_000), Settled::Back(PRICE - 960_000));
    // What came in or went out after the payment does not change it, and the
    // money of the same moment leaves no doubt.
    for other in [-960_000, 0, 960_000, price - 1, price, 5_000_000] {
        let cash = START - price + other;
        assert_eq!(settled(&due(Paid), cash, true), house());
        assert_eq!(settled(&due(Owed(PRICE)), cash, true), Settled::Back(PRICE));
        assert_eq!(settled(&due(Returned(PRICE)), cash, true), Settled::Nothing);
        if cash != START && cash != left {
            assert_eq!(of(Paid, cash), house());
        }
    }
    for phase in [Asked, Paid, Owed(PRICE), Returning(PRICE), Returned(PRICE)] {
        for parts in [vec![], vec![(left, part), (-5, 1)]] {
            let r = Records { due: Some(Due { parts, ..due(phase) }), ..Records::default() };
            assert_eq!(Records::read(&r.lines()), r);
        }
    }
}

/// The player reads what a load did to a payment, wherever they are.
#[test]
fn a_load_says_what_became_of_a_payment() {
    let (mut g, mut h) = previewed();
    press(&mut g, &mut h);
    g.at = AWAY;
    // Before the money moved, with a part of it gone, and the money back.
    let tests: [(i64, &[&str]); 3] = [
        (START, &["Home not bought. This save is from before the payment."]),
        (START - 800_000, &["Home not bought. Your money is coming back.", "Your money is back."]),
        (START - i64::from(PRICE), &[]),
    ];
    let lines = g.rec.lines();
    for (cash, texts) in tests {
        let (mut g, mut h) = (Game::new(), Home::default());
        g.at = AWAY;
        g.load(&File { cash, lines: lines.clone(), sure: false });
        let mut read: Vec<String> = Vec::new();
        for _ in 0..60 {
            if let Some(line) = g.step(&mut h).filter(|l| read.last() != Some(l)) {
                read.push(line);
            }
        }
        assert_eq!((&read[..], &g.told[..]), (&texts.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>()[..], &read[..]));
        assert!(g.fair());
    }
    // A home that this version cannot read.
    let (mut g, mut h) = (Game::new(), Home::default());
    g.at = AWAY;
    g.load(&File { cash: START, lines: vec!["pm_house 9 home".into()], sure: true });
    g.step(&mut h);
    assert_eq!(g.step(&mut h).as_deref(), Some("This save holds a home that needs a newer PandaMart."));
}

#[test]
fn a_second_try_right_after_a_refund_is_written_down_too() {
    // The note about the first one ends in the middle of some of these.
    for wait in 0..24 {
        let (mut g, mut h) = previewed();
        g.purse = 1_000_000;
        press(&mut g, &mut h);
        until(&mut g, &mut h, "Your money is coming back.");
        until(&mut g, &mut h, PROMPT);
        assert_eq!(g.cash, START);
        for _ in 0..wait {
            g.step(&mut h);
        }
        press(&mut g, &mut h);
        assert_eq!(g.charges, [PRICE; 2]);
        while g.job.is_some() {
            assert!(g.rec.due.is_some(), "{wait}");
            g.step(&mut h);
        }
        rest(&mut g, &mut h);
        assert!(g.rec.home.is_some() && g.fair() && g.rec.due.is_none(), "{wait}");
    }
}

/// By how much the new drawing costs more.
const MORE: u32 = 300_000;

const CHANGE: &str = "Open PandaMart on your phone to change your home.";

/// The preview of a new drawing stands in place of the owned house.
fn redrawn(price: u32) -> (Game, Home) {
    let (mut g, mut h) = owned();
    (g.drawing, g.price) = (Some(draft(2)), price);
    g.charges.clear();
    g.told.clear();
    until(&mut g, &mut h, "Hold Y   Preview changes");
    press(&mut g, &mut h);
    until(&mut g, &mut h, if price > PRICE { CHANGE } else { "Hold Y   Change home at no cost" });
    (g, h)
}

fn drawn(g: &Game) -> u8 {
    let home = &g.rec.home.as_ref().unwrap().drawing;
    (1..4).find(|&n| *home == draft(n)).unwrap()
}

#[test]
fn a_change_costs_only_the_increase() {
    let (mut g, mut h) = redrawn(PRICE + MORE);
    let sale = h.sale().unwrap();
    assert_eq!((sale.price, sale.change, sale.not.as_deref()), (MORE, true, None));
    assert_eq!((drawn(&g), g.charges.len()), (1, 0));
    press(&mut g, &mut h);
    rest(&mut g, &mut h);
    assert_eq!((drawn(&g), &g.charges[..], g.standing), (2, &[MORE][..], 1));
    assert!(g.fair() && g.rec.due.is_none() && g.told.last().unwrap() == "Home changed.");

    // Less costs nothing and gives nothing back, and what was paid once is
    // not paid again.
    (g.drawing, g.price) = (Some(draft(3)), PRICE - MORE);
    until(&mut g, &mut h, "Preview changes");
    press(&mut g, &mut h);
    until(&mut g, &mut h, "Hold Y   Change home at no cost");
    press(&mut g, &mut h);
    rest(&mut g, &mut h);
    assert_eq!((drawn(&g), g.charges.len()), (3, 1));
    (g.drawing, g.price) = (Some(draft(2)), PRICE + MORE);
    until(&mut g, &mut h, "Preview changes");
    press(&mut g, &mut h);
    until(&mut g, &mut h, "at no cost");
    press(&mut g, &mut h);
    rest(&mut g, &mut h);
    assert_eq!((drawn(&g), g.charges.len(), g.rec.home.as_ref().unwrap().price), (2, 1, PRICE + MORE));
    assert!(g.fair());
}

/// The old house does not go before the new one can be built.
#[test]
fn the_old_house_stays_when_the_change_is_refused() {
    let tests: [(fn(&mut Game), &str); 2] = [
        (|g| g.plan = Err("Make the house smaller.".into()), "Make the house smaller."),
        (|g| g.vehicle = true, "A vehicle is in the way. Move it first."),
    ];
    for (change, why) in tests {
        let (mut g, mut h) = owned();
        g.drawing = Some(draft(2));
        until(&mut g, &mut h, "Preview changes");
        change(&mut g);
        g.pressed = true;
        until(&mut g, &mut h, why);
        for _ in 0..60 {
            g.step(&mut h);
            assert_eq!((g.standing, g.work), (1, Work::Done), "{why}");
        }
        assert!(drawn(&g) == 1 && g.fair());
    }
    // In the house, on a mission or with the same drawing there is no prompt.
    let tests: [fn(&mut Game); 4] = [
        |g| g.at = [0., 8., 11.],
        |g| g.mission = true,
        |g| g.at = [0., -80., 10.],
        |g| g.drawing = Some(draft(1)),
    ];
    for change in tests {
        let (mut g, mut h) = owned();
        g.drawing = Some(draft(2));
        change(&mut g);
        for _ in 0..20 {
            g.pressed = true;
            assert_eq!(g.step(&mut h), None);
        }
        assert!(g.standing == 1 && drawn(&g) == 1);
    }
}

#[test]
fn stopped_at_any_point_a_change_leaves_the_old_house_or_the_new_one() {
    use Stop::*;
    for price in [PRICE + MORE, PRICE - MORE] {
        let mut outcomes = [0; 2];
        for stop in [Now, Torn, Older, Death, Mission, Scene, Wanted, Villa, Full, Record, Redrawn, Poor] {
            for after in 0..34 {
                for later in [false, true] {
                    let (mut g, mut h) = redrawn(price);
                    let old = owned().0.file();
                    let mut before = g.cash;
                    if matches!(stop, Torn) && later {
                        g.purse = 100_000;
                    }
                    g.confirm(&h);
                    for _ in 0..after {
                        before = g.cash;
                        g.step(&mut h);
                    }
                    match stop {
                        Now | Torn | Older => {
                            let f = match stop {
                                Now => g.file(),
                                Torn => File { cash: before, sure: false, ..g.file() },
                                _ => old,
                            };
                            if later {
                                rest(&mut g, &mut h);
                            }
                            g.load(&f);
                        }
                        Death => g.at = AWAY,
                        Mission => g.mission = true,
                        Scene => g.scene = true,
                        Wanted => g.wanted = true,
                        Villa => g.villa = true,
                        Full => (g.work, g.raise) = (Work::Failed, Raise::Full),
                        Record => g.records = false,
                        Redrawn => g.drawing = Some(draft(3)),
                        Poor => g.purse = 200_000,
                    }
                    rest(&mut g, &mut h);
                    let what = format!("{stop:?} after {after}, {later}: {} {:?}", g.cash, g.told);
                    assert!(g.fair() && g.rec.due.is_none() && g.job.is_none(), "{what}");
                    assert!(g.charges.iter().all(|&c| c == MORE), "{what}");
                    outcomes[usize::from(drawn(&g) == 2)] += 1;
                    // The home of this save is there again afterwards.
                    let f = g.file();
                    g.load(&f);
                    (g.mission, g.scene, g.villa, g.raise, g.at) = (false, false, false, Raise::Started, LAWN);
                    rest(&mut g, &mut h);
                    assert!(g.fair() && g.standing == 1 && g.arrivals == 0, "loaded again, {what}");
                }
            }
        }
        assert!(outcomes.iter().all(|&n| n > 50), "{price}: {outcomes:?}");
    }
}

#[test]
fn the_old_house_comes_back_when_the_player_walks_away_or_draws_again() {
    let changes: [fn(&mut Game); 3] = [
        |g| g.at = [0., -130., 10.],
        |g| g.drawing = Some(draft(3)),
        |g| (g.work, g.parts) = (Work::Failed, 0),
    ];
    for change in changes {
        let (mut g, mut h) = redrawn(PRICE + MORE);
        change(&mut g);
        g.step(&mut h);
        assert_eq!(g.standing, 0);
        rest(&mut g, &mut h);
        assert!(g.standing == 1 && h.stands() && drawn(&g) == 1 && g.fair() && g.charges.is_empty());
    }
}

#[test]
fn a_change_on_its_way_is_saved_with_the_old_house() {
    let (g, _) = owned();
    let old = g.rec.home.clone().unwrap();
    let deed = g.deed(PRICE + MORE, &draft(2));
    let due = Due { before: START, cost: MORE, deed: deed.clone(), phase: Phase::Asked, parts: Vec::new(), old: Some(old.clone()) };
    // The new house is already in the memory of the mod.
    let lines = Records { home: Some(deed.clone()), due: Some(due.clone()), ..Records::default() }.lines();
    let read = Records::read(&lines);
    assert_eq!(read, Records { home: Some(old.clone()), due: Some(due), ..Records::default() });
    assert_eq!(read.lines(), lines);
    for (cash, home) in [(START, &old), (START - i64::from(MORE), &deed)] {
        let mut r = read.clone();
        r.settle(cash, false);
        assert_eq!((r.home.as_ref(), r.due), (Some(home), None));
    }
    let mut r = read.clone();
    r.settle(START - 100_000, false);
    assert_eq!((r.home.as_ref(), r.due.as_ref().unwrap().phase), (Some(&old), Phase::Owed(100_000)));
    // Half of it is no home.
    let half = lines[..lines.len() - 1].to_vec();
    assert_eq!(Records::read(&half).lines(), half);
}
