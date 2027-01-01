//! The final card in a defended remote can be worth more than its own
//! income. Removing it also denies operations that require occupancy.
use super::*;
use trace7_rules::cards::{CorpEffect, Subroutine};

fn returns_from_archives(id: PrintId) -> bool {
    definition(id).and_then(|d| d.ice).is_some_and(|ice| {
        ice.subs.iter().any(|row| {
            matches!(row, Subroutine::Resolve(effects) if effects.iter().any(|effect|
                matches!(effect, Effect::Corp(CorpEffect::ToHq(search)) if search.from_archives())))
        })
    })
}

impl Seat<'_> {
    /// After its rez effects, a lone recycler can pay itself out before
    /// success and close the server. There is still value in forcing it
    /// early if Archives cannot yet fill the shuffle, or if it gives up
    /// another use (such as a repeatable draw). A live access, including
    /// one from another server, still uses the normal trash decision.
    pub(super) fn can_vacate(&self, site: &Server) -> bool {
        let [card] = site.root_slots() else {
            return false;
        };
        site.id.starts_with("remote")
            && site.ice.is_empty()
            && card.rezzed_text().is_some_and(|d| {
                d.abilities.len() == 1
                    && d.modifiers.is_empty()
                    && d.triggers
                        .iter()
                        .all(|t| t.on == trace7_rules::Event::Rezzed)
                    && d.archive_recovery().is_some_and(|(a, slots)| {
                        a.extra.is_none()
                            && a.requirement.is_none()
                            && !a.once
                            && self.view.corp.discard.len() >= usize::from(slots)
                    })
            })
    }

    /// Compare the public discard to the actual rig, including a
    /// possible unrezzed defender. Keep unknown ice interchangeable.
    fn risks_recovery(&self, site: &Server, cash: i64, tax: i64) -> bool {
        if !self.view.corp.discard.iter().filter_map(rules).any(|d| {
            d.ai.iter()
                .any(|h| matches!(h, Hint::ProtectedRemoteIncome | Hint::RemoteDevelopment))
        }) {
            return false;
        }
        let mut possible = None;
        site.ice.iter().filter(|p| !p.suppressed).any(|layer| {
            let unchecked = |id: PrintId| {
                if !returns_from_archives(id) {
                    return false;
                }
                let mut left = self.view.corp.credits;
                if !layer.rezzed {
                    let Some(fee) = layer.rez_cost.or_else(|| id.card().cost.map(i64::from)) else {
                        return false;
                    };
                    left -= fee + tax;
                    if left < 0 {
                        return false;
                    }
                }
                let candidate = self.defending_layer(layer, id, site, left);
                self.layer_cost(&candidate)
                    .map(|q| q.total())
                    .is_none_or(|n| n > cash)
            };
            if let Some(id) = layer.print() {
                unchecked(id)
            } else {
                possible
                    .get_or_insert_with(|| self.available_guards())
                    .keys()
                    .copied()
                    .any(unchecked)
            }
        })
    }

    pub(crate) fn remote_denial(&self, site: &Server, source: &Seen) -> f64 {
        let Some(list) = self.opponent else {
            return 0.;
        };
        if matches!(site.id.as_str(), "rd" | "hq" | "archives") || agenda(source) {
            return 0.;
        }
        let delay = self.scoring_denial(source);
        if site.ice.is_empty() || site.root_slots().len() != 1 {
            return delay;
        }
        let mut income = false;
        let mut scoring = false;
        for &id in list.keys() {
            if id.card().kind != Kind::Operation
                || self.memory.knowledge.copies(self.opponent, id) == 0
            {
                continue;
            }
            if let Some(d) = definition(id) {
                income |=
                    d.ai.iter()
                        .any(|h| matches!(h, Hint::ProtectedRemoteIncome));
                scoring |=
                    d.ai.iter()
                        .any(|h| matches!(h, Hint::ProtectedRemoteAdvancement));
            }
        }
        let staged = rules(source)
            .is_some_and(|d| d.ai.iter().any(|h| matches!(h, Hint::RemoteDevelopment)));
        let weight = if source.print().is_none() || staged {
            1.5
        } else {
            0.75
        };
        delay + weight * (u8::from(income) + u8::from(scoring)) as f64
    }

    pub(super) fn denied_operation_value(&self, site: &Server, cash: i64, tax: i64) -> i64 {
        let [source] = site.root_slots() else {
            return 0;
        };
        let denied = self.remote_denial(site, source);
        if denied <= 0. || self.risks_recovery(site, cash, tax) {
            0
        } else {
            (denied * 100.).round() as i64
        }
    }
}
