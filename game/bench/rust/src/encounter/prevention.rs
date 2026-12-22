//! Match.offerPrevention uses alternating priority, unlike a simultaneous
//! reaction order. A conditional interrupt is consumed on prevention.
//! A paid interrupt can be offered again after the other side acts.
use super::*;
use crate::reactions::triggers;

type Result<T> = std::result::Result<T, &'static str>;

// Both current designs are unique. Keep the offered physical source
// stable until answered. Recompute paid availability on priority return.
#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
enum Offer {
    Condenser(
        #[cfg_attr(
            feature = "checkpoint",
            serde(deserialize_with = "crate::checkpoint::site")
        )]
        Site,
    ),
    Airblade(usize),
}

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
pub(super) struct Prevention {
    pub remaining: usize,
    pub source: Side,
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::optional_site")
    )]
    conditional: Option<Site>,
    offer: Offer,
    after_pass: bool,
}

fn paid(g: &Game) -> Result<Option<Offer>> {
    if g.run.as_ref().is_none_or(|run| run.ended) {
        return Ok(None);
    }
    let mut found = None;
    for (slot, piece) in g.rig.active(g.serial) {
        if !triggers(piece.id).on_before_damage {
            continue;
        }
        if card(piece.id).id != "airbladex_jsrf_ed" {
            return Err("Unsupported paid damage prevention");
        }
        if piece.power.unwrap_or(0) > 0 && found.replace(Offer::Airblade(slot)).is_some() {
            return Err("Unsupported order of Runner prevention sources");
        }
    }
    Ok(found)
}

impl Prevention {
    pub(super) fn begin(g: &Game, remaining: usize, source: Side) -> Result<Option<Self>> {
        let mut conditional = None;
        for (site, piece) in crate::servers::roots::sources(g) {
            if !triggers(piece.id).on_before_damage {
                continue;
            }
            if card(piece.id).id != "prana_condenser" || conditional.replace(site).is_some() {
                return Err("Unsupported Corp damage prevention source or order");
            }
        }
        let runner = paid(g)?;
        let corp = conditional.map(Offer::Condenser);
        let (first, second) = if g.active == Side::Runner {
            (runner, corp)
        } else {
            (corp, runner)
        };
        Ok(first.or(second).map(|offer| Self {
            remaining,
            source,
            conditional,
            offer,
            after_pass: first.is_none(),
        }))
    }

    pub(super) fn side(self) -> Side {
        match self.offer {
            Offer::Condenser(_) => Side::Corp,
            Offer::Airblade(_) => Side::Runner,
        }
    }

    pub(super) fn focus(self, g: &Game) -> Value {
        match self.offer {
            Offer::Condenser(site) => g
                .servers
                .get(site)
                .unwrap()
                .projection(site.0.starts_with("remote"), Some(Side::Corp)),
            Offer::Airblade(slot) => crate::rig::credits::installed_focus(g, slot),
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        match self.offer {
            Offer::Condenser(_) => out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                ..Default::default()
            })),
            Offer::Airblade(slot) => {
                let limit = usize::from(g.rig.pieces[slot].power.unwrap_or(0)).min(self.remaining);
                out.extend((0..=limit).map(|i| Action {
                    kind: "choice",
                    purpose: Some("preventDamage"),
                    contribution: Some(i as i16),
                    ..Default::default()
                }));
            }
        }
    }

    /// True when another player has a choice. With one unique source per
    /// seat, exhausting the current offers hands priority to the other seat.
    /// Changing the amount clears previous passes, declining does not.
    pub(super) fn answer(&mut self, g: &mut Game, action: Action) -> Result<bool> {
        let prevented = match self.offer {
            Offer::Condenser(site) => {
                if action.answer == Some(true) {
                    let p = g.servers.get_mut(site).ok_or("Missing Prana Condenser")?;
                    p.power = p.power.checked_add(1).ok_or("Prana power overflow")?;
                    g.credits[0] += 3;
                    self.conditional = None;
                    1
                } else {
                    0
                }
            }
            Offer::Airblade(slot) => {
                let count = action.contribution.unwrap() as u16;
                entry::spend_airblade(g, slot, count)?;
                usize::from(count)
            }
        };
        self.remaining -= prevented;
        if self.remaining == 0 || (prevented == 0 && self.after_pass) {
            return Ok(false);
        }
        self.after_pass = true;
        let other = match self.side() {
            Side::Corp => paid(g)?,
            Side::Runner => self.conditional.map(Offer::Condenser),
        };
        if let Some(next) = other {
            self.offer = next;
            return Ok(true);
        }
        Ok(false)
    }
}
