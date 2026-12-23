use crate::ability::Text;
use crate::behavior::{
    Branch, Choice, Context, Damage, Decision, Detail, Label, ModeTerms, Prompt, when,
};
use crate::campaigns::{income, public_question};
use crate::eligibility::Timing;
use crate::limits::{TurnLimit, Usage};
use crate::reactions::Quote;
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "hostile_architecture",
        &Definition {
            turn_limits: &[TurnLimit::new(
                "Meat damage",
                Usage::InstalledCorpCardTrashedByRunner,
            )],
            timing: Timing {
                smart_rez: Some(|w| {
                    w.name == "approach-server" && w.runner.can_trash_first_corp_card()
                }),
                ..Timing::DEFAULT
            },
            triggers: &[on(
                Event::FirstInstalledCorpTrash,
                Effect::Damage(Damage::Meat, 2),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "bladderwort",
        &Definition {
            timing: Timing {
                threatens_start: Some(|w| w.corp_credits < 4),
                ..Timing::DEFAULT
            },
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    let damages = g.context().stats.corp_credits < 4;
                    g.gain(Side::Corp, 1)?;
                    if damages {
                        g.damage(1, Damage::Net)?;
                    }
                    Ok(())
                })
            })],
            reactions: &[Reaction::new(Event::TurnStarted, |g| {
                (g.corp_credits() >= 4).then_some(OrderHint::FIXED)
            })
            .quoted(|g| {
                let short = 4 - g.corp_credits();
                let note = if short > 0 {
                    Text::Nested(
                        "Gain 1₡. {0}",
                        "1 net damage if resolved now. Gaining {0}₡ first stops the damage.",
                        Some(short.into()),
                    )
                } else {
                    Text::Nested("Gain 1₡. {0}", "No damage above 4₡.", None)
                };
                Quote {
                    parts: smallvec::smallvec![note],
                    income: (short <= 0).then_some(1),
                    review: None,
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reaper_function",
        &Definition {
            timing: Timing {
                threatens_start: Some(|_| true),
                ..Timing::DEFAULT
            },
            triggers: &[when(Event::TurnStarted, |_| {
                public_question(Number("Trash to do {0} net damage?", 2), |g| {
                    g.queue(&[Effect::TrashSelf, Effect::Damage(Damage::Net, 2)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "refuge_campaign",
        &Definition {
            ai: &[Hint::DeferredIncome],
            triggers: &[on(Event::TurnStarted, Effect::Gain(2))],
            reactions: &[Reaction::fixed(Event::TurnStarted).quoted(|_| income(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "ubiquitous_vig",
        &Definition {
            timing: crate::eligibility::Timing {
                uses_advancement_at_start: true,
                ..crate::eligibility::Timing::DEFAULT
            },
            advanceable: true,
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    let count =
                        i16::try_from(g.context().advancement).map_err(|_| "Advancement limit")?;
                    g.gain(Side::Corp, count)
                })
            })],
            reactions: &[Reaction::fixed(Event::TurnStarted).quoted(|g| income(g.advancement()))],
            ..Definition::EMPTY
        },
    ),
    (
        "chekist_scion",
        &Definition {
            advanceable: true,
            triggers: &[when(Event::AccessedInstalled, |_| {
                Decision::Apply(|game| {
                    let count =
                        u8::try_from(game.context().advancement + 1).map_err(|_| "Tag limit")?;
                    game.tag(count)
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "drago_ivanov",
        &Definition {
            advanceable: true,
            timing: Timing {
                smart_stop: Some(|_| false),
                ..Timing::DEFAULT
            },
            abilities: &[action(Cost::Advancement(2), &[Effect::Tag(1)], |_| Offer {
                badge: Badge::Verb(Key("Tag")),
                cue: Some("tag"),
                ..Offer::new(Number("Give {0} tag", 1))
            })
            .requires(Requirement::OwnTurn)],
            ..Definition::EMPTY
        },
    ),
    (
        "nightmare_archive",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[when(Event::Accessed, nightmare_archive)],
            ..Definition::EMPTY
        },
    ),
];

fn nightmare_archive(_: &Context) -> Decision {
    Decision::Choose(Choice {
        side: Side::Runner,
        prompt: Prompt::Source,
        yes: Branch::new(
            Label::Mode {
                id: "score",
                label: Key("Add to score area · −1 point"),
                terms: Some(&ModeTerms {
                    effect: Key("Add to your score area"),
                    detail: Detail::Count("{n} agenda point", -1),
                    credit_gain: false,
                    damage: None,
                }),
            },
            |game| game.add_to_score(Side::Runner, -1),
        ),
        no: Branch::new(
            Label::Mode {
                id: "damage",
                label: Key("Suffer 1 core damage"),
                terms: Some(&ModeTerms {
                    effect: Key("Suffer 1 core damage"),
                    detail: Detail::Text(Key("Remove from game")),
                    credit_gain: false,
                    damage: Some((Damage::Core, 1)),
                }),
            },
            |game| {
                game.remove_from_game()?;
                game.damage(1, Damage::Core)
            },
        ),
    })
}
