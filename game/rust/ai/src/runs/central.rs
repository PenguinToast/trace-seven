//! The server whose ice is traversed, the server where success triggers,
//! and the pile breached can be three distinct rules questions.
use super::*;
use crate::{Modifier, Seat, definition};
use trace7_rules::cards::{Event, RunnerEffect, effects};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Alternate {
    pub via: PrintId,
    pub entry: Central,
    pub success: Central,
    pub breach: Central,
    pub bonus: u8,
    pub takes_tag: bool,
    pub clicks: i64,
}

impl Seat<'_> {
    /// An approach redirect lands inside the destination ice.
    /// Only that root offers approach payments, even if the source
    /// server would have suppressed its own success.
    pub(crate) fn redirected(&self, entry: &str, via: Option<PrintId>) -> Option<Central> {
        let via = via?;
        match *definition(via)?.run_notes.redirect? {
            trace7_rules::cards::Redirect::Optional { from, .. } if from.id() == entry => {
                self.open_redirect(via)
            }
            trace7_rules::cards::Redirect::Forced { from, to } if from.id() == entry => Some(to),
            _ => None,
        }
    }

    pub(crate) fn alternate(&self, via: PrintId) -> Option<Alternate> {
        let d = definition(via)?;
        let (step, clicks) = if d.run_notes.redirect.is_some() && via.card().kind == Kind::Event {
            (d.play_runs().next()?, crate::play_clicks(via))
        } else {
            d.run_abilities()
                .find_map(|(ability, step)| Some((step, i64::from(ability.cost.clicks()?))))?
        };
        let run = step.run;
        let entry = match run.target {
            Target::Archives => Central::Archives,
            Target::Hq => Central::Hq,
            Target::Rd => Central::Rd,
            _ => return None,
        };
        let redirect = self.redirected(entry.id(), Some(via));
        if redirect.is_none() && self.success_blocked(entry.id()) {
            return None;
        }
        let success = redirect.or(run.success_server).unwrap_or(entry);
        let (breach, mut bonus) = d
            .modifiers
            .iter()
            .find_map(|m| match *m {
                Modifier::BreachInstead { from, to, extra } if from == entry => Some((to, extra)),
                _ => None,
            })
            .or_else(|| redirect.or(run.success_server).map(|target| (target, 0)))?;
        // Both seats start with the current central quota. A mandatory
        // first tag changes that quota before the breach. Once paid, the
        // ordinary tagged quota already includes these installations.
        if step.takes_tag()
            && self.view.run.is_none()
            && !self.view.runner.tagged()
            && matches!(breach, Central::Rd | Central::Hq)
        {
            bonus = bonus.saturating_add(self.tagged_access_bonus());
        }
        if breach == Central::Rd {
            // A reaction can observe any qualifying breach from that
            // server, even when a different card started this run.
            let threat = self.view.corp.points.max(self.view.runner.points) as i16;
            for p in self.rig().filter(|p| !p.suppressed) {
                if let Some(id) = p.id
                    && definition(id)
                        .and_then(|d| d.reaction(Event::RdBreach))
                        .and_then(|r| r.breach_eligible(Some(entry.id()), threat))
                        == Some(true)
                {
                    for e in effects(id, Event::RdBreach) {
                        if let Effect::Runner(RunnerEffect::ExtraAccess(n)) = e {
                            bonus = bonus.saturating_add(n);
                        }
                    }
                }
            }
        }
        Some(Alternate {
            via,
            entry,
            success,
            breach,
            bonus,
            takes_tag: step.takes_tag(),
            clicks,
        })
    }
}
