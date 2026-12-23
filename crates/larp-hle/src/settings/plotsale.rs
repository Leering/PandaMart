//! The home that stands as a preview where the player is, for its page on the
//! phone (plotpage.rs). shophouse.rs puts it here, and takes it away when the
//! player leaves the plot.

use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq)]
pub struct Sale {
    pub key: u32,
    pub plot: String,
    /// It takes the place of the home the player owns.
    pub change: bool,
    pub price: u64,
    /// What the drawing has and the home does not, and the way to an island.
    pub note: Option<String>,
    /// Why it cannot be paid now.
    pub not: Option<String>,
}

static SALE: Mutex<Option<Sale>> = Mutex::new(None);

pub fn set(sale: Option<Sale>) {
    let changed = {
        let mut now = SALE.lock().unwrap_or_else(|e| e.into_inner());
        let changed = *now != sale;
        *now = sale;
        changed
    };
    if changed {
        super::super::phoneapp::refresh();
    }
}

pub(in crate::settings) fn now() -> Option<Sale> {
    SALE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Whether PandaMart can show a page on the phone's own screen. In a window
/// beside it nothing can be paid (slip.rs).
pub fn on_phone() -> bool {
    super::super::phoneapp::enabled() && larp_gpu::phonescreen::on_phone()
}
