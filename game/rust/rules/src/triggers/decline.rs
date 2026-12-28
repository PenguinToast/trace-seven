//! Consent to decline a group of equivalent optional reactions.
use super::CorpInstruction;
use crate::{Action, Effect, Game, Phase, Side::Corp, Uid, runner};
use trace7_cards::reactions::Decline;

impl Game {
    /// For a direct question, count the current source and the interchangeable
    /// copies covered by its offered decline. Ordering choices and repeated
    /// trashes observed by a single card have different scopes.
    pub fn repeated_copies(&self, action: &Action) -> Option<(Uid, usize)> {
        match (self.phase, action) {
            (
                Phase::Choice,
                Action::CorpChoice(crate::corp_extra::orders::Choice::SkipWindow {
                    source,
                    scope: Decline::Copies(_),
                    remaining,
                }),
            ) => Some((*source, 1 + remaining.len())),
            (Phase::Choice, Action::Runner(runner::Choice::SkipEncounterCopies(uid))) => self
                .joint_encounter_copies()
                .filter(|(source, _)| source == uid),
            (
                Phase::Runner,
                Action::Runner(runner::Choice::SkipProtectionCopies { source, .. }),
            ) => {
                let Some(runner::Pending::Protection(offer)) = &self.runner_pending else {
                    return None;
                };
                (offer.source() == *source).then_some((*source, offer.repeated(self)?))
            }
            _ => None,
        }
    }

    /// Check both the order picker and the individual question. An
    /// interruption can leave an unrelated window below the current one.
    pub(crate) fn matching_window(
        &self,
    ) -> Option<(trace7_cards::reactions::Decline, &[CorpInstruction])> {
        let prompt = self.prompt?;
        let (_, remaining) = self.pending_corp_group()?;
        if self.side != Corp
            || prompt.owner != Corp
            || remaining.is_empty()
            || self.group_has_order(remaining.iter().map(|t| t.binding.id))
        {
            return None;
        }
        let ordering = matches!(prompt.effect, Effect::Order(_));
        if !ordering
            && !remaining
                .iter()
                .any(|t| Some(t.binding.id) == prompt.sibling)
        {
            return None;
        }
        let event = if ordering {
            remaining[0].event
        } else {
            prompt.event?
        };
        let source = self.piece(prompt.source)?;
        let rule = crate::definition(source.id)?.decline_window?;
        if !remaining
            .iter()
            .all(|t| t.event == event && self.trigger_available(t.source, event))
            || !self.trigger_available(source.uid, event)
        {
            return None;
        }
        let same = match rule {
            Decline::Copies(on) if on == event && remaining.iter().all(|t| t.target.is_none()) => {
                let sources = (!ordering)
                    .then_some(source.uid)
                    .into_iter()
                    .chain(remaining.iter().map(|t| t.source))
                    .collect::<Vec<_>>();
                self.identical_sources(Corp, None, &sources)
            }
            Decline::Trashes(on) if on == event => {
                (!ordering || remaining.len() > 1)
                    && remaining
                        .iter()
                        .all(|t| t.source == source.uid && t.target.is_some())
            }
            _ => false,
        };
        same.then_some((rule, remaining))
    }

    pub(crate) fn decline_window(&self) -> Option<Action> {
        let prompt = self.prompt?;
        if matches!(prompt.effect, Effect::Order(_)) {
            return None;
        }
        let (scope, pending) = self.matching_window()?;
        let remaining = pending.iter().map(|t| (t.source, t.binding.id)).collect();
        Some(Action::CorpChoice(
            crate::corp_extra::orders::Choice::SkipWindow {
                source: prompt.source,
                scope,
                remaining,
            },
        ))
    }
}
