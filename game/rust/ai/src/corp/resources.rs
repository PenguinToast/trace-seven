//! Hard Corp preserves cover in HQ and only exposes income that can pay.
use super::*;
use trace7_rules::cards::{CorpEffect, Event, effects};

impl Seat<'_> {
    /// A net return of one credit is already available as a basic click.
    pub(super) fn net_income_priority(&self, net: i64) -> i64 {
        if net < 2 {
            0
        } else {
            (if self.credits < 12 { 70 } else { 34 }) + net.min(8) * 3
        }
    }

    /// Value the advancement on the selected copy. Wait for a second
    /// counter before exposing it unless this run threatens that server.
    pub(super) fn advancement_bank(&self, a: &Offer) -> Option<i64> {
        if !matches!(a.kind, "advance" | "rez" | "ability") {
            return None;
        }
        let d = rules(a)?;
        let first = d.advancement_cash_out(1)?;
        let (site, card) = self.view.servers.iter().find_map(|site| {
            Some((
                site,
                site.root.iter().find(|p| Some(&p.uid) == a.card.as_ref())?,
            ))
        })?;
        let n = card.counters.advancement;
        let rate = if n == 1 {
            i64::from(d.advancement_cash_out(2)?) - i64::from(first)
        } else {
            i64::from(first)
        };
        let threatened = self.view.run.as_ref().is_some_and(|r| r.server == site.id);
        Some(match a.kind {
            "ability" if n > 0 => {
                let counters = i16::try_from(n).ok()?;
                let offered = a.direct_ability()?.advancement_cash_out(counters)?;
                if offered == d.advancement_cash_out(counters)? {
                    110
                } else {
                    0
                }
            }
            "rez" if n >= 2 || n > 0 && (threatened || self.credits == 0) => 90,
            "advance" if n < 2 && self.credits < 9 && rate - cost(a) > 1 => {
                self.net_income_priority(rate - cost(a))
            }
            "advance" if n == 0 => 60,
            "advance" if n == 1 => 44,
            _ => 0,
        })
    }

    pub(super) fn shared_hard_policy(&self) -> bool {
        self.level == ARCHITECT && self.shared_policy()
    }

    pub(super) fn shared_policy(&self) -> bool {
        self.level != APPRENTICE
            && self.view.mission.is_none()
            && !self
                .view
                .heist
                .as_ref()
                .is_some_and(|raid| raid.job == trace7_rules::observation::HeistJob::Relay)
    }
    pub(super) fn exposed_income(&self, s: &Server, d: &Definition) -> bool {
        if !self.shared_hard_policy()
            || self.view.phase != "action"
            || self.clicks != 1
            || self.credits < 10
            || self.hand.len() as i64 > self.view.corp.limit
            || !s.ice.is_empty()
            || !s.root.is_empty()
            || !d.ai.iter().any(|h| matches!(h, Hint::DeferredIncome))
        {
            return false;
        }
        let runner = &self.view.runner;
        let rewarded = runner
            .active_identity
            .and_then(definition)
            .is_some_and(|d| d.triggers.iter().any(|t| t.on == Event::FirstAccessTrash));
        self.rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .any(|d| {
                let alternative = d.modifiers.iter().any(|m| match *m {
                    Modifier::TrashToAccessTrashDraw(_) => true,
                    Modifier::AccessTrashWithGrip(n) => {
                        rewarded && usize::from(n) <= runner.hand_size
                    }
                    _ => false,
                });
                alternative || rewarded && d.ai.iter().any(|h| matches!(h, Hint::TrashPayoff))
            })
    }

    /// Recycle even a modest card before finishing an optional shuffle.
    /// The ordinary decline score would otherwise outrank it after the
    /// Corp has already removed the asset from play. Restrict this to the
    /// Archives recycler, as HQ rescue and advancement have different costs.
    pub(super) fn archive_recycling(&self, a: &Offer) -> Option<i64> {
        use trace7_rules::{cards::ice::Pick, observation::Interaction};
        if let Some(Interaction::IcePick(Pick::ShuffleIntoDeck)) = a.interaction {
            // Reload from Archives before thinning HQ. With no next
            // mandatory draw left, even a card in HQ can buy a turn.
            let corp = &self.view.corp;
            let value = self.hq_preservation(a.id?);
            if corp.discard.iter().any(|p| Some(&p.uid) == a.card.as_ref()) {
                return Some(100 + value);
            }
            return Some(if corp.deck == 0 { 90 - value / 3 } else { -10 });
        }
        let done = crate::choices::closes_selection(a);
        if done
            && self.view.corp.deck == 0
            && self.view.offers.iter().any(|o| {
                matches!(
                    o.interaction,
                    Some(Interaction::IcePick(Pick::ShuffleIntoDeck))
                )
            })
        {
            // Decline normally beats a marginal transfer. It cannot
            // beat the only way to survive the next mandatory draw.
            return Some(0);
        }
        if !done && a.pick_purpose != Some("recycle") {
            return None;
        }
        let from_asset = self
            .view
            .focus
            .as_ref()
            .and_then(rules)
            .and_then(research::recycler)
            .is_some();
        if !from_asset {
            return (a.pick_purpose == Some("recycle") && !a.unselect && agenda(a)).then_some(145);
        }
        if done {
            return self
                .view
                .offers
                .iter()
                .any(|p| p.pick_purpose == Some("recycle"))
                .then_some(-5);
        }
        if a.unselect {
            return Some(-10);
        }
        let picked = self
            .view
            .corp
            .discard
            .iter()
            .find(|p| Some(&p.uid) == a.card.as_ref())?;
        let id = picked.id?;
        if let Some(points) = crate::prizes::prize(id, true) {
            return Some(200 + points as i64);
        }
        Some(self.hq_preservation(id))
    }

    pub(super) fn restore_priority(&self, a: &Offer) -> Option<i64> {
        let v = self.view;
        if a.kind != "select"
            || !v
                .corp
                .discard
                .iter()
                .any(|p| Some(&p.uid) == a.card.as_ref())
            || !v.focus.as_ref()?.id.is_some_and(|id| {
                effects(id, Event::Scored)
                    .any(|e| matches!(e, Effect::Corp(CorpEffect::OptionalRecover)))
            })
        {
            return None;
        }
        let built = self.protected_rooms();
        // Recover a missing guard while building. With enough rooms,
        // use the board to fund the next scoring operation instead.
        if printed(a)?.kind == Kind::Ice
            && built < 3
            && !self
                .hand
                .iter()
                .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Ice))
        {
            return Some(189);
        }
        let d = rules(a)?;
        let place =
            d.ai.iter()
                .any(|h| matches!(h, Hint::ProtectedRemoteAdvancement));
        let cash = remotes::remote_income(d);
        if self.hand.iter().any(|p| p.id == a.id) {
            return (place || cash).then_some(88);
        }
        // A funded immediate score takes precedence in remote_choice.
        if cash && built >= 2 && self.credits < 6 {
            return Some(188);
        }
        if place {
            return Some(170);
        }
        if !self.shared_hard_policy() {
            return None;
        }
        if self.credits >= 10 {
            let next_draw = i64::from(self.clicks == 0);
            if d.ai.iter().any(|h| matches!(h, Hint::FlexibleIncome))
                && v.corp.deck - next_draw >= 5
                && self.hand.len() as i64 + next_draw <= v.corp.limit - 2
            {
                return Some(115);
            }
            if printed(a)?.kind == Kind::Upgrade
                && v.servers
                    .iter()
                    .any(|s| remote(s) && !s.ice.is_empty() && s.root.is_empty())
            {
                return Some(110);
            }
        }
        if d.play.iter().any(|e| e.credit_gain().is_some()) {
            return Some(
                if !self.hand.is_empty()
                    && d.play.contains(&Effect::Corp(CorpEffect::TrashFromHand))
                {
                    77
                } else {
                    94
                },
            );
        }
        None
    }
    pub(super) fn reserve_upgrade(&self, site: &Server, price: i64) -> bool {
        if !self.shared_hard_policy()
            || !remote(site)
            || site.root.len() != 1
            || !self.hand.iter().any(agenda)
        {
            return false;
        }
        let v = self.view;
        let gate = &site.root[0];
        let Some(trash) = printed(gate)
            .filter(|p| p.kind == Kind::Upgrade)
            .and_then(|p| p.trash)
        else {
            return false;
        };
        let Some(run) = v.run.as_ref() else {
            return false;
        };
        let Some(ice) = run.ice.as_ref() else {
            return false;
        };
        price > i64::from(printed(ice).and_then(|p| p.cost).unwrap_or(0))
            && v.offers.iter().any(|a| a.kind == "continue")
            && v.offers.iter().any(|a| {
                a.kind == "rez"
                    && a.card.as_ref() == Some(&gate.uid)
                    && self.credits - price < a.rez_pool_cost()
            })
            && !site
                .ice
                .iter()
                .take(run.position.saturating_sub(1))
                .any(|p| p.rezzed)
            && self
                .layer_cost(ice)
                .map(|q| q.ordinary(0))
                .is_some_and(|fee| {
                    fee < price && fee + i64::from(trash) <= self.runner_funds(site).ordinary
                })
    }
}
