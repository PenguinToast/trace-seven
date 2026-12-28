//! Play restrictions belong to the card. Planning can ask which prerequisites
//! matter without inspecting printed conditions or reimplementing their tests.
use crate::{Condition, CorpEffect, Definition, Effect};

impl Definition {
    /// Count only mandatory tag removals in the additional play cost.
    /// A removal in the resolution text can still remove fewer tokens.
    pub fn additional_tag_cost(&self) -> usize {
        self.pay_extra
            .iter()
            .filter_map(|effect| match effect {
                Effect::RemoveTags(n) => Some(usize::from(*n)),
                _ => None,
            })
            .sum()
    }

    /// Grip cards consumed in addition to the played card itself.
    /// Damage in the instructions (or at the end of a run) happens later.
    pub fn additional_grip_cost(&self) -> usize {
        self.pay_extra
            .iter()
            .filter_map(|effect| match effect {
                Effect::DamageCost(_, n)
                | Effect::RunnerPile(crate::selection::RunnerPile::TrashGrip(n)) => {
                    Some(usize::from(*n))
                }
                _ => None,
            })
            .sum()
    }

    /// A score can be repeated after paying an additional cost or after
    /// resolving a full group. A partial group never earns the repeat.
    pub fn forfeits_to_repeat_score(&self) -> Option<usize> {
        let repeat = self
            .play
            .iter()
            .any(|step| matches!(step, Effect::Corp(CorpEffect::RepeatScore { .. })));
        self.pay_extra.iter().chain(self.play).find_map(|step| {
            let Effect::Forfeit(request) = *step else {
                return None;
            };
            let paid = request.count();
            let next = (self.after_forfeit)(crate::forfeit::Outcome { request, paid });
            (repeat || matches!(next, Some(Effect::Corp(CorpEffect::RepeatScore { .. }))))
                .then_some(paid)
        })
    }

    fn restrictions(&self, waive_additional: bool) -> impl Iterator<Item = Condition> {
        let extra = if waive_additional {
            &[][..]
        } else {
            self.pay_requires
        };
        self.requires.iter().chain(extra).copied()
    }

    /// Evaluate in printed order so live menus retain their first failure.
    pub fn first_unmet(
        &self,
        waive_additional: bool,
        mut satisfied: impl FnMut(Condition) -> bool,
    ) -> Option<Condition> {
        self.restrictions(waive_additional).find(|&c| !satisfied(c))
    }

    pub fn has_play_restrictions(&self) -> bool {
        !self.requires.is_empty() || !self.pay_requires.is_empty()
    }

    pub fn required_other_cards_in_grip(&self) -> usize {
        self.restrictions(false)
            .find_map(|c| match c {
                Condition::OtherCardsInGrip(n, _) => Some(usize::from(n)),
                _ => None,
            })
            .unwrap_or(0)
    }

    pub fn requires_first_action(&self) -> bool {
        self.restrictions(false)
            .any(|c| c == Condition::FirstAction)
    }

    pub fn requires_previous_success(&self) -> bool {
        self.restrictions(false)
            .any(|c| c == Condition::SuccessfulLastTurn)
    }

    pub fn requires_previous_run(&self) -> bool {
        self.restrictions(false)
            .any(|c| matches!(c, Condition::RanLastTurn(_)))
    }

    pub fn requires_all_centrals(&self) -> bool {
        self.restrictions(false)
            .any(|c| matches!(c, Condition::AllCentrals | Condition::EachCentral))
    }

    pub fn requires_bad_publicity(&self) -> bool {
        self.restrictions(false)
            .any(|c| c == Condition::BadPublicity)
    }

    pub fn requires_tagged(&self) -> bool {
        self.restrictions(false)
            .any(|c| c == Condition::RunnerTagged)
    }

    pub fn requires_untagged(&self) -> bool {
        self.restrictions(false)
            .any(|c| c == Condition::RunnerUntagged)
    }

    /// Includes additional costs which actually remove a counter.
    pub fn requires_tags(&self) -> bool {
        self.restrictions(false).any(|c| {
            matches!(
                c,
                Condition::RunnerTagged | Condition::MinimumTags(..) | Condition::RemovableTag
            )
        })
    }
}
