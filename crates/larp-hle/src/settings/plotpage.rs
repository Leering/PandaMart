//! The page of the home that stands as a preview where the player is. PandaMart
//! opens on it, and only its "Buy" pays for a home (slip.rs).

use super::{AT, App, BACK, CONFIRM, DOWN, FOOT, Instant, Page, Row, RowKind, UP, money, screen::Offer, shop, tr};
use shop::plotsale::{self, Sale};
use shop::slip;

#[derive(Default)]
pub(super) struct Cursor {
    pub(super) open: bool,
    /// On "Back". It stays there when "Buy" comes back, so that a press meant
    /// for one never lands on the other.
    back: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Nothing,
    Leave,
    Buy(Offer),
}

/// What can be bought now, for the player's cash.
fn offer(sale: &Sale, cash: Option<i64>) -> Result<Offer, String> {
    if let Some(why) = &sale.not {
        return Err(why.clone());
    }
    let cash = cash.ok_or("Your BuckMe balance cannot be read. Try again later.")?;
    let price = i64::try_from(sale.price).unwrap_or(i64::MAX);
    if cash < price {
        return Err(format!("You need {} more.", money(price.abs_diff(cash))));
    }
    Ok(Offer { key: sale.key, price: sale.price })
}

impl Cursor {
    pub(super) fn new(open: bool) -> Self {
        Self { open, back: false }
    }

    fn act(&mut self, offer: Option<Offer>, act: u32) -> Act {
        self.back |= offer.is_none();
        if act & BACK != 0 {
            return Act::Leave;
        }
        if act & (UP | DOWN) != 0 {
            self.back = !self.back || offer.is_none();
            return Act::Nothing;
        }
        match offer {
            _ if act & CONFIRM == 0 => Act::Nothing,
            Some(offer) if !self.back => Act::Buy(offer),
            _ => Act::Leave,
        }
    }
}

pub(super) fn act(a: &mut App, act: u32) -> bool {
    if !a.plot.open {
        return false;
    }
    let can = plotsale::now().and_then(|s| offer(&s, shop::money_now()).ok());
    match a.plot.act(can, act) {
        Act::Nothing => {}
        Act::Leave => {
            a.plot.open = false;
            a.notice = None;
        }
        Act::Buy(offer) => {
            // The page itself says that it is being paid (Sale::not).
            a.notice_refused = !slip::press(offer);
            a.notice = a.notice_refused.then(|| (tr("Nothing was paid. Read the price, then press Buy again."), Instant::now()));
        }
    }
    true
}

/// None when there is nothing for sale here any more.
pub(super) fn page(a: &mut App, cash: Option<String>, notice: Option<String>, notice_refused: bool) -> Option<Page> {
    let Some(sale) = plotsale::now() else {
        a.plot.open = false;
        if a.notice.is_none() {
            a.notice = Some((tr("Go back to the plot to buy the home."), Instant::now()));
        }
        return None;
    };
    let now = shop::money_now();
    let can = offer(&sale, now);
    a.plot.back |= can.is_err();
    let mut p = laid_out(&sale, &can, now, a.plot.back);
    (p.money, p.notice, p.notice_refused) = (cash, notice, notice_refused);
    *AT.lock().unwrap_or_else(|e| e.into_inner()) = if a.plot.back { "Back" } else { "Buy" }.into();
    Some(p)
}

fn laid_out(sale: &Sale, can: &Result<Offer, String>, cash: Option<i64>, back: bool) -> Page {
    let state = |label: &str, value: u64| Row { value: Some(money(value)), ..Row::of(RowKind::State, None, tr(label)) };
    let note = |text: String| Row { detail: Some(text), ..Row::of(RowKind::Note, None, "") };
    let mut about = tr(if sale.change {
        "The home that stands here now, in place of the one you own. You pay only the difference."
    } else {
        "The home that stands here now, with its plot."
    });
    if let Some(more) = &sale.note {
        about = format!("{about} {more}");
    }
    let mut rows = vec![note(about)];
    match can {
        Ok(o) => {
            let left = cash.unwrap_or(0).saturating_sub_unsigned(o.price);
            rows.push(state("BuckMe balance afterwards", left.unsigned_abs()));
            rows.push(Row { value: Some(money(o.price)), ..Row::of(RowKind::Button, None, tr("Buy")) });
        }
        Err(why) => rows.extend([state("Price", sale.price), note(why.clone())]),
    }
    rows.push(Row::of(RowKind::Button, None, tr("Back")));
    let last = rows.len() - 1;
    Page {
        title: if sale.change { format!("{} Home", sale.plot) } else { sale.plot.clone() },
        kicker: Some(tr(if sale.change { "Your home" } else { "Building plot" })),
        back: true,
        back_to: Some("PandaMart".into()),
        chosen: Some(if back { last } else { last - 1 }),
        rows,
        footer: Some(tr(FOOT)),
        offer: can.as_ref().ok().copied(),
        ..Page::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sale() -> Sale {
        Sale { key: 7, plot: "West Key".into(), change: false, price: 2_283_000, note: None, not: None }
    }

    const HOME: Offer = Offer { key: 7, price: 2_283_000 };

    #[test]
    fn the_page_offers_just_the_price_it_shows() {
        let cash = Some(5_000_000);
        for change in [false, true] {
            let s = Sale { change, ..sale() };
            let p = laid_out(&s, &offer(&s, cash), cash, false);
            assert_eq!(p.offer, Some(HOME));
            let chosen = &p.rows[p.chosen.unwrap()];
            assert_eq!((chosen.label.as_str(), chosen.value.as_deref()), ("Buy", Some("$2,283,000")));
            assert!(p.rows.iter().any(|r| r.label == "BuckMe balance afterwards" && r.value.as_deref() == Some("$2,717,000")));
        }
    }

    #[test]
    fn what_cannot_be_paid_is_not_offered() {
        let wanted = Sale { not: Some("Lose the police first.".into()), ..sale() };
        for (s, cash, why) in [(sale(), Some(2_282_999), "You need $1 more."), (sale(), Some(-5), "You need $2,283,005 more."), (sale(), None, "Your BuckMe balance cannot be read. Try again later."), (wanted, Some(5_000_000), "Lose the police first.")] {
            let can = offer(&s, cash);
            assert_eq!(can, Err(why.to_owned()));
            let p = laid_out(&s, &can, cash, true);
            assert_eq!(p.offer, None);
            assert!(p.rows.iter().all(|r| r.label != "Buy") && p.rows.iter().any(|r| r.detail.as_deref() == Some(why)));
            assert_eq!(p.rows[p.chosen.unwrap()].label, "Back");
            // The price is there all the same.
            assert!(p.rows.iter().any(|r| r.label == "Price" && r.value.as_deref() == Some("$2,283,000")));
        }
        assert_eq!(offer(&sale(), Some(2_283_000)), Ok(HOME));
    }

    /// `LARP_PHONE_PAGE_OUT=<folder>`: the pages as raw 512 x 1024 RGBA.
    #[test]
    fn pages_to_look_at() {
        let Some(out) = std::env::var_os("LARP_PHONE_PAGE_OUT").map(std::path::PathBuf::from) else { return };
        let change = Sale { change: true, price: 412_000, note: Some("Left out: the garage, the furniture of the gym.".into()), ..sale() };
        let wanted = Sale { not: Some("Lose the police first.".into()), ..sale() };
        for (name, s, cash) in [("buy", sale(), 974_483_759), ("change", change, 974_483_759), ("poor", sale(), 1_100_000), ("wanted", wanted, 974_483_759)] {
            let can = offer(&s, Some(cash));
            let p = Page { money: Some(money(cash as u64)), ..laid_out(&s, &can, Some(cash), can.is_err()) };
            super::super::screen::show(p);
            std::thread::sleep(std::time::Duration::from_secs(1));
            let frame = super::super::screen::current().expect("painted");
            std::fs::write(out.join(format!("plot-{name}.rgba")), frame.rgba.as_flattened()).unwrap();
        }
    }

    #[test]
    fn only_a_press_on_buy_buys() {
        let mut c = Cursor::new(true);
        for other in [0, UP | DOWN, super::super::LEFT, super::super::RIGHT, super::super::PREV_PAGE, super::super::NEXT_PAGE] {
            assert_eq!(Cursor::new(true).act(Some(HOME), other), Act::Nothing);
        }
        assert_eq!(c.act(Some(HOME), CONFIRM), Act::Buy(HOME));
        assert_eq!(c.act(Some(HOME), CONFIRM | BACK), Act::Leave);
        assert_eq!(c.act(Some(HOME), DOWN), Act::Nothing);
        assert_eq!(c.act(Some(HOME), CONFIRM), Act::Leave);
        assert_eq!(c.act(Some(HOME), UP), Act::Nothing);
        assert_eq!(c.act(Some(HOME), CONFIRM), Act::Buy(HOME));
        // "Buy" goes and comes back while the cursor is where it was.
        assert_eq!(c.act(None, CONFIRM), Act::Leave);
        assert_eq!(c.act(Some(HOME), CONFIRM), Act::Leave);
    }
}
