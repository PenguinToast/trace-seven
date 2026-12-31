//! Decisions are owned by their payloads. Funding and prevention can
//! temporarily borrow a caller's turn. A recovered position must identify
//! that same caller without consulting the menu or the journal.
use crate::{
    Effect, Game, Phase, Result, Side,
    effects::{Prompt, Task},
    run,
};
use trace7_cards::{CorpEffect, Orders};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) enum Answer {
    Funding,
    Prevention,
    Prompt,
    Runner,
    Replacement,
    Raid,
    Entry,
    Break,
}

impl Answer {
    /// Allocation changes the payer but keeps the phase of the caller.
    pub(crate) fn phase(self) -> Option<Phase> {
        Some(match self {
            Self::Funding => return None,
            Self::Prevention | Self::Prompt => Phase::Choice,
            Self::Runner => Phase::Runner,
            Self::Replacement => Phase::Replace,
            Self::Raid => Phase::RaidPayout,
            Self::Entry | Self::Break => Phase::Run,
        })
    }
}

impl Prompt {
    /// Here the reservation supplies this choice's price. It cannot also
    /// offer replacements to the same player.
    fn reserved_discount(&self) -> Option<(i16, i16)> {
        match self.effect {
            Effect::Corp(CorpEffect::Orders(Orders::DivideDiscount { total, full })) => {
                Some((total, full))
            }
            _ => None,
        }
    }
}

impl Game {
    /// A damage window cannot open on top of another active damage
    /// picker. Its saved Choice therefore points to the single occupied
    /// prompt slot. Keep the slot reserved through payment observers and
    /// the hit itself. A hit below a nested caller has no such authority.
    fn prompt_waits_for_hit(&self) -> bool {
        self.current_instructions().any(
            |(_, task)| matches!(task, Task::Prevent(hit) if hit.return_to().0 == Phase::Choice),
        )
    }

    /// Innermost first. A fully assigned debit is being consumed and has
    /// stopped asking. A pending entry can still have a trace above it in
    /// older positions. Only an exposed break continuation asks for rows.
    fn answers(&self) -> impl Iterator<Item = Answer> {
        let replacement = self.replacement.is_some()
            && self
                .prompt
                .as_ref()
                .and_then(Prompt::reserved_discount)
                .is_none();
        [
            self.funding
                .as_ref()
                .is_some_and(|p| p.awaiting_allocation())
                .then_some(Answer::Funding),
            self.prevention.as_ref().map(|_| Answer::Prevention),
            (self.prompt.is_some() && !self.prompt_waits_for_hit()).then_some(Answer::Prompt),
            self.runner_pending.as_ref().map(|_| Answer::Runner),
            replacement.then_some(Answer::Replacement),
            (self.phase == Phase::RaidPayout).then_some(Answer::Raid),
            self.run.as_ref().and_then(|run| {
                if run.entry_question().is_some() {
                    return Some(Answer::Entry);
                }
                (self.phase == Phase::Run
                    && run.phase == run::Window::Break
                    && matches!(self.queue.last(), Some(Task::ResumeBreak(_))))
                .then_some(Answer::Break)
            }),
        ]
        .into_iter()
        .flatten()
    }

    pub(crate) fn answer_owner(&self) -> Option<Answer> {
        if self.is_finished() {
            return None;
        }
        self.answers().next()
    }

    /// An instruction owns a player decision ahead of further settlement.
    /// Ordinary priority and traversal windows do not need a suspended answer.
    pub fn waiting_for_answer(&self) -> bool {
        self.answer_owner().is_some()
    }

    pub(crate) fn ordinary_prompt(&self) -> Option<&Prompt> {
        self.prompt
            .as_ref()
            .filter(|_| self.answer_owner() == Some(Answer::Prompt))
    }

    pub(crate) fn answer_overlay(&self) -> bool {
        matches!(
            self.answer_owner(),
            Some(Answer::Funding | Answer::Prevention)
        )
    }

    /// At a decision boundary each occupied slot must be reachable from
    /// its child. Do not require an already-consumed choice to still exist
    /// while its installation, event or bid is waiting for funding.
    pub(crate) fn validate_answers(&self) -> Result<()> {
        if self.is_finished() {
            return Ok(());
        }
        let mut answers = self.answers().peekable();
        if answers.peek().is_none()
            && matches!(self.phase, Phase::Choice | Phase::Runner | Phase::Replace)
        {
            return Err("Missing decision");
        }
        let (mut phase, mut side) = (self.phase, self.side);
        for answer in answers {
            if answer.phase().is_some_and(|expected| phase != expected) {
                return Err("Conflicting decisions");
            }
            match answer {
                // The payment validates the payer, original allocation and
                // committed action with its own funding question removed.
                Answer::Funding => {}
                Answer::Prevention => {
                    let prevention = self.prevention.as_ref().unwrap();
                    if side != prevention.respondent() {
                        return Err("Invalid prevention respondent");
                    }
                    (phase, side) = prevention.return_to();
                }
                Answer::Prompt => {
                    let prompt = self.prompt.as_ref().unwrap();
                    if let Effect::Corp(CorpEffect::DerezScheduledIce(count)) = prompt.effect {
                        self.validate_derez(side, count)?;
                    }
                    if let Some((total, full)) = prompt.reserved_discount()
                        && (side != Side::Corp
                            || prompt.owner != Side::Corp
                            || self
                                .replacement
                                .as_ref()
                                .is_none_or(|p| p.uid != prompt.source)
                            || self.install_discount(total, full).is_none())
                    {
                        return Err("Invalid reserved discount");
                    }
                    (phase, side) = prompt.return_to();
                }
                Answer::Runner => {
                    if side != self.runner_pending.as_ref().unwrap().respondent() {
                        return Err("Invalid Runner decision respondent");
                    }
                    if let Some(parent) = self.runner_state.return_to() {
                        (phase, side) = parent;
                    }
                }
                Answer::Replacement if side != Side::Corp => {
                    return Err("Invalid replacement respondent");
                }
                Answer::Raid if self.heist.as_ref().is_none_or(|raid| !raid.secured_audit()) => {
                    return Err("Missing Audit payout");
                }
                Answer::Raid | Answer::Entry | Answer::Break if side != Side::Runner => {
                    return Err("Invalid decision respondent");
                }
                Answer::Replacement | Answer::Raid | Answer::Entry | Answer::Break => {}
            }
        }
        Ok(())
    }
}
