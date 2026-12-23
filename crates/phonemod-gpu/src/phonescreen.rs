//! Pages, photos and icon geometry shared with the built-in shop. The DLL
//! can display the same frame either on the phone or in its owned window.
#[path = "../../larp-gpu/src/phonescreen/page.rs"]
mod page;
#[path = "../../larp-gpu/src/phonescreen/png.rs"]
mod png;
#[cfg(windows)]
#[path = "../../larp-gpu/src/phonescreen/text.rs"]
mod text;
#[cfg(target_os = "linux")]
pub mod text;
#[cfg(target_os = "linux")]
pub use page::{draw, region};
#[cfg(target_os = "linux")]
pub use png::icon_rgba;
pub use page::{Offer, Page, Row, RowKind, Showroom, panda_icon_png};

static FURNITURE_PHOTOS: &[&[u8]] = include!(concat!(env!("OUT_DIR"), "/furniture_photos.rs"));

use std::sync::{Arc, Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub struct Frame {
    pub number: u64,
    pub rgba: Vec<[u8; 4]>,
    pub regions: Vec<[u32; 4]>,
    pub icon: bool,
    pub offer: Option<Offer>,
}
static PAGE: Mutex<Option<Page>> = Mutex::new(None);
const TEXTURE_TIMEOUT: Duration = Duration::from_millis(600);
/// The page is copied about 48 times a second. Longer than this without a copy
/// and the player may have seen something else in between.
const OFFER_GAP: Duration = Duration::from_millis(250);

// Painting a new tab is asynchronous. A pending page does not mean the
// phone has stopped accepting copies. Keep the last successful copy across
// page changes, and allow one timeout for the first upload on opening.
#[derive(Default)]
struct Display {
    frame: Option<Arc<Frame>>,
    last_texture: Option<Instant>,
    /// The offer on the phone's own screen: since when, and its last copy.
    offer: Option<(Offer, Instant, Instant)>,
}

impl Display {
    fn publish(&mut self, frame: Frame, now: Instant) {
        if frame.icon {
            self.last_texture = None;
        } else {
            self.last_texture.get_or_insert(now);
        }
        if self.offer.is_some_and(|o| frame.offer != Some(o.0)) {
            self.offer = None;
        }
        self.frame = Some(Arc::new(frame));
    }

    fn copied(&mut self, n: u64, now: Instant) {
        // Ignore late callbacks after closing the app or replacing a frame.
        let Some(frame) = self.frame.as_ref().filter(|f| !f.icon && f.number == n) else { return };
        self.last_texture = Some(now);
        self.offer = frame.offer.map(|offer| {
            let since = self.drawn(offer, now).unwrap_or(now);
            (offer, since, now)
        });
    }

    /// Since when this offer is on the phone's own screen without a gap. A new
    /// picture with the same offer goes on, one with another price does not.
    /// The mod's own window does not count.
    fn drawn(&self, offer: Offer, now: Instant) -> Option<Instant> {
        self.offer
            .filter(|&(o, _, last)| o == offer && now.saturating_duration_since(last) < OFFER_GAP)
            .map(|(_, since, _)| since)
    }

    fn window(&self, forced: bool, now: Instant) -> Option<Arc<Frame>> {
        let frame = self.frame.as_ref()?;
        if frame.icon || (!forced && self.last_texture.is_some_and(|t| now.saturating_duration_since(t) < TEXTURE_TIMEOUT)) {
            return None;
        }
        Some(Arc::clone(frame))
    }
}

static DISPLAY: Mutex<Display> = Mutex::new(Display { frame: None, last_texture: None, offer: None });
static NUMBER: AtomicU64 = AtomicU64::new(0);
static WATCH: AtomicBool = AtomicBool::new(false);
static ON_PHONE: AtomicBool = AtomicBool::new(true);
static PAINTER: OnceLock<std::thread::Thread> = OnceLock::new();

pub fn watch(on: bool) { WATCH.store(on, Ordering::Release); }
pub fn found() -> bool { WATCH.load(Ordering::Acquire) }
/// Whether a page can get onto the phone's own screen, or only into a window.
pub fn on_phone() -> bool { ON_PHONE.load(Ordering::Acquire) }
pub fn set_on_phone(on: bool) { ON_PHONE.store(on, Ordering::Release); }
pub fn number() -> u64 { NUMBER.load(Ordering::Acquire) }
pub fn copied(n: u64) {
    DISPLAY.lock().unwrap_or_else(|e| e.into_inner()).copied(n, Instant::now());
}

/// Since when the phone shows this offer without a gap, or None.
pub fn drawn(offer: Offer) -> Option<Instant> {
    DISPLAY.lock().unwrap_or_else(|e| e.into_inner()).drawn(offer, Instant::now())
}

/// Check the frame and the timeout together so a repaint cannot race the decision.
pub fn window_frame(forced: bool) -> Option<Arc<Frame>> {
    DISPLAY.lock().unwrap_or_else(|e| e.into_inner()).window(forced, Instant::now())
}

pub fn current() -> Option<Arc<Frame>> {
    DISPLAY.lock().unwrap_or_else(|e| e.into_inner()).frame.clone()
}

pub fn hide() {
    let mut slot = PAGE.lock().unwrap_or_else(|e| e.into_inner());
    if slot.take().is_some() {
        NUMBER.fetch_add(1, Ordering::Release);
        *DISPLAY.lock().unwrap_or_else(|e| e.into_inner()) = Display::default();
    }
}

pub fn show(page: Page) {
    let mut slot = PAGE.lock().unwrap_or_else(|e| e.into_inner());
    if slot.as_ref() == Some(&page) { return; }
    // Invalidate the previous paint before clearing its frame. The painter
    // checks this number under DISPLAY and reads the new page under PAGE.
    NUMBER.fetch_add(1, Ordering::Release);
    if slot.as_ref().is_some_and(|old| old.home_icon != page.home_icon) {
        *DISPLAY.lock().unwrap_or_else(|e| e.into_inner()) = Display::default();
    }
    *slot = Some(page);
    drop(slot);
    PAINTER.get_or_init(|| std::thread::spawn(paint).thread().clone()).unpark();
}

fn paint() {
    loop {
        std::thread::park();
        let (n, page) = {
            let request = PAGE.lock().unwrap_or_else(|e| e.into_inner());
            (number(), request.clone())
        };
        let Some(page) = page else { continue };
        let frame = Frame {
            number: n, icon: page.home_icon, offer: page.offer,
            regions: page::region(&page, 512, 1024),
            rgba: page::draw(&page, 512, 1024),
        };
        let mut out = DISPLAY.lock().unwrap_or_else(|e| e.into_inner());
        if number() == n { out.publish(frame, Instant::now()); }
    }
}

// Grid focus comes from the title's UI messages in a DLL.
pub fn home_cursor() -> Option<usize> { None }
pub fn cursor_reading() -> bool { false }
pub fn poll_readback() {}
pub fn request_dump(_name: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(number: u64, icon: bool) -> Frame {
        Frame { number, icon, rgba: vec![], regions: vec![], offer: None }
    }

    const HOME: Offer = Offer { key: 7, price: 2_283_000 };

    fn offered(number: u64, offer: Offer) -> Frame {
        Frame { offer: Some(offer), ..frame(number, false) }
    }

    #[test]
    fn an_offer_counts_from_its_first_copy_on_the_phone() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut d = Display::default();
        d.publish(offered(1, HOME), t);
        // Painted, and in the mod's own window after a while: not on the phone.
        assert_eq!(d.drawn(HOME, at(100)), None);
        assert!(d.window(false, at(700)).is_some());
        assert_eq!(d.drawn(HOME, at(700)), None);
        for ms in (800..1_400).step_by(20) {
            d.copied(1, at(ms));
        }
        assert_eq!(d.drawn(HOME, at(1_390)), Some(at(800)));
        assert_eq!(d.drawn(Offer { price: 2_283_001, ..HOME }, at(1_390)), None);
        assert_eq!(d.drawn(Offer { key: 8, ..HOME }, at(1_390)), None);
        // The phone went away.
        assert_eq!(d.drawn(HOME, at(1_380) + OFFER_GAP), None);
        d.copied(1, at(2_000));
        assert_eq!(d.drawn(HOME, at(2_010)), Some(at(2_000)));
    }

    #[test]
    fn a_new_picture_keeps_the_time_only_with_the_same_offer() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut d = Display::default();
        d.publish(offered(1, HOME), t);
        d.copied(1, at(10));
        // The cash in the corner changed.
        d.publish(offered(2, HOME), at(100));
        d.copied(1, at(110));
        d.copied(2, at(120));
        assert_eq!(d.drawn(HOME, at(130)), Some(at(10)));
        let dearer = Offer { price: 2_500_000, ..HOME };
        d.publish(offered(3, dearer), at(200));
        assert_eq!(d.drawn(HOME, at(200)), None);
        // A late copy of the picture before.
        d.copied(2, at(210));
        assert_eq!((d.drawn(HOME, at(210)), d.drawn(dearer, at(210))), (None, None));
        d.copied(3, at(220));
        assert_eq!(d.drawn(dearer, at(230)), Some(at(220)));
        // A page without an offer, then the first one again.
        d.publish(frame(4, false), at(300));
        d.copied(4, at(310));
        d.publish(offered(5, dearer), at(320));
        assert_eq!(d.drawn(dearer, at(320)), None);
        d.copied(5, at(330));
        assert_eq!(d.drawn(dearer, at(330)), Some(at(330)));
    }

    #[test]
    fn tab_changes_stay_on_the_phone_between_paint_and_upload() {
        let mut d = Display::default();
        let t = Instant::now();
        for n in 1..=18 {
            let paint = t + Duration::from_millis(n * 120);
            d.publish(frame(n, false), paint);
            assert!(d.window(false, paint + Duration::from_millis(50)).is_none());
            d.copied(n, paint + Duration::from_millis(80));
        }
    }

    #[test]
    fn continuous_repainting_cannot_mask_texture_loss_or_prevent_recovery() {
        let t = Instant::now();
        let mut d = Display::default();
        d.publish(frame(1, false), t);
        d.copied(1, t);
        d.publish(frame(2, false), t + Duration::from_millis(300));
        d.copied(1, t + Duration::from_millis(550));
        assert!(d.window(false, t + Duration::from_millis(599)).is_none());
        assert_eq!(d.window(false, t + TEXTURE_TIMEOUT).unwrap().number, 2);
        d.copied(2, t + TEXTURE_TIMEOUT);
        assert!(d.window(false, t + TEXTURE_TIMEOUT).is_none());
    }

    #[test]
    fn first_upload_gets_one_grace_period_and_force_never_shows_an_icon() {
        let t = Instant::now();
        let mut d = Display::default();
        d.publish(frame(1, true), t);
        d.copied(1, t);
        assert!(d.window(true, t).is_none());
        d.publish(frame(2, false), t);
        assert!(d.window(false, t).is_none());
        assert_eq!(d.window(true, t).unwrap().number, 2);
        d.publish(frame(3, false), t + Duration::from_millis(500));
        assert_eq!(d.window(false, t + TEXTURE_TIMEOUT).unwrap().number, 3);
        d = Display::default();
        assert!(d.window(true, t + TEXTURE_TIMEOUT).is_none());
        d.publish(frame(5, false), t + TEXTURE_TIMEOUT);
        assert!(d.window(false, t + TEXTURE_TIMEOUT).is_none());
    }
}
