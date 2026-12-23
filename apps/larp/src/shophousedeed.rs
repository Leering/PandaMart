//! The player's own house in the save of the mod. One house for each save, a
//! state line of its own and a copy of the whole drawing, so later changes at
//! the desk leave it alone. A payment that was still on its way when the game
//! saved is written down too and settled by the next load.
//!
//! `pm_house 1 home <plot> <price> <door x y z> <yaw> <ground> <street>
//! <arrive x y z> <lines>`, then `pm_house 1 plan <n> <line of the desk>`. For
//! a payment `pm_house 1 due <cash before> <cost> <asked, paid, owed:n,
//! returning:n or returned:n> <cash:gone after each part or -> <the same as for
//! a home>` and its drawing, after the home that it changes.
//!
//! Lines this version cannot read stay as they are and are written back.
use super::state::{Deed, Due, Phase, Settled, UNREAD, not_bought, settled};
use super::super::{architect, plots::PLOTS};
use std::fmt::Write;
use std::str::SplitAsciiWhitespace;
use std::sync::{Arc, Mutex};

const TAG: &str = "pm_house";
/// The desk writes at most 58 lines for a drawing.
const MOST: usize = 58;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Records {
    pub home: Option<Arc<Deed>>,
    /// Money that moves now, or did a moment ago. While it is here a save has
    /// it and the home from before it, and a load asks the money what happened.
    pub due: Option<Due>,
    /// What this version cannot read or place.
    pub kept: Vec<String>,
    /// What the player has to know about this load.
    pub news: Option<String>,
}

static SLOT: Mutex<Records> = Mutex::new(Records { home: None, due: None, kept: Vec::new(), news: None });

pub fn with<T>(f: impl FnOnce(&mut Records) -> T) -> T {
    f(&mut SLOT.lock().unwrap_or_else(|e| e.into_inner()))
}

fn number<T: std::str::FromStr>(words: &mut SplitAsciiWhitespace) -> Option<T> {
    words.next()?.parse().ok()
}

fn metres<const N: usize>(words: &mut SplitAsciiWhitespace) -> Option<[f32; N]> {
    let mut out = [0.; N];
    for v in &mut out {
        *v = number::<f32>(words).filter(|v| v.is_finite())?;
    }
    Some(out)
}

fn deed(words: &mut SplitAsciiWhitespace, plan: Vec<String>) -> Option<Deed> {
    let plot = words.next()?.to_owned();
    let price = number(words)?;
    let [x, y, z, yaw, ground, street, u, v, w] = metres(words)?;
    let count: usize = number(words)?;
    let whole = words.next().is_none() && count == plan.len() && architect::valid_draft(&plan);
    whole.then(|| Deed {
        plot,
        price,
        door: [x, y, z],
        yaw,
        ground,
        street,
        arrive: [u, v, w],
        drawing: Arc::new(plan),
    })
}

fn deed_text(d: &Deed) -> String {
    let mut out = format!("{} {}", d.plot, d.price);
    let [x, y, z] = d.door;
    let [u, v, w] = d.arrive;
    for m in [x, y, z, d.yaw, d.ground, d.street, u, v, w] {
        // The shortest text that reads back as the same number.
        write!(out, " {m}").expect("writing into a String");
    }
    write!(out, " {}", d.drawing.len()).expect("writing into a String");
    out
}

impl Records {
    pub fn lines(&self) -> Vec<String> {
        let mut out = self.kept.clone();
        let of = |d: &Deed, head: String| {
            let plan = d.drawing.iter().enumerate().map(|(n, l)| format!("{TAG} 1 plan {n} {l}"));
            std::iter::once(head).chain(plan).collect::<Vec<_>>()
        };
        let home = match &self.due {
            Some(due) => &due.old,
            None => &self.home,
        };
        if let Some(d) = home {
            out.extend(of(d, format!("{TAG} 1 home {}", deed_text(d))));
        }
        if let Some(Due { before, cost, deed, phase, parts, .. }) = &self.due {
            let phase = match phase {
                Phase::Asked => "asked".to_owned(),
                Phase::Paid => "paid".to_owned(),
                Phase::Owed(n) => format!("owed:{n}"),
                Phase::Returning(n) => format!("returning:{n}"),
                Phase::Returned(n) => format!("returned:{n}"),
            };
            let mut list = parts.iter().map(|(cash, gone)| format!("{cash}:{gone}")).collect::<Vec<_>>().join(",");
            if list.is_empty() {
                list.push('-');
            }
            out.extend(of(deed, format!("{TAG} 1 due {before} {cost} {phase} {list} {}", deed_text(deed))));
        }
        out
    }

    fn parse(lines: &[String]) -> Option<Self> {
        let mut heads: Vec<(&str, SplitAsciiWhitespace, Vec<String>)> = Vec::new();
        for line in lines {
            let mut words = line.split_ascii_whitespace();
            (words.next()? == TAG && words.next()? == "1").then_some(())?;
            match words.next()? {
                "plan" => {
                    let plan = &mut heads.last_mut()?.2;
                    (number::<usize>(&mut words)? == plan.len() && plan.len() < MOST).then_some(())?;
                    plan.push(words.collect::<Vec<_>>().join(" "));
                }
                kind => heads.push((kind, words, Vec::new())),
            }
        }
        let mut out = Self::default();
        for (kind, mut words, plan) in heads {
            match kind {
                "home" if out == Self::default() => out.home = Some(Arc::new(deed(&mut words, plan)?)),
                "due" if out.due.is_none() => {
                    let (before, cost) = (number(&mut words)?, number(&mut words)?);
                    let word = words.next()?;
                    let phase = match (word, word.split_once(':')) {
                        ("asked", _) => Phase::Asked,
                        ("paid", _) => Phase::Paid,
                        (_, Some(("owed", n))) => Phase::Owed(n.parse().ok()?),
                        (_, Some(("returning", n))) => Phase::Returning(n.parse().ok()?),
                        (_, Some(("returned", n))) => Phase::Returned(n.parse().ok()?),
                        _ => return None,
                    };
                    let parts = match words.next()? {
                        "-" => Vec::new(),
                        list => {
                            let part = |p: &str| p.split_once(':').and_then(|(c, g)| Some((c.parse().ok()?, g.parse().ok()?)));
                            list.split(',').map(part).collect::<Option<_>>()?
                        }
                    };
                    let deed = Arc::new(deed(&mut words, plan)?);
                    out.due = Some(Due { before, cost, phase, parts, deed, old: out.home.clone() });
                }
                _ => return None,
            }
        }
        Some(out)
    }

    pub fn read(lines: &[String]) -> Self {
        let ours = |l: &&String| l.split_ascii_whitespace().next() == Some(TAG);
        let lines: Vec<_> = lines.iter().filter(ours).cloned().collect();
        if lines.is_empty() {
            return Self::default();
        }
        let known = |d: &Deed| PLOTS.iter().any(|p| p.id == d.plot);
        let why = match Self::parse(&lines) {
            None => "cannot be read",
            Some(r) if r.home.iter().chain(r.due.iter().map(|d| &d.deed)).all(|d| known(d)) => return r,
            Some(_) => "stands on an unknown plot",
        };
        tracing::warn!("house: the home in this save {why} and stays untouched: {}", lines[0]);
        Self { kept: lines, news: Some(UNREAD.into()), ..Self::default() }
    }

    /// Settles a payment the save was written in the middle of. `cash` is all
    /// the money the player has after the load, and `sure` as for `settled`.
    pub fn settle(&mut self, cash: i64, sure: bool) {
        let Some(due) = &mut self.due else { return };
        let end = settled(due, cash, sure);
        tracing::info!(
            "house: a payment of {} from {} was on its way in this save ({:?}), now {cash}, sure {sure}: {end:?}",
            due.cost, due.before, due.phase
        );
        // After a refund there was no house to lose.
        let known = matches!(due.phase, Phase::Returned(_));
        let no = not_bought(due.old.as_ref());
        match end {
            Settled::Nothing => {
                self.news = (!known).then(|| format!("{no}. This save is from before the payment."));
                self.due = None;
            }
            Settled::House(deed) => (self.home, self.due) = (Some(deed), None),
            Settled::Back(amount) => {
                self.news = Some(format!("{no}. Your money is coming back."));
                (due.phase, due.before) = (Phase::Owed(amount), cash + i64::from(amount));
                due.parts.clear();
            }
        }
    }
}

/// One line in the log for a home that was just saved. An older version of
/// the mod drops it at its next save, and its price can then be given back by
/// hand.
pub(crate) fn note_saved(lines: &[String], name: &str, version: u64) {
    for (what, plot, price) in lines.iter().filter_map(|l| noted(l)) {
        tracing::info!("house: {what} on {plot}, {} is in the save {name} v{version}", larp_i18n::money(price));
    }
}

/// What a line says about money: a home and its price, or a payment.
fn noted(line: &str) -> Option<(&'static str, &str, i64)> {
    let words: Vec<_> = line.split_ascii_whitespace().collect();
    match words[..] {
        [TAG, _, "home", plot, price, ..] => Some(("a home", plot, price.parse().ok()?)),
        [TAG, _, "due", _, cost, _, _, plot, ..] => Some(("a payment for a home", plot, cost.parse().ok()?)),
        _ => None,
    }
}

pub(crate) fn save_lines() -> Vec<String> {
    with(|r| r.lines())
}

/// The lines of a load, all the money that came with it, and whether they were
/// taken together.
pub(crate) fn restore(lines: &[String], cash: i64, sure: bool) {
    let mut found = Records::read(lines);
    found.settle(cash, sure);
    with(|r| *r = found);
}

/// Writes the house down for the next save, in place of `old`. False when the
/// text does not read back as the same house, or when there is another one.
pub fn record(deed: &Arc<Deed>, old: Option<&Arc<Deed>>) -> bool {
    let new = Records { home: Some(deed.clone()), ..Records::default() };
    if Records::read(&new.lines()) != new {
        tracing::warn!("house: the save cannot hold this house");
        return false;
    }
    with(|r| {
        let free = r.home.as_ref() == old && r.kept.is_empty();
        if free {
            r.home = new.home;
        }
        free
    })
}
