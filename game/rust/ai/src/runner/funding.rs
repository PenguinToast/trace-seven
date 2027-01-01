//! Timing of pool-only losses relative to the last activation. Both the
//! attacker and defender quote the same ordered encounter payments.
use super::*;
use trace7_rules::cards::{CorpEffect, Event, effects};

#[derive(Default, Copy, Clone)]
pub(crate) struct EncounterFunds {
    pub entry: i64,
    pub between: i64,
    pub after: i64,
    pub gain: i64,
    pub unbroken: i64,
}

impl Seat<'_> {
    pub(crate) fn encounter_funds(
        &self,
        ice: &Seen,
        site: &str,
        price: Option<i64>,
    ) -> EncounterFunds {
        let projected;
        let ice = if ice.subs.is_empty()
            && !ice.rezzed
            && let Some(print) = ice.print()
        {
            projected = self.rez_layer(ice, print, self.server(site));
            &projected
        } else {
            ice
        };
        let entry = rules(ice)
            .and_then(|d| d.ice?.encounter_drain)
            .filter(|d| !ice.suppressed && d.offered(ice.counters.advancement.max(0) as usize))
            .map_or(0, |d| i64::from(d.credits));
        let printed = ice
            .subs
            .iter()
            .filter(|r| !r.fired && !r.broken && !r.granted && !r.effect.safe_to_fire)
            .count();
        let per_row = ice
            .print()
            .filter(|_| !ice.suppressed)
            .into_iter()
            .flat_map(|id| effects(id, Event::EachPrintedBreak))
            .map(|e| match e {
                Effect::Corp(CorpEffect::LoseRunnerCredits(n)) => i64::from(n),
                _ => 0,
            })
            .sum::<i64>();
        let mut charge = EncounterFunds {
            entry,
            ..Default::default()
        };
        if let Some(paid) = price {
            let count = printed.min(self.breaks_needed(ice));
            let drain = self.break_drain(ice);
            if drain > 0 || (per_row > 0 && count > 0) {
                let strength = self.encounter_strength(ice);
                let rows = self.breaks_needed(ice);
                // Use the very same payment as the route. A derez breaks
                // nothing, and only earlier batches can drain the pool
                // before the final activation.
                let quote = self
                    .rig()
                    .filter_map(|tool| self.breaker_quote_at(tool, ice, strength, rows))
                    .filter(|q| q.credits == paid)
                    .max_by_key(|q| (q.batch.is_none(), q.batch));
                if let Some(batch) = quote.map_or(Some(NonZeroUsize::MIN), |q| q.batch) {
                    let batch = batch.get();
                    if paid > 0 && count > 0 {
                        charge.between = per_row * ((count - 1) / batch * batch) as i64;
                    }
                    charge.after = drain + per_row * count as i64 - charge.between;
                }
            }
        }
        for r in ice.subs.iter().filter(|r| !r.fired && !r.broken) {
            charge.gain += r.effect.runner_gain.unwrap_or(0);
            charge.unbroken += r.credit_loss().unwrap_or(0);
        }
        charge
    }

    /// A partial paid break can preserve the answer to an inner stop even
    /// if the Runner cannot cover all the rows on this layer.
    pub(super) fn protect_rig(&self, site: &str, layer: &Seen) -> Option<i64> {
        let returns = layer
            .subs
            .iter()
            .filter(|r| !r.broken && !r.fired && r.effect.return_to_grip)
            .count();
        if returns == 0
            || self.view.rig.is_empty()
            || !self
                .server(site)
                .ice
                .iter()
                .take_while(|p| p.uid != layer.uid)
                .any(|p| {
                    p.rezzed
                        && p.subs
                            .iter()
                            .any(|r| r.effect.end.is_some() || r.effect.no_steal)
                })
        {
            return None;
        }
        let fee = self
            .native_break(layer, returns)
            .filter(|(clicks, _)| *clicks == 0)
            .map_or(i64::MAX, |(_, fee)| fee);
        Some(fee)
    }

    pub(super) fn native_break(&self, ice: &Seen, count: usize) -> Option<(i64, i64)> {
        if count == 0 {
            return None;
        }
        Some(ice.printed_break(&self.view.runner)?.price(count))
    }
}

impl Seat<'_> {
    /// The complete quick break includes a beneficial row and may be
    /// unaffordable. Preserve the payout by buying only the stops.
    pub(super) fn selective_pump(&self) -> Option<usize> {
        let ice = self.ice()?;
        if self.view.phase != "encounter-ice"
            || !ice
                .subs
                .iter()
                .any(|s| !s.fired && !s.broken && s.effect.runner_gain.is_some())
            || self.breaks_needed(ice) == 0
        {
            return None;
        }
        let funds = self.current_break_funds()?;
        self.view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == OfferKind::Ability && a.pump_strength > 0)
            .filter_map(|(i, a)| {
                let source = self.rig().find(|t| Some(&t.uid) == a.card.as_ref())?;
                let price = self.tool_bill(ice, source)?.ordinary(&funds.program);
                (price <= funds.ordinary && source.strength? < ice.strength?).then_some((price, i))
            })
            .min()
            .map(|(_, i)| i)
    }
}
