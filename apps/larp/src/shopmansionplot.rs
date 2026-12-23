//! A drawn house on a surveyed plot and not above the test field. The plot
//! finds the place for the drawing, and a plot without a road takes the house
//! without its garage. LARP_MANSION_SITE is the id of a plot in shopplots.rs
//! for the test house, which then needs the drawing of LARP_MANSION_PLAN.
use super::super::mansionplan::{Entrance, Rect};
use super::super::{
    plots::{Annex, Area, Hide, PLOTS, Placed, Plot, Shape, Stance, want_hidden},
    switch,
};
use super::{Plan, architect, drive, drive::Drive, site::Site};

/// A drawing as it is built on its plot.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Lot {
    pub site: Site,
    pub plans: Vec<Plan>,
    pub stance: Stance,
    /// False when the garage of the drawing is left out.
    pub garage: bool,
    /// Plants to hide while it stands.
    pub clear: Vec<Hide>,
}

/// Where the test house goes, worked out at the first visit.
#[derive(Default)]
pub(super) struct Ground(Option<Result<Option<Lot>, String>>);

impl Ground {
    /// None after a refusal. The house then stays away.
    pub fn site(&mut self) -> Option<Site> {
        let found = self.0.get_or_insert_with(|| {
            let found = from_switches();
            if let Err(why) = &found {
                tracing::warn!("mansion trial: rejected {why}");
            }
            found
        });
        let lot = found.as_ref().ok()?;
        Some(lot.as_ref().map_or(Site::SURVEY, |l| l.site))
    }

    /// The drawing as this plot takes it.
    pub fn plans(&self, drawn: Vec<Plan>) -> Vec<Plan> {
        match &self.0 {
            Some(Ok(Some(lot))) => lot.plans.clone(),
            _ => drawn,
        }
    }

    /// Hide the plants in the way, or bring them back.
    pub fn clear(&self, house: bool) {
        let hide: &[Hide] = match &self.0 {
            Some(Ok(Some(lot))) if house => &lot.clear,
            _ => &[],
        };
        want_hidden(hide);
    }
}

fn from_switches() -> Result<Option<Lot>, String> {
    if switch("LARP_MANSION_SITE").is_none() {
        return Ok(None);
    }
    let path = switch("LARP_MANSION_PLAN").ok_or("a plot needs a plan file")?;
    let drawn: Result<Vec<_>, _> = architect::file_layouts(&path, None)?
        .iter()
        .map(|l| l.plan().map_err(|e| format!("plan file {path}: {e:?}")))
        .collect();
    let lot = chosen(&drawn?)?;
    if let Some(l) = &lot {
        let s = l.site;
        tracing::info!(
            "mansion trial: on a plot at {:?} heading {:.0}, {:.2} m over the ground, {} plants in the way",
            s.floor,
            s.yaw,
            s.drop(),
            l.stance.hide.len()
        );
        if !l.garage {
            tracing::info!("mansion trial: {NO_GARAGE}");
        }
    }
    Ok(lot)
}

/// What the player is told when the drawing has a garage.
pub(super) const NO_GARAGE: &str = "No road leads to this plot. The garage is left out.";

/// The plot named by the switch with `plans` on it, or None without it.
pub(super) fn chosen(plans: &[Plan]) -> Result<Option<Lot>, String> {
    switch("LARP_MANSION_SITE")
        .map(|id| lot(&id, plans))
        .transpose()
}

fn lot(id: &str, plans: &[Plan]) -> Result<Lot, String> {
    let plot = PLOTS.iter().find(|p| p.id == id);
    let plot = plot.ok_or_else(|| format!("there is no plot {id}"))?;
    on(plot, plans).map_err(|why| format!("plot {id}: {why}"))
}

/// The drawing at its best place on a plot.
pub(super) fn on(plot: &Plot, plans: &[Plan]) -> Result<Lot, String> {
    let ground = plans.first().ok_or("no floors")?;
    let placed = plot.stand(&outline(ground)).map_err(|why| why.to_string())?;
    lot_of(plot, placed, plans)
}

fn lot_of(plot: &Plot, placed: Placed, plans: &[Plan]) -> Result<Lot, String> {
    let s = &placed.stance;
    let plans = if placed.garage {
        plans.to_vec()
    } else {
        let bare: Result<_, _> = plans.iter().map(Plan::without_garage).collect();
        bare.map_err(|e| format!("the drawing without its garage: {e:?}"))?
    };
    let drive = match outline(&plans[0]).garage {
        Some(g) => plot.slope(&g, s).map_or(Drive::TooDeep, Drive::Down),
        None => Drive::Unknown,
    };
    let site = Site {
        floor: s.door,
        yaw: s.yaw,
        street_z: s.ground,
        drive,
    };
    drive::check(&plans, &site)?;
    Ok(Lot {
        site,
        plans,
        garage: placed.garage,
        clear: placed.clear,
        stance: placed.stance,
    })
}

/// The drawing at the place where it was built before.
pub(super) fn again(plot: &Plot, plans: &[Plan], was: &Stance) -> Result<Lot, String> {
    let ground = plans.first().ok_or("no floors")?;
    let placed = plot.again(&outline(ground), was).map_err(|why| why.to_string())?;
    lot_of(plot, placed, plans)
}

/// All it takes up in the drawn frame, with marble and steps.
pub(super) fn reach(ground: &Plan) -> ([f32; 2], [f32; 2]) {
    let Area(near, far) = outline(ground).reach();
    (near, far)
}

/// What the street floor takes up on the ground.
fn outline(p: &Plan) -> Shape {
    let area = |r: Rect| Area(r.min, r.max);
    let mut doors = p.doors.iter();
    let door = doors.find(|d| matches!(d.entrance, Entrance::Front(_)));
    Shape {
        house: area(p.house),
        entrance: door.map_or(0., |d| d.span.center()[0]),
        garage: (!p.garage.bays.is_empty()).then(|| Annex {
            floor: area(p.garage.floor),
            drive: area(p.garage.driveway),
            path: p.garage.path.map(area),
        }),
    }
}

/// A record whose player visits the plot. The test field has room under the
/// house. Here the player stands behind the camera that looks at the front,
/// and is put there twice, because the title once took the player back to the
/// place of the save after a second (HomeScout 20261222-022634-027).
#[cfg(test)]
pub(super) fn with_visit(record: String, lot: Option<&Lot>) -> String {
    const GOTO: &str = "LARP_SHOP_GOTO=";
    let Some(Lot { stance: s, .. }) = lot else {
        return record;
    };
    let [x, y, z] = s.arrive;
    let there = format!("{x:.2},{y:.2},{:.2},{:.0}", z + 0.5, s.yaw);
    let lines = record.lines().map(|line| {
        let Some((key, visits)) = line.split_once(GOTO) else {
            return format!("{line}\n");
        };
        let (_, rest) = visits.split_once("@w10").expect("a visit at 10 s");
        format!("{key}{GOTO}{there}@w10|{there}@w14{rest}\n")
    });
    lines.collect()
}

#[cfg(test)]
#[path = "shopmansionplot_tests.rs"]
mod tests;
