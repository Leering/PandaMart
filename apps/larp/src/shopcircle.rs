//! Private clients. Each save keeps introductions and earned standing.
//! The concierge records attendance when the player and invited guest
//! meet at the booked venue.

// IDs are shared with the four guest models and the on-disk visit order.
const NAMES: [&str; 4] = ["Ines Vale", "Leon Pike", "Vera Cho", "Dane West"];
const ROLES: [&str; 4] = ["Host", "Business partner", "Collector", "Rival"];
const TIERS: [&str; 4] = ["New client", "Regular", "Preferred", "Principal"];
const MINIMUM: [u32; 4] = [0, 2, 4, 7];
const ASSET_CAP: u32 = 4;

pub(crate) fn name(i: usize) -> &'static str {
    NAMES.get(i).copied().unwrap_or("Guest")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct History {
    visits: u32,
    last_venue: u32,
    changed_venue: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Circle {
    assets: u32,
    guest: usize,
    wins: u32,
    guests: [History; 4],
}

impl Circle {
    /// Use the best single portfolio observed. Buying, selling and buying
    /// the same car again cannot build standing. Paying a bill cannot lose it.
    pub(crate) fn observe(&mut self, balance: u64, homes: usize, businesses: usize, cars: usize) {
        let points = [
            balance >= 1_000_000,
            balance >= 10_000_000,
            homes != 0,
            homes >= 3,
            businesses != 0,
            cars != 0,
            cars >= 6,
        ]
        .into_iter()
        .filter(|&earned| earned)
        .count() as u32;
        self.assets = self.assets.max(points.min(ASSET_CAP));
    }

    fn score(&self) -> u32 {
        self.guests
            .iter()
            .fold(self.assets.saturating_add(self.wins), |n, g| {
                n.saturating_add(g.visits)
                    .saturating_add(u32::from(g.visits != 0))
            })
    }

    pub(crate) fn tier(&self) -> usize {
        let points = self.score();
        MINIMUM.partition_point(|&cutoff| cutoff <= points) - 1
    }

    pub(crate) fn standing(&self) -> String {
        let tier = self.tier();
        let rank = TIERS[tier];
        let points = self.score();
        let unit = if points == 1 { "point" } else { "points" };
        if let Some(next) = MINIMUM.get(tier + 1) {
            format!(
                "{rank}, {points} {unit}. Invite {} at {next} points.",
                name(tier + 1)
            )
        } else {
            format!("{rank}, {points} points. All 4 guests available.")
        }
    }

    pub(crate) fn can_invite(&self, i: usize) -> bool {
        i <= self.tier()
    }

    pub(crate) fn invite(&mut self, i: usize) -> Result<(), &'static str> {
        if !self.can_invite(i) {
            return Err(match i {
                1 => "Earn 2 points to invite Leon Pike.",
                2 => "Earn 4 points to invite Vera Cho.",
                3 => "Earn 7 points to invite Dane West.",
                _ => "This guest is unavailable.",
            });
        }
        self.guest = i;
        Ok(())
    }

    pub(crate) fn guest(&self) -> usize {
        self.guest
    }

    pub(crate) fn visits(&self, i: usize) -> u32 {
        self.guests.get(i).map_or(0, |g| g.visits)
    }

    pub(crate) fn last_venue(&self, i: usize) -> u32 {
        self.guests.get(i).map_or(0, |g| g.last_venue)
    }

    pub(crate) fn wins(&self) -> u32 {
        self.wins
    }

    /// The booking owns the once-per-event guard. Two different events at
    /// the same address both count, even when they have the same guest.
    pub(crate) fn meet(&mut self, i: usize, venue: u32) -> bool {
        if venue == 0 || i != self.guest || !self.can_invite(i) {
            return false;
        }
        let g = &mut self.guests[i];
        g.changed_venue = g.visits != 0 && g.last_venue != venue;
        g.last_venue = venue;
        g.visits = g.visits.saturating_add(1);
        true
    }

    pub(crate) fn discount(&self) -> u32 {
        5 * self.visits(1).min(3)
    }

    pub(crate) fn auction_open(&self) -> bool {
        self.visits(2) != 0
    }

    /// Call only after the winning bid settles.
    pub(crate) fn win(&mut self) {
        if self.auction_open() {
            self.wins = self.wins.saturating_add(1);
        }
    }

    pub(crate) fn contact(&self, i: usize) -> String {
        let Some(role) = ROLES.get(i) else {
            return "This guest is unavailable.".into();
        };
        if !self.can_invite(i) {
            let left = MINIMUM[i] - self.score();
            let unit = if left == 1 { "point" } else { "points" };
            return format!("{role}. Earn {left} more {unit} to invite.");
        }
        let visits = self.visits(i);
        if visits == 0 {
            return match i {
                0 => "Host. Earn 2 points when Ines visits. She knows the door staff.".into(),
                1 => "Business partner. Leon offers 5% off a business after his visit.".into(),
                2 => "Collector. Meet Vera to open the car auction.".into(),
                _ => "Rival. Earn 2 points when Dane visits. He'll ask for a recount.".into(),
            };
        }
        let history = if visits == 1 {
            "1 visit".into()
        } else {
            format!("{visits} visits")
        };
        let note = match i {
            1 => format!("Business discount {}%.", self.discount()),
            2 if self.wins == 0 => "Car auction open.".into(),
            2 if self.wins == 1 => "1 winning bid on file.".into(),
            2 => format!("{} winning bids on file.", self.wins),
            _ => self.reception(i),
        };
        format!("{role}, {history}. {note}")
    }

    pub(crate) fn reception(&self, i: usize) -> String {
        let Some(g) = self.guests.get(i) else {
            return "This guest is unavailable.".into();
        };
        if g.visits == 0 {
            return format!("{} has yet to visit.", name(i));
        }
        match i {
            0 if g.visits == 1 => {
                "Ines put your name on the list. It used to be on the gate.".into()
            }
            0 if g.changed_venue => "Ines brought the guest book from your other address.".into(),
            0 => "Ines saved your usual seat.".into(),
            1 if g.visits <= 3 => format!(
                "Leon left new terms. Your business discount is {}%.",
                self.discount()
            ),
            1 if g.changed_venue => {
                "Leon wants to know which address to put on the invoice.".into()
            }
            1 => "Leon brought the good ledger this time.".into(),
            2 if g.visits == 1 => "Vera added you to the car auction.".into(),
            2 if self.wins != 0 => {
                "Vera remembers your last winning bid. So does the seller.".into()
            }
            2 => "Vera saved you a paddle. The bidding is up to you.".into(),
            _ if self.wins != 0 => "Dane still thinks you paid too much.".into(),
            _ if g.visits == 1 => "Dane counted the cars on his way in.".into(),
            _ if g.changed_venue => "Dane has asked his agent to find him one of these.".into(),
            _ => "Dane parked a street away this time.".into(),
        }
    }

    pub(crate) fn save_line(&self) -> String {
        use std::fmt::Write;
        let mut line = format!("circle 1 {} {} {}", self.assets, self.guest, self.wins);
        for g in self.guests {
            write!(
                line,
                " {} {:08x} {}",
                g.visits,
                g.last_venue,
                u8::from(g.changed_venue)
            )
            .unwrap();
        }
        line
    }

    pub(crate) fn restore(lines: &[String]) -> Self {
        Self::validated(lines).unwrap_or_default()
    }

    /// A valid first invitation can have no history. A missing or damaged
    /// record cannot vouch for any accompanying event or auction receipt.
    pub(crate) fn validated(lines: &[String]) -> Option<Self> {
        let mut records = crate::modsave::tagged(lines, "circle");
        match (records.next(), records.next()) {
            (Some(words), None) => Self::decode(&words),
            _ => None,
        }
    }

    fn decode(words: &[&str]) -> Option<Self> {
        let ["1", assets, guest, wins, history @ ..] = words else {
            return None;
        };
        let wins: u32 = wins.parse().ok()?;
        let mut circle = Self {
            assets: assets.parse().ok()?,
            guest: guest.parse().ok()?,
            ..Self::default()
        };
        if circle.assets > ASSET_CAP || history.len() != 3 * circle.guests.len() {
            return None;
        }
        // Contacts unlock in a fixed order. Test each against the most
        // standing the preceding contacts could have earned, so a damaged
        // record cannot use its own visit count to unlock itself.
        for (i, fields) in history.chunks_exact(3).enumerate() {
            let visits = fields[0].parse().ok()?;
            if visits != 0 && !circle.can_invite(i) {
                return None;
            }
            let g = &mut circle.guests[i];
            g.visits = visits;
            g.last_venue = u32::from_str_radix(fields[1], 16).ok()?;
            g.changed_venue = match fields[2] {
                "0" => false,
                "1" if g.visits > 1 => true,
                _ => return None,
            };
            if (g.visits == 0) != (g.last_venue == 0) {
                return None;
            }
            if i == 2 && visits != 0 {
                circle.wins = wins;
            }
        }
        if !circle.can_invite(circle.guest) || circle.wins != wins {
            return None;
        }
        Some(circle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: u32 = 0x85e7_36e9;
    const GALLERY: u32 = 0x504d_4701;

    fn attend(c: &mut Circle, guest: usize, venue: u32) {
        c.invite(guest).unwrap();
        assert!(c.meet(guest, venue));
        assert_eq!(Circle::restore(&[c.save_line()]), *c);
    }

    #[test]
    fn a_starter_home_alone_can_unlock_all_four_guests() {
        let mut c = Circle::default();
        c.observe(0, 1, 0, 0);
        for i in 0..4 {
            assert_eq!(c.tier(), i);
            assert!(c.can_invite(i));
            assert!(!c.can_invite(i + 1));
            attend(&mut c, i, HOME);
        }
        assert_eq!(c.discount(), 5);
        assert!(c.auction_open());
        assert!(c.standing().contains("Principal"));
    }

    #[test]
    fn repeated_parties_with_just_the_host_can_also_earn_principal() {
        let mut c = Circle::default();
        for _ in 0..6 {
            attend(&mut c, 0, HOME);
        }
        assert_eq!(c.score(), 7);
        assert_eq!(c.tier(), 3);
        assert_eq!(c.discount(), 0);
        assert!(!c.auction_open());
    }

    #[test]
    fn assets_give_a_head_start_but_cannot_replace_meetings() {
        let mut c = Circle::default();
        c.observe(999_999, 1, 0, 0);
        assert_eq!(c.score(), 1);
        c.observe(1_000_000, 1, 0, 0);
        assert!(c.can_invite(1));
        c.observe(0, 0, 1, 1);
        assert_eq!(c.score(), 2);
        for _ in 0..20 {
            c.observe(u64::MAX, usize::MAX, usize::MAX, usize::MAX);
            c.observe(0, 0, 0, 0);
        }
        assert_eq!(c.tier(), 2);
        assert!(!c.can_invite(3));
        c.invite(1).unwrap();
        assert_eq!(c.discount(), 0);
        c.invite(2).unwrap();
        c.win();
        assert!(!c.auction_open());
        assert_eq!(c.score(), ASSET_CAP);
    }

    #[test]
    fn denied_invitations_and_mismatched_guests_cannot_change_standing() {
        let mut c = Circle::default();
        assert!(c.invite(3).is_err());
        assert!(c.invite(usize::MAX).is_err());
        assert!(!c.meet(0, 0));
        assert!(!c.meet(1, HOME));
        assert!(!c.meet(usize::MAX, HOME));
        assert_eq!(c, Circle::default());
        assert_eq!(c.visits(usize::MAX), 0);
        assert_eq!(name(4), "Guest");
        assert_eq!(c.contact(4), "This guest is unavailable.");
    }

    #[test]
    fn terms_only_improve_after_visits_and_stop_at_fifteen_percent() {
        let mut c = Circle::default();
        attend(&mut c, 0, HOME);
        for rate in [5, 10, 15, 15] {
            attend(&mut c, 1, HOME);
            assert_eq!(c.discount(), rate);
            assert!(c.contact(1).contains(&format!("{rate}%")));
        }
        assert_eq!(c.visits(1), 4);
    }

    #[test]
    fn previous_address_and_guest_choice_survive_save_and_reload() {
        let mut c = Circle::default();
        attend(&mut c, 0, HOME);
        let introduction = c.reception(0);
        attend(&mut c, 0, HOME);
        let familiar = c.reception(0);
        assert_ne!(introduction, familiar);
        let previous = c.save_line();
        attend(&mut c, 0, GALLERY);
        assert_ne!(c.reception(0), familiar);
        c.invite(1).unwrap();
        let lines = vec![
            "e summary stock 800".into(),
            c.save_line(),
            "h 504d4701".into(),
        ];
        let copy = Circle::restore(&lines);
        assert_eq!(copy, c);
        assert_eq!(copy.guest(), 1);
        assert_eq!(Circle::restore(&[previous]).visits(0), 2);
        assert_eq!(Circle::restore(&lines[2..]), Circle::default());
    }

    #[test]
    fn a_settled_bid_can_unlock_the_rival_and_change_his_reception() {
        let mut c = Circle::default();
        c.observe(1_000_000, 1, 1, 1);
        attend(&mut c, 2, GALLERY);
        assert!(c.auction_open());
        assert!(!c.can_invite(3));
        c.win();
        assert!(c.can_invite(3));
        attend(&mut c, 3, HOME);
        assert!(c.reception(3).contains("paid"));
        assert!(c.contact(2).contains("1 winning bid"));
    }

    #[test]
    fn missing_duplicate_or_inconsistent_history_does_not_grant_access() {
        let empty = Circle::default();
        let mut c = empty;
        attend(&mut c, 0, HOME);
        c.invite(1).unwrap();
        let line = c.save_line();
        for bad in [
            line.replacen("circle 1", "circle 2", 1),
            line.replace("85e736e9", "00000000"),
            line.replace("85e736e9", "bad-venue"),
            line.replacen("circle 1 0 1", "circle 1 0 2", 1),
            line.replacen("circle 1 0 1 0", "circle 1 0 1 1", 1),
            line.replacen("circle 1 0", "circle 1 5", 1),
            format!("{line} trailing"),
            "circle 1 0 0 0 0 0 0 0 0 0 4 1234 1 0 0 0".into(),
            "circle 1 0 0 0".into(),
        ] {
            assert_eq!(Circle::restore(&[bad]), empty);
        }
        assert_eq!(Circle::restore(&[line.clone(), line]), empty);
    }

    #[test]
    fn a_new_client_is_distinct_from_a_missing_or_damaged_record() {
        let new = Circle::default();
        let record = new.save_line();
        let party = "party 1 504d4701 200 300 0".to_owned();
        assert_eq!(
            Circle::validated(&[party.clone(), record.clone()]),
            Some(new)
        );
        assert_eq!(Circle::validated(&[party]), None);
        assert_eq!(Circle::validated(&["circle 1 0 0 0".into()]), None);
        assert_eq!(Circle::validated(&[record.clone(), record]), None);
        assert_eq!(Circle::restore(&[]), new);
    }

    #[test]
    fn the_last_venue_is_per_guest_and_wins_require_a_settled_auction() {
        let mut c = Circle::default();
        c.observe(1_000_000, 1, 1, 1);
        attend(&mut c, 0, HOME);
        attend(&mut c, 2, GALLERY);
        assert_eq!(c.wins(), 0);
        c.win();
        c.win();
        let saved = Circle::validated(&[c.save_line()]).unwrap();
        assert_eq!(saved.wins(), 2);
        assert_eq!(saved.last_venue(saved.guest()), GALLERY);
        assert_eq!(saved.last_venue(0), HOME);
        assert_eq!(saved.last_venue(1), 0);
        assert_eq!(saved.last_venue(usize::MAX), 0);
    }

    #[test]
    fn old_counters_cannot_roll_over_to_a_lower_tier() {
        let mut c = Circle::default();
        c.guests[0].visits = u32::MAX;
        c.guests[0].last_venue = HOME;
        attend(&mut c, 0, HOME);
        assert_eq!(c.visits(0), u32::MAX);
        assert_eq!(c.tier(), 3);
        assert!(c.standing().len() < 70);
    }
}
