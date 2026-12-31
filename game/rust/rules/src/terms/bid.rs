//! What a player commits when answering a bid prompt. A wager seals an
//! amount until the opponent guesses. The guess itself is never a bid.
use crate::{Action, Effect, Game, Uid, resolution::Answer, runner::Choice};
use trace7_cards::selection::RunInstruction;

trace7_cards::named_terms! { Contest {
    Psi => "psi",
    Trace => "trace",
    Parity => "parity",
    Exact => "exact",
} }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bid {
    pub contest: Contest,
    pub source: Uid,
    pub credits: i16,
}

impl Game {
    /// Match the action to its owning prompt. The two forms of wager have
    /// different legal ranges and retain their original signed actions.
    pub fn bid(&self, action: &Action) -> Option<Bid> {
        let prompt = self.prompt?;
        let (contest, credits) = match (prompt.effect, action) {
            (Effect::Psi(_), Action::Bid(n)) => (Contest::Psi, *n),
            (Effect::Trace(_), Action::Bid(n)) => (Contest::Trace, *n),
            (Effect::Wager(None), Action::Bid(n)) => (Contest::Parity, *n),
            (
                Effect::RunInstruction(RunInstruction::SecretBid),
                Action::Runner(Choice::Amount(n)),
            ) => (Contest::Exact, *n),
            _ => return None,
        };
        (self.answer_owner() == Some(Answer::Prompt)).then_some(Bid {
            contest,
            source: prompt.source,
            credits,
        })
    }
}
