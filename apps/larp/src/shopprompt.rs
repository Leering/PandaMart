//! The one line the mod shows where the player stands, and where a held Y
//! goes (merge of 2026-12-11). Three kinds of spot offer a line: a door of a
//! bought property (shopentry.rs), a business's takings (business.rs) and an
//! empire spot, an operation or a buyer (shopempire.rs). Each offers its
//! line on its own ticks with how far the spot is; the NEAREST fresh offer
//! is shown (larp's overlay, `settings::shop::set_door`), so two spots never
//! fight: one line, one owner. A Y held at a "Hold Y" line (the menu's rule:
//! the title gets no Y while such a line shows) belongs to the source whose
//! line was showing at that moment, whatever its line says by the time it
//! asks; an unclaimed press is forgotten after 1.5 s. No business or empire
//! line while the title's clock stands still (its pause menu, run 106).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use larp_hle::settings::shop as menu;

/// Who offers a line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Source {
    Door = 0,
    Business = 1,
    Empire = 2,
    /// Things to do at home: sleep, eat, shower, work out (shophome.rs).
    Home = 3,
    /// The cash stash in the main home (shopstash.rs).
    Stash = 4,
    /// A yacht's bartender and the yacht's notices (shopyacht.rs).
    Yacht = 5,
    /// The bodyguards' lines: one killed, one gone unpaid, wages paid
    /// (shopguards.rs; offered at distance 0 for 6 s, anywhere).
    Guards = 6,
    /// The bribes' lines: the look-away begins and ends (shopbribes.rs).
    Bribes = 7,
    /// The parking lot's lines: park here, for sale, parked (shoplot.rs).
    Lot = 8,
    Ride = 9,
    Chauffeur = 10,
    IslandSafe = 11,
    ArmsDealer = 12,
    Architect = 13,
    /// Preview and purchase of a home on a building plot (shophouse.rs).
    Plot = 14,
}

const SOURCES: [Source; 15] = [Source::Door, Source::Business, Source::Empire, Source::Home, Source::Stash, Source::Yacht, Source::Guards, Source::Bribes, Source::Lot, Source::Ride, Source::Chauffeur, Source::IslandSafe, Source::ArmsDealer, Source::Architect, Source::Plot];

/// An offer older than this is no longer shown (each source offers every
/// 100-150 ms while it runs).
const FRESH: Duration = Duration::from_millis(600);
/// A press nobody claimed in this time is dropped.
const PRESS_KEPT: Duration = Duration::from_millis(1500);

struct Offer {
    dist: f32,
    line: String,
    at: Instant,
}

struct State {
    offers: [Option<Offer>; SOURCES.len()],
    /// The source whose line shows.
    shown: Option<Source>,
    presses: [Option<Instant>; SOURCES.len()],
}

static STATE: Mutex<State> = Mutex::new(State { offers: [const { None }; SOURCES.len()], shown: None, presses: [None; SOURCES.len()] });

/// The line that shows, which keeps its amount while Y is down at it. The
/// stash goes to its next amount every 2.5 s, and a load can grow.
struct Keep {
    down: bool,
    last: Option<(Source, String)>,
    kept: Option<(Source, String)>,
}

static KEEP: Mutex<Keep> = Mutex::new(Keep { down: false, last: None, kept: None });

impl Keep {
    /// What shows for `line`, the best offer now. A press belongs to the line
    /// that showed before it.
    fn show(&mut self, line: Option<(Source, String)>, down: bool) -> Option<(Source, String)> {
        use crate::shophud::kept;
        let was = std::mem::replace(&mut self.down, down);
        if !down {
            self.kept = None;
        } else if !was {
            self.kept = self.last.clone().filter(|(src, l)| kept(*src, l));
        }
        // It goes when the place has something else to say.
        let same = |k: &(Source, String)| line.as_ref().is_some_and(|(src, l)| *src == k.0 && kept(*src, l));
        self.kept = self.kept.take().filter(same);
        self.last = self.kept.clone().or(line);
        self.last.clone()
    }
}

/// The line of the last hold that counted.
static HELD: Mutex<Option<(Source, String)>> = Mutex::new(None);

/// The line that the hold was at which `pressed(src)` has just told of. Its
/// amount may no longer be the one that is offered.
pub(crate) fn held_line(src: Source) -> Option<String> {
    HELD.lock().unwrap_or_else(|e| e.into_inner()).take_if(|h| h.0 == src).map(|h| h.1)
}

/// A press the menu saw is given to the source whose line showed.
fn take_press(s: &mut State) {
    if menu::door_pressed() {
        KEEP.lock().unwrap_or_else(|e| e.into_inner()).kept = None;
        let line = s.shown.and_then(|src| s.offers[src as usize].as_ref()).map(|o| o.line.clone());
        let line = s.shown.zip(line).map(|(src, l)| (src, crate::shophud::counts(src, &l)));
        match s.shown {
            Some(src) if matches!(line, Some((_, None))) => {
                tracing::info!("prompt: Y held at the {src:?} line with no price on the screen; dropped");
            }
            Some(src) => {
                s.presses[src as usize] = Some(Instant::now());
                *HELD.lock().unwrap_or_else(|e| e.into_inner()) = line.and_then(|(src, l)| Some((src, l?)));
                tracing::info!("prompt: Y held at the {src:?} line");
            }
            None => tracing::info!("prompt: Y held with no line showing; dropped"),
        }
    }
}

// Producers run on different ticks. Withdrawing the stash offer can
// expose a cached deck action for one frame while the phone already
// owns Y. Drop those actions and their presses at selection time.
fn clear_phone_actions(s: &mut State) {
    for src in [Source::Stash, Source::Yacht, Source::IslandSafe, Source::ArmsDealer, Source::Architect, Source::Plot] {
        let i = src as usize;
        s.presses[i] = None;
        if s.offers[i].as_ref().is_some_and(|o| o.line.starts_with("Hold Y")) {
            s.offers[i] = None;
        }
    }
}

fn phone_active() -> bool {
    menu::phone() || menu::screen() != menu::Screen::Away
}

/// The nearest fresh offer becomes the line.
fn resolve(s: &mut State) {
    if phone_active() { clear_phone_actions(s); }
    let paused = crate::shopclock::standing();
    let winner = SOURCES
        .iter()
        .copied()
        // The pause rule is the businesses' and the empire's (run 106); a
        // door's line shows as before the merge (a way out of a home must
        // never hide).
        .filter(|&src| {
            // A busy street can delay the maker between two pickup ticks.
            // A stopped ride also clears its offer explicitly on departure.
            let fresh = if matches!(src, Source::Ride | Source::Chauffeur) { PRESS_KEPT } else { FRESH };
            !(paused && src != Source::Door) && s.offers[src as usize].as_ref().is_some_and(|o| o.at.elapsed() < fresh)
        })
        .min_by(|a, b| {
            // A home's door line counts 1 m farther than it is when another
            // line competes (run 206: a Hold Y at the motel's bed, 1 m from
            // the door's inside point, left the home); standing at the door
            // still shows it.
            let far = |src: Source| s.offers[src as usize].as_ref().map_or(f32::MAX, |o| o.dist + if src == Source::Door { 1.0 } else { 0.0 });
            far(*a).total_cmp(&far(*b))
        });
    if winner != s.shown {
        tracing::info!(
            "prompt: {} ({})",
            winner.map_or_else(|| "no line".to_owned(), |w| format!("the {w:?} line shows")),
            winner.and_then(|w| s.offers[w as usize].as_ref()).map_or("", |o| o.line.as_str())
        );
    }
    s.shown = winner;
    let line = winner.and_then(|w| s.offers[w as usize].as_ref().map(|o| (w, o.line.clone())));
    let line = KEEP.lock().unwrap_or_else(|e| e.into_inner()).show(line, menu::y_down());
    menu::set_door(line.as_ref().map(|l| l.1.clone()));
    // The title's own prompt or objective line shows it (shophud.rs).
    crate::shophud::want(line);
}

/// What `src` offers where the player stands now: how far its spot is
/// (flat metres) and its line, or none. Called on each of its ticks.
pub(crate) fn offer(src: Source, what: Option<(f32, String)>) {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    take_press(&mut s);
    s.offers[src as usize] = what.map(|(dist, line)| Offer { dist, line, at: Instant::now() });
    resolve(&mut s);
}

/// Used only from the private road test, after the walk. A press can
/// only go to the exact door currently offered to the player.
pub(crate) fn test_door(line: &str, press: bool) -> bool {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let i = Source::Door as usize;
    let shown = s.shown == Some(Source::Door)
        && s.offers[i].as_ref().is_some_and(|o| o.line == line && o.at.elapsed() < FRESH);
    if shown && press {
        s.presses[i] = Some(Instant::now());
    }
    shown
}

/// Whether Y was held at `src`'s line since its last call.
pub(crate) fn pressed(src: Source) -> bool {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    take_press(&mut s);
    let fresh = s.presses[src as usize].take().is_some_and(|t| t.elapsed() < PRESS_KEPT);
    fresh && !(matches!(src, Source::Yacht | Source::Stash | Source::IslandSafe | Source::ArmsDealer | Source::Architect | Source::Plot) && phone_active())
}

#[test]
fn an_amount_stays_on_the_button_while_y_is_down() {
    let line = |src, text: &str| Some((src, format!("Hold Y   {text}")));
    for (src, first, next, over) in [
        (Source::Stash, "Stash $10,000", "Stash $100,000", "Counting the cash."),
        (Source::Empire, "Sell 3 pills for $900 (6.7 km from the dock)", "Sell 5 pills for $1,500 (6.7 km from the dock)", "Selling 3 pills for $900."),
    ] {
        let (first, next, over) = (line(src, first), line(src, next), Some((src, over.to_owned())));
        let mut k = Keep { down: false, last: None, kept: None };
        assert_eq!(k.show(first.clone(), false), first);
        // Y went down between the two looks, so it was at the first line.
        assert_eq!(k.show(next.clone(), true), first);
        assert_eq!(k.show(next.clone(), true), first);
        // Let go, and down again at the new one.
        assert_eq!(k.show(next.clone(), false), next);
        assert_eq!(k.show(first.clone(), true), next);
        // The place says something else, or another place is nearer.
        assert_eq!(k.show(over.clone(), true), over);
        assert_eq!(k.show(first.clone(), true), first);
        assert_eq!(k.show(next.clone(), true), next);
        assert_eq!(k.show(next.clone(), false), next);
        assert_eq!(k.show(line(Source::Door, "Leave"), true), line(Source::Door, "Leave"));
    }
    // A house has one price. A new one shows at once and needs a new hold.
    let mut k = Keep { down: false, last: None, kept: None };
    k.show(line(Source::Plot, "Buy home for $2,400,000"), false);
    let new = line(Source::Plot, "Buy home for $2,500,000");
    assert_eq!(k.show(new.clone(), true), new);
}

#[test]
fn opening_phone_drops_cached_ship_actions_without_hiding_the_exit_or_receipt() {
    let mut s = State {
        offers: [const { None }; SOURCES.len()],
        presses: [Some(Instant::now()); SOURCES.len()],
        shown: Some(Source::Stash),
    };
    let line = |text: &str| Some(Offer { line: text.into(), dist: 0., at: Instant::now() });
    let (stash, deck, door) = (Source::Stash as usize, Source::Yacht as usize, Source::Door as usize);
    s.offers[stash] = line("Hold Y   Stash $10,000");
    s.offers[deck] = line("Hold Y   Go below");
    s.offers[door] = line("Hold Y   Leave");
    clear_phone_actions(&mut s);
    for i in [stash, deck] {
        assert!(s.offers[i].is_none() && s.presses[i].is_none());
    }
    assert!(s.offers[door].is_some() && s.presses[door].is_some());
    s.offers[stash] = line("$10,000 stashed.");
    s.offers[deck] = line("We have arrived.");
    clear_phone_actions(&mut s);
    assert!(s.offers[stash].is_some() && s.offers[deck].is_some());
}
