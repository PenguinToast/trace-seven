use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, when};
use crate::shared::prelude::*;

use crate::orders::{Benefit, Install, Rule};

pub(crate) const CARDS: crate::Definitions = &[
    (
        "eminent_domain",
        &Definition {
            order_rule: Some(&Rule::InstallOrExpend {
                install: Install {
                    prompt: "Install and rez for free",
                    price: crate::orders::InstallPrice::Free,
                    after: Some(|_| Some(Benefit::RezFree)),
                    ..Install::DEFAULT
                },
                expend: Install {
                    prompt: "Install and rez with 5 credits off",
                    price: crate::orders::InstallPrice::Split(5),
                    optional: false,
                    ..Install::DEFAULT
                },
            }),
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Search R&D to install and rez a card?")),
                    yes: Branch::new(Label::Answer, |g| {
                        g.queue(&[order(Orders::InstallFrom(Origin::Deck))])
                    }),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            abilities: &[action(
                Cost::Expend {
                    clicks: 1,
                    credits: 1,
                },
                &[order(Orders::InstallFrom(Origin::Hand))],
                |_| Offer {
                    badge: Badge::Hidden,
                    cue: Some("install"),
                    ..Offer::new(Key(
                        "Install and rez 1 card from HQ, paying a total of 5₡ less",
                    ))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "slash_and_burn_agriculture",
        &Definition {
            abilities: &[action(
                Cost::Expend {
                    clicks: 1,
                    credits: 1,
                },
                &[order(Orders::PlaceOn {
                    count: 2,
                    target: crate::orders::Placement::Advanceable,
                })],
                |_| Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Key(
                        "Place 2 advancement counters on 1 installed card that you can advance",
                    ))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "kingmaking",
        &Definition {
            amount: Some(&crate::orders::Amount {
                play_cost: false,
                confirm_zero: false,
                numeric: false,
                prompt: |_| Some(Key("How many cards?")),
                purpose: "draw",
                limit: |_| 3,
                preferred: |_, _| 0,
                quote: |_, n| crate::orders::Quote {
                    label: Some(Key(["0", "1", "2", "3"][n as usize])),
                    pay: None,
                    remove_tags: 0,
                    then: smallvec::smallvec![
                        Effect::Draw(n as u8),
                        order(Orders::AddAgenda(crate::orders::AgendaSource::Hand {
                            max_points: 1
                        }))
                    ],
                },
            }),
            triggers: &[on(Event::Scored, order(Orders::ChooseAmount))],
            ..Definition::EMPTY
        },
    ),
    (
        "oracle_thinktank",
        &Definition {
            scoring: Some(&crate::behavior::Scoring {
                score_effect: Some(Side::Runner),
                ability_area: Some(Side::Runner),
                ..crate::behavior::Scoring::DEFAULT
            }),
            triggers: &[
                on(Event::Stolen, Effect::Tag(1)),
                when(Event::Activated, |_| {
                    Decision::Apply(|g| g.shuffle_from_score())
                }),
            ],
            abilities: &[action(
                Cost::ClickRemoveTag,
                &[Effect::Resolve(Event::Activated)],
                |_| Offer {
                    badge: Badge::Verb(Key("Recover")),
                    cue: Some("return"),
                    ..Offer::new(Key("Shuffle this agenda into R&D"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "fujii_asset_retrieval",
        &Definition {
            triggers: &[
                on(
                    Event::Scored,
                    Effect::Damage(crate::behavior::Damage::Net, 2),
                ),
                on(
                    Event::Stolen,
                    Effect::Damage(crate::behavior::Damage::Net, 2),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "salvo_testing",
        &Definition {
            scoring: Some(&crate::behavior::Scoring::CORP_EFFECT),
            triggers: &[when(Event::AgendaScored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Do 1 core damage?")),
                    yes: Branch::new(Label::Answer, |game| game.damage(1, Damage::Core)),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "stoke_the_embers",
        &Definition {
            triggers: &[
                on(Event::Scored, order(Orders::Place(1))),
                on(Event::Scored, Effect::Gain(3)),
                when(Event::InstalledOutsideHq, |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Source("Reveal {0}?")),
                        yes: Branch::new(Label::Answer, |game| {
                            game.reveal_source()?;
                            game.queue(&[order(Orders::Place(1)), Effect::Gain(2)])
                        }),
                        no: Branch::new(Label::Answer, |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
];
