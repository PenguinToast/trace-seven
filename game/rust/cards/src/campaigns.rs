//! Shared public offers and quotes for Corp turn-start effects.
use crate::ability::Text;
use crate::behavior::{Branch, Choice, Decision, Handler, Label, Prompt};
use crate::reactions::Quote;
use trace7_catalog::Side;

pub(crate) fn public_question(text: Text, yes: Handler) -> Decision {
    Decision::Choose(Choice {
        side: Side::Corp,
        prompt: Prompt::Message(text),
        yes: Branch::new(Label::Preview("Yes"), yes),
        no: Branch::new(Label::Preview("No"), |_| Ok(())),
    })
}

pub(crate) fn income(amount: i16) -> Quote {
    Quote {
        parts: smallvec::smallvec![Text::Number("Gain {0}₡.", amount.into())],
        income: (amount > 0).then_some(amount),
        review: None,
    }
}
