use crate::behavior::{Damage, Decision, when};
use crate::shared::prelude::*;

const TAGGED_HIT: u8 = 4;

const fn optional_ice_rez(event: Event) -> Reaction {
    Reaction::optional(event, |g| g.has_unrezzed_ice())
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "above_the_law",
        &Definition {
            reactions: &[Reaction::optional(Event::Scored, |g| g.has_resource())],
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::OptionalTrashResource),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "longevity_serum",
        &Definition {
            triggers: &[
                on(Event::Scored, Effect::Corp(CorpEffect::DiscardAny)),
                on(Event::Scored, Effect::Corp(CorpEffect::Recycle(3))),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "luminal_transubstantiation",
        &Definition {
            reactions: &[Reaction::fixed(Event::Scored)],
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|game| {
                    game.gain_clicks(Side::Corp, 3)?;
                    game.prevent_scoring_this_turn();
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "offworld_office",
        &Definition {
            reactions: &[Reaction::score_credits::<7>()],
            triggers: &[on(Event::Scored, Effect::Gain(7))],
            ..Definition::EMPTY
        },
    ),
    (
        "orbital_superiority",
        &Definition {
            ai: &[Hint::ScoreDamageIfTagged(TAGGED_HIT)],
            triggers: &[when(Event::Scored, |g| {
                if g.stats.tags > 0 {
                    Decision::Apply(|game| game.damage(TAGGED_HIT.into(), Damage::Meat))
                } else {
                    Decision::Apply(|game| game.tag(1))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "send_a_message",
        &Definition {
            reactions: &[
                optional_ice_rez(Event::Scored),
                optional_ice_rez(Event::Stolen),
            ],
            triggers: &[
                on(Event::Scored, Effect::OptionalRezIce),
                on(Event::Stolen, Effect::OptionalRezIce),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "superconducting_hub",
        &Definition {
            scoring: Some(&crate::behavior::Scoring::CORP_EFFECT),
            triggers: &[on(Event::Scored, Effect::OptionalDraw(2))],
            modifiers: &[Modifier::MaxHand(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "tomorrows_headline",
        &Definition {
            triggers: &[
                on(Event::Scored, Effect::Tag(1)),
                on(Event::Stolen, Effect::Tag(1)),
            ],
            ..Definition::EMPTY
        },
    ),
];
