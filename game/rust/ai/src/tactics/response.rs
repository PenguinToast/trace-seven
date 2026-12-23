//! Treat a paid prevention and a recovered operation as separate choices.
//! Refresh all three balances after each response. The prior turn's public
//! run result is independent of how many log entries the viewer retained.
use super::*;
use trace7_rules::cards::{CorpEffect, orders::Search, preventable_damage};

pub(crate) fn recovery(d: &Definition) -> bool {
    d.abilities.iter().any(|a| {
        a.effects()
            .iter()
            .any(|e| matches!(e, Effect::Corp(CorpEffect::ToHq(Search::FromArchives))))
    })
}

impl Seat<'_> {
    pub(crate) fn lethal_response(&self) -> Option<usize> {
        let v = self.view;
        if self.opponent.is_none()
            || !v.active.is_corp()
            || self.clicks <= 0
            || !v.corp.last_successful_run
            || self.flatline_blocked()
        {
            return None;
        }
        let recovering =
            v.phase == "choice" && v.focus.as_ref().and_then(rules).is_some_and(recovery);
        if v.phase != "action" && !recovering {
            return None;
        }
        let threat = v.corp.points.max(v.runner.points);
        let ability = v
            .offers
            .iter()
            .position(|a| a.kind == "ability" && rules(a).is_some_and(recovery));
        preventable_damage().iter().find_map(|&id| {
            let d = definition(id)?;
            let (hit, payment) = d.timing.preventable_damage?;
            if hit == 0
                || payment == 0
                || !d.requires.contains(&Condition::SuccessfulLastTurn)
                || d.requires
                    .iter()
                    .any(|c| matches!(c,Condition::Threat(n) if threat<i64::from(*n)))
            {
                return None;
            }
            let need =
                1 + v.runner.hand_size as i64 / hit as i64 + v.runner.credits / i64::from(payment);
            let price = i64::from(id.card().cost?);
            let held = self.hand.iter().filter(|p| p.id == Some(id)).count() as i64;
            if need > self.clicks
                || price * need > self.credits + self.clicks - need
                || held + i64::from(recovering || ability.is_some()) < need
                || held == 0 && !v.corp.discard.iter().any(|p| p.id == Some(id))
            {
                return None;
            }
            if recovering {
                return v
                    .offers
                    .iter()
                    .position(|a| a.id == Some(id) && a.pick_purpose == Some("recover"));
            }
            if let Some(i) = v
                .offers
                .iter()
                .position(|a| a.kind == "play" && a.id == Some(id) && !a.play_warning)
            {
                return Some(i);
            }
            if self.credits < price {
                return v.offers.iter().position(|a| a.kind == "credit");
            }
            (held == 0).then_some(ability).flatten()
        })
    }
}
