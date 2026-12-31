//! A quote is speculative. Only the activation actually paid for can
//! contribute strength to a later encounter. Keep those gains separate
//! from the starting position, which may already contain live boosts.
use super::*;
use trace7_rules::run::{BoostDuration, PumpProfile};

#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct Increases {
    first_used: bool,
    gains: Vec<Gain>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Gain {
    // Installed tools use the public installation handle. Only an unbuilt
    // candidate in a setup forecast has a print without an assigned handle.
    uid: Option<String>,
    print: PrintId,
    amount: i64,
    turn: bool,
}

impl Increases {
    pub(crate) fn next_run(&mut self) {
        self.gains.retain(|g| g.turn);
    }

    pub(crate) fn bonus(&self, uid: Option<&str>, print: Option<PrintId>) -> i64 {
        let uid = uid.filter(|s| !s.is_empty());
        self.gains
            .iter()
            .find(|g| g.uid.as_deref() == uid && Some(g.print) == print)
            .map_or(0, |g| g.amount)
    }

    pub(crate) fn on(&self, tool: &Seen) -> i64 {
        self.bonus(Some(&tool.uid), tool.id)
    }

    pub(crate) fn any(&self) -> bool {
        !self.gains.is_empty()
    }

    pub(crate) fn buy(&mut self, seat: &Seat<'_>, bill: LayerCost, same_run: bool) {
        let Some((payer, amount, retire)) = bill.increase() else {
            return;
        };
        let first = !self.first_used && seat.extends_first(payer.print);
        self.first_used |= first;
        if retire {
            return;
        }
        let uid = payer.uid.filter(|s| !s.is_empty());
        let profile = uid
            .and_then(|u| seat.rig().find(|p| p.uid == u)?.pump_profile)
            .unwrap_or_else(|| PumpProfile::printed(payer.print));
        let duration = profile.during_encounter(same_run, first);
        if let Some(prior) = self
            .gains
            .iter_mut()
            .find(|g| g.uid.as_deref() == uid && g.print == payer.print)
        {
            prior.amount += amount;
        } else if matches!(duration, BoostDuration::Run | BoostDuration::Turn) {
            self.gains.push(Gain {
                uid: uid.map(str::to_owned),
                print: payer.print,
                amount,
                turn: duration == BoostDuration::Turn,
            });
        }
    }
}

impl Seat<'_> {
    pub(super) fn extends_first(&self, print: PrintId) -> bool {
        use trace7_rules::observation::FirstBoost;
        print.card().has_subtype("icebreaker")
            && match self.view.runner.passage.first_boost {
                FirstBoost::Absent => false,
                FirstBoost::Available => true,
                FirstBoost::Used => self.access_scope == AccessScope::NextRunnerTurn,
            }
    }

    fn starting_strength(&self, card: &Seen, new_run: bool, current: bool) -> i64 {
        let strength = card
            .strength
            .or_else(|| printed(card)?.strength.map(i64::from))
            .unwrap_or_default();
        if self.access_scope == AccessScope::NextRunnerTurn {
            strength - card.temporary_strength - card.turn_strength
        } else if new_run || !self.access_scope.current_run() {
            strength - card.temporary_strength
        } else if !current {
            strength - card.encounter_strength
        } else {
            strength
        }
    }

    pub(crate) fn encounter_strength(&self, ice: &Seen) -> i64 {
        self.ice_strength_for(ice, false)
    }

    pub(super) fn ice_strength_for(&self, ice: &Seen, new_run: bool) -> i64 {
        self.starting_strength(ice, new_run, true) + self.encounter_adjustment(ice)
    }

    /// A faceup installation has an exact rules quote. A possible rez
    /// has only a candidate print and public modifiers on the rig. Apply
    /// the encounter change alone so hosted offsets stay in the base.
    pub(crate) fn encounter_adjustment(&self, ice: &Seen) -> i64 {
        use trace7_rules::{cards::ice::StrengthTarget, observation::Orientation};
        if ice.rezzed && ice.orientation == Some(Orientation::Faceup) {
            return ice.encounter_delta;
        }
        let Some(id) = ice.print() else { return 0 };
        self.rig()
            .filter_map(|source| {
                let effect = source.live_text()?.modify_strength?;
                let value = |encountered| {
                    let amount = effect(StrengthTarget {
                        encountered,
                        card: id.card(),
                        host: ice.hosted.iter().any(|p| p.uid == source.uid),
                        hosted: false,
                        protects_host_server: false,
                        viruses: source.counters.virus.try_into().unwrap_or(i16::MAX),
                    });
                    i64::from(if ice.can_lower_in_encounter() {
                        amount
                    } else {
                        amount.max(0)
                    })
                };
                Some(value(true) - value(false))
            })
            .sum()
    }

    pub(super) fn breaker_strength_for(
        &self,
        tool: &Seen,
        ice: &Seen,
        prior: EarlierBreaks,
    ) -> i64 {
        let current = self
            .view
            .run
            .as_ref()
            .and_then(|r| r.ice.as_ref())
            .is_some_and(|p| p.uid == ice.uid);
        self.starting_strength(tool, prior.new_run, current) + prior.increase
    }
}
