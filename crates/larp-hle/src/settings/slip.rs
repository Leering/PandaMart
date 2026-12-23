//! What a payment needs besides its price: a slip from the phone's page.
//!
//! A home for $2,283,000 was paid by two holds of Y while no picture showed its
//! price, neither on the button nor on the bottom line, though the title had
//! taken both (run homescout-20261222-172935-155). So the page itself has to have
//! been on the phone's screen with this price, and only "Buy" on that page writes
//! a slip. A charge takes it, once.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use larp_gpu::phonescreen::{self, Offer};

/// The price is on the phone's screen for so long before "Buy" is pressed.
const READ: Duration = Duration::from_millis(500);
/// The game takes it at one of its next ticks, ten a second.
const GOOD_FOR: Duration = Duration::from_secs(5);

/// One payment of one price. Only [`take`] gives one away.
#[derive(Debug, PartialEq)]
pub struct Slip(Offer);

impl Slip {
    pub fn price(&self) -> u64 {
        self.0.price
    }
}

struct Desk {
    /// What "Buy" was pressed for, and when.
    slip: Option<(Offer, Instant)>,
}

static DESK: Mutex<Desk> = Mutex::new(Desk { slip: None });

fn desk() -> MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(|e| e.into_inner())
}

impl Desk {
    /// "Buy" went down at `now` on the page with `offer`, which the phone shows
    /// since `drawn`. Whatever was asked for before is void.
    fn press(&mut self, offer: Offer, drawn: Option<Instant>, now: Instant) -> bool {
        self.slip = drawn.filter(|&since| now.saturating_duration_since(since) >= READ).map(|_| (offer, now));
        self.slip.is_some()
    }

    /// The page shows this offer now, or none.
    fn shows(&mut self, offer: Option<Offer>) {
        self.slip.take_if(|s| offer != Some(s.0));
    }

    /// The slip for `key` is gone afterwards, whatever its price and age.
    fn take(&mut self, key: u32, price: u64, now: Instant) -> Option<Slip> {
        let (offer, at) = self.slip.take_if(|s| s.0.key == key)?;
        (offer.price == price && now.saturating_duration_since(at) <= GOOD_FOR).then_some(Slip(offer))
    }
}

/// "Buy" was pressed on the page with this offer. False when the price was not
/// there for long enough, and then nothing is asked for.
pub(in crate::settings) fn press(offer: Offer) -> bool {
    let drawn = phonescreen::drawn(offer);
    let now = Instant::now();
    let read = drawn.map_or(0, |since| now.saturating_duration_since(since).as_millis());
    let good = desk().press(offer, drawn, now);
    tracing::info!("slip: Buy pressed for {:#x} at ${}, on the phone for {read} ms: {}", offer.key, offer.price, if good { "written" } else { "too soon" });
    good
}

/// The app's page changed, or it closed (None).
pub(in crate::settings) fn shows(offer: Option<Offer>) {
    desk().shows(offer);
}

/// The slip for `key` if it is for exactly this price.
pub fn take(key: u32, price: u64) -> Option<Slip> {
    desk().take(key, price, Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Offer = Offer { key: 7, price: 2_283_000 };

    fn at(t: Instant, ms: u64) -> Instant {
        t + Duration::from_millis(ms)
    }

    #[test]
    fn a_price_is_read_for_half_a_second_before_the_press() {
        let t = Instant::now();
        for (drawn, press, good) in [(None, 900, false), (Some(0), 0, false), (Some(0), 499, false), (Some(0), 500, true), (Some(400), 899, false), (Some(400), 900, true)] {
            let mut d = Desk { slip: None };
            assert_eq!(d.press(HOME, drawn.map(|ms| at(t, ms)), at(t, press)), good);
            assert_eq!(d.take(7, 2_283_000, at(t, press)), good.then_some(Slip(HOME)));
        }
        // A press that came too soon also ends the one before it.
        let mut d = Desk { slip: None };
        assert!(d.press(HOME, Some(t), at(t, 600)));
        assert!(!d.press(HOME, Some(at(t, 700)), at(t, 800)));
        assert_eq!(d.take(7, 2_283_000, at(t, 800)), None);
    }

    #[test]
    fn a_slip_pays_once_and_only_its_own_price() {
        let t = Instant::now();
        let written = || {
            let mut d = Desk { slip: None };
            assert!(d.press(HOME, Some(t), at(t, 600)));
            d
        };
        let mut d = written();
        assert_eq!(d.take(7, 2_283_000, at(t, 700)).map(|s| s.price()), Some(2_283_000));
        assert_eq!(d.take(7, 2_283_000, at(t, 700)), None);
        // The price has changed since. The old one does not pay any more.
        for price in [0, 2_282_999, 2_283_001, 4_328_000] {
            let mut d = written();
            assert_eq!(d.take(7, price, at(t, 700)), None);
            assert_eq!(d.take(7, 2_283_000, at(t, 700)), None);
        }
        // Another plot, with the same price, does not get it.
        let mut d = written();
        assert_eq!(d.take(8, 2_283_000, at(t, 700)), None);
        assert!(d.take(7, 2_283_000, at(t, 700)).is_some());
    }

    #[test]
    fn a_slip_ends_after_five_seconds_and_with_its_page() {
        let t = Instant::now();
        let written = || {
            let mut d = Desk { slip: None };
            assert!(d.press(HOME, Some(t), at(t, 600)));
            d
        };
        assert!(written().take(7, 2_283_000, at(t, 5_600)).is_some());
        assert_eq!(written().take(7, 2_283_000, at(t, 5_601)), None);
        for page in [None, Some(Offer { price: 2_500_000, ..HOME }), Some(Offer { key: 8, ..HOME })] {
            let mut d = written();
            d.shows(page);
            assert_eq!(d.take(7, 2_283_000, at(t, 700)), None);
        }
        // Drawn again with a notice or other cash in the corner.
        let mut d = written();
        d.shows(Some(HOME));
        assert!(d.take(7, 2_283_000, at(t, 700)).is_some());
    }
}
