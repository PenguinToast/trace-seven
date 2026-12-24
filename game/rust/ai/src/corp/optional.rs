//! Optional Corp decisions about keeping a server defended.
use super::*;
use trace7_rules::cards::{CorpEffect, Event, RunnerEffect, Target, TurnQuestion, effects};

fn rewards_hq(card: &Seen) -> bool {
    let Some(id) = card.id else { return false };
    if let Some(rule) = rules(card)
        && rule.run_abilities().any(|(_, step)| {
            step.run.take_on_success > 0
                && matches!(
                    step.run.target,
                    Target::Hq
                        | Target::UnrunCentral
                        | Target::Central
                        | Target::HqOrRd
                        | Target::Any
                )
        })
    {
        return true;
    }

    // More power is only valuable up to this copy's printed access cap.
    let gains_power = effects(id, Event::SuccessfulHq)
        .any(|e| matches!(e, Effect::Runner(RunnerEffect::Power(1..))));
    gains_power
        && effects(id, Event::RdBreach).any(|step| match step {
            Effect::Runner(RunnerEffect::ExtraAccessForPower(limit)) => {
                card.counters.power < i64::from(limit)
            }
            _ => false,
        })
}

impl Seat<'_> {
    pub(super) fn hq_income(&self) -> bool {
        self.rig().filter(|p| !p.suppressed).any(rewards_hq)
            || self.view.heist.as_ref().is_some_and(|raid| {
                raid.boons.iter().any(|b| {
                    matches!(
                        b,
                        trace7_rules::cards::heist::Boon::FirstBreach { server: "hq", .. }
                    )
                })
            })
    }

    fn temporary_rez(&self, limit: usize) -> bool {
        let Some(run) = self.view.run.as_ref() else {
            return false;
        };
        let site = self.server(&run.server);
        let ready = site.ice.iter().filter(|p| !p.rezzed).take(limit);
        let count = ready.clone().count();
        if count == 0 {
            return false;
        }
        let risk = match run.server.as_str() {
            "rd" => self.rd_risk(self.installed_accesses("rd") as usize),
            "hq" => Some(self.hq_risk(None, self.installed_accesses("hq") as usize)),
            _ => None,
        };
        if risk.is_some_and(|(hit, _)| hit == 0.)
            && site.root.is_empty()
            && !(site.id == "hq" && self.hq_income())
        {
            return false;
        }
        if site.ice.iter().any(|p| p.rezzed) {
            // At turn end, even a layer already active before the rez
            // can be switched off. Include public mid-run search options.
            let layer = defense::Layer::Rezzed;
            if self.coverage_with(site, 0, layer).stop {
                return false;
            }
            if count < limit
                && ready.map(defense::fee).sum::<i64>() <= self.credits
                && !risk.is_some_and(|(_, win)| win > 0.)
                && !site.root.iter().any(agenda)
            {
                return false;
            }
        }
        true
    }

    /// Some automatic grants still offer an explicit decline. A free
    /// trash can remove an expensive resource or a hosted Trojan.
    pub(super) fn optional_reward(&self, a: &Offer) -> Option<i64> {
        let v = self.view;
        if self.level != ARCHITECT || !self.practice || a.unselect {
            return None;
        }
        let source = v.focus.as_ref()?;
        let d = rules(source)?;
        // The theft trigger follows the card to the Runner's score area.
        if crate::tactics::response::recovery(d)
            && v.runner.scored.iter().any(|p| p.uid == source.uid)
        {
            if a.answer == Some(true) {
                let hq = v.run.as_ref().is_some_and(|r| r.server == "hq");
                return v
                    .corp
                    .discard
                    .iter()
                    .any(|p| !agenda(p) || !hq)
                    .then_some(120);
            }
            return self.optional_recovery(a);
        }
        if a.kind != "select" {
            return None;
        }
        let card = printed(a)?;
        if !card.side.is_corp() {
            let id = source.id?;
            let remove = [Event::Scored, Event::RezzedAgainstThisServer]
                .into_iter()
                .flat_map(|event| effects(id, event))
                .any(|e| {
                    matches!(
                        e,
                        Effect::Corp(
                            CorpEffect::OptionalTrashResource
                                | CorpEffect::OptionalTrashTrojan
                                | CorpEffect::TrashResources { .. }
                        )
                    )
                });
            return remove.then_some(125 + i64::from(card.cost.unwrap_or_default()));
        }
        // A passed bioroid can give a large discount on another ice.
        // Reserve cash for the rest of the defense before spending it.
        if card.kind != Kind::Ice {
            return None;
        }
        let discount = d.modifiers.iter().find_map(|m| match m {
            Modifier::PassRezDiscount { amount, .. } => Some(i64::from(*amount)),
            _ => None,
        })?;
        let (site, piece) = v.servers.iter().find_map(|s| {
            s.ice
                .iter()
                .find(|p| Some(&p.uid) == a.card.as_ref())
                .map(|p| (s, p))
        })?;
        let price = (defense::fee(piece) - discount).max(0);
        Some(
            if price == 0 || !self.breaks_reserve(self.credits - price, Some(site)) {
                140 - price
            } else {
                0
            },
        )
    }

    /// Rescue an Archives prize during the attack. On other servers,
    /// recover a useful card to dilute HQ before the breach.
    pub(super) fn optional_recovery(&self, a: &Offer) -> Option<i64> {
        if a.kind != "select"
            || a.unselect
            || !self
                .view
                .corp
                .discard
                .iter()
                .any(|p| Some(&p.uid) == a.card.as_ref())
        {
            return None;
        }
        let archives = self
            .view
            .run
            .as_ref()
            .is_some_and(|r| r.server == "archives");
        Some(if !agenda(a) {
            100 + self.hq_preservation(a.id?)
        } else if archives {
            210
        } else {
            94
        })
    }

    pub(super) fn optional_defense(&self) -> Option<usize> {
        let menu = &self.view.offers;
        let source = self.view.focus.as_ref()?.id?;
        let d = definition(source)?;
        let lease = effects(source, Event::RunStarted).find_map(|e| match e {
            Effect::Corp(CorpEffect::LeaseAttackedIce(count)) => Some(usize::from(count)),
            _ => None,
        });
        if !menu.iter().any(|a| a.answer == Some(true)) {
            // The payment and choosing the ice are separate decisions.
            // Restrict this to the live run, never the later derez.
            lease?;
            self.view.run.as_ref()?;
            return menu
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    a.kind == "select"
                        && !a.unselect
                        && printed(*a).is_some_and(|f| f.kind == Kind::Ice)
                })
                .max_by_key(|(_, a)| printed(*a).and_then(|f| f.cost))
                .map(|(i, _)| i);
        }
        let yes = if self.practice
            && d.triggers.iter().any(|t| {
                t.on == Event::TurnStarted
                    && matches!(t.preview_key(), Some(TurnQuestion::ReturnToHand))
            }) {
            false
        } else if d.ice.is_some_and(|ice| ice.encounter_drain.is_some()) {
            self.view.runner.credits > 0
        } else {
            self.temporary_rez(lease?)
        };
        if !yes
            && let Some(i) = menu
                .iter()
                .position(|a| a.mode.as_deref() == Some("skip-window"))
        {
            return Some(i);
        }
        menu.iter().position(|a| a.answer == Some(yes))
    }
}
