use crate::behavior::{
    Branch, Choice, Context, Damage, Decision, Detail, Label, ModeTerms, Prompt, when,
};
use crate::eligibility::Timing;
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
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
