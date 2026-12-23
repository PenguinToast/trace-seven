//! Hard Corp preserves cover in HQ and only exposes income that can pay.
use super::*;
use trace7_rules::cards::{CorpEffect, Event, effects};

impl Seat<'_> {
    pub(super) fn shared_hard_policy(&self) -> bool {
        self.level == ARCHITECT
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

    /// A spare shuffle can put useful cards back in R&D. Restrict this
    /// ranking to the Archives choices, leaving HQ rescue, advancement
    /// payments and choices already made to their own decision rules.
    pub(super) fn archive_recycling(&self, a: &Offer) -> Option<i64> {
        if a.pick_purpose != Some("recycle") || a.unselect {
            return None;
        }
        if agenda(a) {
            return Some(145);
        }
        let source = self.view.focus.as_ref()?;
        let _capacity = research::recycler(rules(source)?)?;
        let picked = self
            .view
            .corp
            .discard
            .iter()
            .find(|p| Some(&p.uid) == a.card.as_ref())?;
        let face = printed(picked)?;
        let d = rules(picked)?;
        let keep = if d
            .ai
            .iter()
            .any(|h| matches!(h, Hint::ProtectedRemoteAdvancement))
        {
            10
        } else if face.unique
            && self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .any(|p| p.id == picked.id)
        {
            0
        } else if research::recycler(d).is_some() {
            7
        } else if face.has_subtype("transaction") || income(d) {
            6
        } else if face.kind == Kind::Ice {
            4
        } else {
            2
        };
        Some(keep * 20)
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
        let d = rules(a)?;
        if self.hand.iter().any(|p| p.id == a.id) {
            return None;
        }
        if d.ai
            .iter()
            .any(|h| matches!(h, Hint::ProtectedRemoteAdvancement))
        {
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
        if d.play.iter().any(|e| matches!(e, Effect::Gain(_))) {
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
                    && self.credits - price < cost(a)
            })
            && !site
                .ice
                .iter()
                .take(run.position.saturating_sub(1))
                .any(|p| p.rezzed)
            && self.route_price(ice).is_some_and(|fee| {
                fee < price && fee + i64::from(trash) <= v.runner.credits + run.credits
            })
    }
}
