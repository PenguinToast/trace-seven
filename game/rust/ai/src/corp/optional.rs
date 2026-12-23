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
