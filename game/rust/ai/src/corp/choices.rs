//! Corp prompts use the cost and target information disclosed to this seat.
//! A declined install or rez must compete against exactly the offered cards.
use super::*;
use trace7_rules::cards::{Event, RunnerEffect, Subroutine, ai::Setup, effects};

impl Seat<'_> {
    fn rig_removal_value(&self, target: &Seen) -> Option<i64> {
        let id = target.id?;
        let d = definition(id)?;
        let repeated = d
            .modifiers
            .iter()
            .any(|m| matches!(m, Modifier::BlockFastScore | Modifier::ExtraBreach(..)))
            || d.ai
                .iter()
                .any(|h| matches!(h, Hint::Setup(Setup::GrowingAccess)))
            || [Event::HqAccessCount, Event::RdAccessCount]
                .into_iter()
                .flat_map(|event| effects(id, event))
                .any(|e| matches!(e, Effect::Runner(RunnerEffect::ExtraAccessPerVirus)));
        let mut value = if repeated {
            8.
        } else if d
            .modifiers
            .iter()
            .any(|m| matches!(m, Modifier::FirstBreachHq(_)))
        {
            4.
        } else {
            f64::from(id.card().cost.unwrap_or_default()) / 3.
        };
        if d.breaker.is_some() && !target.suppressed {
            let cash = self.credits + 2;
            for site in &self.view.servers {
                let before = self.guard(site, cash);
                let after = self.prepared_defense(
                    site,
                    cash,
                    defense::Layer::Current,
                    defense::Tools::Without(target),
                    0,
                );
                let gain = after.tax.min(10.) - before.tax.min(10.);
                value += gain * if remote(site) { 2. } else { 1. };
            }
        }
        Some((value * 10.).round() as i64)
    }

    pub(crate) fn discard_from_hq(&self, a: &Offer) -> i64 {
        let Some(id) = a.id else { return 0 };
        let retain = match id.name() {
            _ if id.card().kind == Kind::Agenda => 18,
            "retribution" | "public_trail" if self.level == ARCHITECT => 6,
            "hedge_fund" | "seamless_launch" | "hansei_review" => 7,
            _ if id.card().kind == Kind::Ice => 3,
            _ => 2,
        };
        // Only copies still in HQ count. Installing a card does not make
        // the next one in hand redundant for this discard decision.
        let duplicate = self
            .hand
            .iter()
            .filter(|p| p.id == Some(id))
            .nth(1)
            .is_some();
        10 * (21 - retain + if duplicate { 2 } else { 0 })
    }

    pub(crate) fn corp_prompt(&self, a: &Offer) -> Option<i64> {
        if a.trigger {
            return None;
        }
        let source = self.view.focus.as_ref().and_then(Visible::print);
        let mode = a.mode.as_deref();
        if self.level == ARCHITECT
            && a.pick_purpose == Some("trash")
            && let Some(target) = self.rig().find(|p| Some(&p.uid) == a.card.as_ref())
        {
            return self.rig_removal_value(target);
        }
        if a.id.is_some_and(|id| id.card().side.is_corp())
            && (a.pick_purpose == Some("trash")
                || source.map(PrintId::name) == Some("hansei_review"))
            && self.hand.iter().any(|p| Some(&p.uid) == a.card.as_ref())
        {
            return Some(self.discard_from_hq(a));
        }
        if source.map(PrintId::name) == Some("predictive_planogram") {
            let c = &self.view.corp;
            if self.level == ARCHITECT && c.deck < 5 {
                return Some(if mode == Some("gain") { 80 } else { 0 });
            }
            if matches!(mode, Some("draw-gain" | "gain-draw")) {
                return Some(120);
            }
            let draw = self.level == ARCHITECT
                && self.credits >= 7
                && self.hand.len() as i64 + 2 <= c.limit;
            return Some(if draw == (mode == Some("draw")) {
                80
            } else {
                10
            });
        }
        if matches!(mode, Some("draw" | "gain"))
            && source.and_then(definition).is_some_and(|d| {
                d.ai.iter()
                    .any(|h| matches!(h, Hint::Setup(Setup::CreditsOrCards)))
            })
        {
            // The Runner gets the benefit. Deny the immediate credits.
            return Some(if mode == Some("draw") { 30 } else { 10 });
        }
        if matches!(
            mode,
            Some("draw" | "gain" | "gain-1-click" | "draw-2-cards" | "gain-2-credits")
        ) && matches!(
            source.map(PrintId::name),
            Some("red_level_clearance" | "nbn_reality_plus" | "fully_operational")
        ) {
            let c = &self.view.corp;
            let draw = c.deck >= 5 && self.hand.len() as i64 + 2 <= c.limit && c.credits >= 6;
            return Some(if mode == Some("gain-1-click") {
                130
            } else if draw == matches!(mode, Some("draw" | "draw-2-cards")) {
                100
            } else {
                10
            });
        }
        if a.pick_purpose == Some("draw")
            && let Some(yes) = a.answer
        {
            return Some(if yes { 50 } else { -5 });
        }
        let free_rez = || {
            source.is_some_and(|id| {
                [Event::Scored, Event::Stolen]
                    .into_iter()
                    .flat_map(|event| effects(id, event))
                    .any(|e| matches!(e, Effect::OptionalRezIce))
            })
        };
        let inward = || {
            self.view
                .run
                .as_ref()
                .and_then(|r| r.ice.as_ref())
                .and_then(rules)
                .or_else(|| source.and_then(definition))
                .and_then(|d| d.ice)
                .is_some_and(|i| {
                    i.subs
                        .iter()
                        .any(|sub| matches!(sub, Subroutine::InstallIceInward))
                })
        };
        if (mode == Some("decline") || a.answer == Some(false))
            && (free_rez()
                || inward()
                    && self
                        .view
                        .offers
                        .iter()
                        .any(|p| p.pick_purpose == Some("install")))
        {
            return Some(7);
        }
        let card = printed(a)?;
        if a.pick_purpose == Some("advance") {
            if card.kind == Kind::Agenda {
                let target = self
                    .view
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .find(|p| Some(&p.uid) == a.card.as_ref())?;
                return Some(if left(target) > 0 { 220 } else { -10 });
            }
            return Some(if !card.side.is_corp() {
                -10
            } else if card.has_subtype("ambush") || card.id == "pharos" {
                30
            } else {
                10
            });
        }
        if card.kind == Kind::Ice && a.kind == "select" {
            if free_rez() {
                return Some(50 + 10 * i64::from(card.cost.unwrap_or_default()));
            }
            if a.pick_purpose == Some("install") && inward() {
                let p = self
                    .hand
                    .iter()
                    .chain(&self.view.corp.discard)
                    .find(|p| Some(&p.uid) == a.card.as_ref())?;
                let payable = i64::from(card.cost.unwrap_or_default()) <= self.credits;
                return Some(
                    20 + 100 * i64::from(payable)
                        + (10.
                            * self.install_threat(p, self.server(&self.view.run.as_ref()?.server)))
                        .round() as i64,
                );
            }
        }
        None
    }
}
