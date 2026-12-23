//! Shared public offers and quotes for Corp turn-start effects.
use crate::ability::Text;
use crate::behavior::{Branch, Choice, Decision, Handler, Label, Prompt};
use crate::reactions::Quote;
use crate::{CorpEffect, Definition, Effect, Event, behavior::when, on};
use trace7_catalog::Side;

pub(crate) const fn remove_publicity_campaign<const CREDITS: i16>() -> Definition {
    Definition {
        triggers: const {
            &[
                on(Event::Rezzed, Effect::Corp(CorpEffect::LoadPower(3))),
                on(Event::TurnStarted, Effect::Countdown),
                on(Event::Emptied, Effect::TrashSelf),
                when(Event::Emptied, |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Text::Key("Choose one effect")),
                        yes: Branch::new(
                            Label::Choice(Text::Number("Gain {0}₡", CREDITS.into())),
                            |g| g.gain(Side::Corp, CREDITS),
                        ),
                        no: Branch::new(
                            Label::Choice(Text::Number("Remove {0} bad publicity", 1)),
                            |g| g.queue(&[Effect::RemoveBadPublicity(1)]),
                        ),
                    })
                }),
            ]
        },
        ..Definition::EMPTY
    }
}

pub(crate) fn public_question(text: Text, yes: Handler) -> Decision {
    Decision::Choose(Choice {
        side: Side::Corp,
        prompt: Prompt::Message(text),
        yes: Branch::new(Label::Answer, yes),
        no: Branch::new(Label::Answer, |_| Ok(())),
    })
}

/// A single optional draw, whether offered while passing start priority
/// or after a tag event. Only the turn-start offer may be queued.
pub(crate) const fn may_draw(event: Event) -> crate::Trigger {
    const COUNT: u8 = 1;
    fn offer(_: &crate::behavior::Context) -> Decision {
        Decision::Choose(Choice {
            side: Side::Corp,
            prompt: Prompt::Message(Text::Key("Draw a card?")),
            yes: Branch::new(Label::PublicPurpose("draw"), |g| {
                g.queue(&[Effect::Draw(COUNT)])
            }),
            no: Branch::new(Label::PublicPurpose("draw"), |_| Ok(())),
        })
    }
    match event {
        Event::TurnStarted => {
            crate::Trigger::preview(event, crate::TurnQuestion::Draw(COUNT), offer)
        }
        _ => when(event, offer),
    }
}

pub(crate) fn income(amount: i16) -> Quote {
    Quote {
        parts: smallvec::smallvec![Text::Number("Gain {0}₡.", amount.into())],
        income: (amount > 0).then_some(amount),
        review: None,
    }
}

pub(crate) const fn optional_draw_order(event: Event) -> crate::reactions::Reaction {
    use crate::reactions::{Group, Hint, Reaction};
    Reaction::new(event, |g| {
        Hint::draw(g, Side::Corp, 0)?;
        Some(Hint {
            group: Some(Group::OptionalCorpDraw),
            corp_draws: 0,
        })
    })
    .quoted(|_| Quote::text("You may draw 1 card."))
}
