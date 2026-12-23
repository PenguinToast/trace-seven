use crate::behavior::{Decision, when};
use crate::selection::trade::{Area, Payment, Trade};
use crate::shared::prelude::*;

fn tag_for_access(g: &crate::behavior::Context) -> Decision {
    use crate::behavior::{Branch, Choice, Label, Prompt};
    let purpose = if g.access_at_limit {
        "accessLimit"
    } else {
        "optional"
    };
    Decision::Choose(Choice {
        side: Side::Runner,
        prompt: Prompt::Message(Key("Take 1 tag for an additional access?")),
        yes: Branch::new(Label::Purpose(purpose), |g| {
            g.queue(&[Effect::Tag(1), Effect::Runner(RunnerEffect::ExtraAccess(1))])
        }),
        no: Branch::new(Label::Purpose(purpose), |_| Ok(())),
    })
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "rotary",
        &Definition {
            ai: &[crate::ai::Hint::Optional(crate::ai::Optional::TagForAccess)],
            modifiers: &[Modifier::Memory(1)],
            triggers: &[
                when(Event::HqBreach, tag_for_access),
                when(Event::RdBreach, tag_for_access),
            ],
            abilities: &[
                action(Cost::ClickAndPay(2), &[Effect::TrashSelf], |_| Offer {
                    cost: Some(Number("{0}₡", 2)),
                    cue: Some("trash"),
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Trash this card"))
                })
                .requires(Requirement::Tagged)
                .usable_by(crate::ability::Activator::Corp),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "methuselah",
        &Definition {
            modifiers: &[Modifier::Memory(1), Modifier::RunCredits],
            trade: Some(&Trade {
                accepts: |id| id.card().kind == trace7_catalog::Kind::Hardware,
                payment: Payment::Trash,
                ..Trade::trash(
                    Area::Grip,
                    "Trash a hardware from your grip for 2 hosted credits",
                    &[Effect::Store(2)],
                )
            }),
            reactions: &[Reaction::optional(Event::RunStarted, |g| g.grip_size() > 0)],
            triggers: &[on(
                Event::RunStarted,
                Effect::RunnerPile(crate::selection::RunnerPile::Trade),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "the_tungsten_tailor",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Weak ice credit",
                crate::limits::Usage::FirstWeakBreak,
            )],
            modify_strength: Some(|target| {
                if target.card.kind == trace7_catalog::Kind::Ice {
                    -1
                } else {
                    0
                }
            }),
            triggers: &[on(Event::FirstWeakBreak, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "touchstone",
        &Definition {
            turn_limits: &[crate::limits::TurnLimit::new(
                "Event credit",
                crate::limits::Usage::EventPlayed,
            )],
            modifiers: &[Modifier::RunCredits],
            reactions: &[Reaction::fixed(Event::FirstEventPlayed)],
            triggers: &[when(Event::FirstEventPlayed, |_| {
                Decision::Apply(|g| {
                    g.mark_used()?;
                    g.queue(&[Effect::Load(1)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "borrowed_goods",
        &Definition {
            reactions: &[Reaction::new(Event::Installed, |g| {
                (g.removable_tags() != 0).then_some(OrderHint::NO_TARGETS)
            })],
            modifiers: &[Modifier::Memory(1)],
            triggers: &[when(Event::Installed, |_| {
                Decision::Apply(|g| {
                    if g.context().stats.removable_tags == 0 {
                        g.tag(1)?;
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
];
