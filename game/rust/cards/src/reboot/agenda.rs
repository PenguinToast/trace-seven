use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, Scoring, when};
use crate::historical::agenda::{excess, hades_fragment, income};
use crate::orders::{Amount, Search};
use crate::shared::prelude::*;
use crate::trace::{Bid, Trace};

pub(super) const CARDS: crate::Definitions = &[
    (
        "reboot_mindmap_optimization",
        &Definition {
            requirement: Some(|s| -i16::from(s.grip <= 2 && s.core > 0)),
            order_rule: Some(&crate::orders::Rule::TrashFromGrip),
            steal_trash: Some(("Trash a card from the grip", "Trash a card from the grip")),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_project_ares",
        &crate::historical::agenda::ares::<2>(),
    ),
    (
        "reboot_communalink_rollout",
        &Definition {
            modifiers: &[Modifier::MaxRunnerHand(1), Modifier::MaxHandWhileTagged(3)],
            scoring: Some(&Scoring::CORP_EFFECT),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_smear_campaign",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    g.lose_credits(Side::Runner, g.context().stats.grip as i16);
                    g.queue(&[Effect::BadPublicity(1)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_power_grid_reroute",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Trash")),
                    yes: Branch::new(Label::Choice(Key("Hardware")), |g| {
                        g.trash_runner_type(trace7_catalog::Kind::Hardware, &[])
                    }),
                    no: Branch::new(Label::Choice(Key("Virtual resources only")), |g| {
                        g.trash_runner_type(trace7_catalog::Kind::Resource, &["virtual"])
                    }),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_license_acquisition",
        &crate::historical::agenda::license::<2>(),
    ),
    (
        "reboot_helium_3_deposit",
        &crate::historical::agenda::helium::<4>(),
    ),
    (
        "reboot_award_bait",
        &crate::historical::agenda::award_bait::<3>(),
    ),
    (
        "reboot_project_wotan",
        &crate::historical::agenda::wotan::<6>(),
    ),
    (
        "reboot_firmware_updates",
        &crate::historical::agenda::firmware::<5>(),
    ),
    (
        "reboot_utopia_fragment",
        &crate::historical::agenda::utopia::<3>(),
    ),
    (
        "reboot_labyrinthine_servers",
        &crate::historical::agenda::labyrinthine::<5>(),
    ),
    (
        "reboot_ancestral_imager",
        &Definition {
            triggers: &[on(Event::JackedOut, Effect::Damage(Damage::Net, 2))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_astroscript_pilot_program",
        &crate::historical::agenda::astro::<true>(),
    ),
    (
        "reboot_encrypted_portals",
        &crate::historical::agenda::portals::<1, 2>(),
    ),
    (
        "reboot_superior_cyberwalls",
        &crate::historical::agenda::cyberwalls::<2, 1>(),
    ),
    (
        "reboot_sentinel_defense_program",
        &crate::historical::agenda::sentinel::<2>(),
    ),
    (
        "reboot_armed_intimidation",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Side::Runner,
                    prompt: Prompt::Source,
                    yes: Branch::new(Label::Choice(Number("{0} meat damage", 5)), |g| {
                        g.damage(5, Damage::Meat)
                    }),
                    no: Branch::new(Label::Choice(Number("Take {0} tag", 3)), |g| g.tag(3)),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_breaking_news",
        &crate::historical::agenda::breaking_news::<1>(),
    ),
    (
        "reboot_character_assassination",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::TrashResources {
                    count: 2,
                    optional: true,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_the_cleaners",
        &crate::historical::agenda::cleaners::<2>(),
    ),
    (
        "reboot_braintrust",
        &Definition {
            scoring: Some(&Scoring {
                overadvance: Some(1),
                ..Scoring::DEFAULT
            }),
            triggers: &[when(Event::Scored, |_| Decision::Apply(excess::<1>))],
            modifiers: &[Modifier::IceRezDiscountPerAgendaCounter(1)],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_corporate_war",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| {
                    let pool = g.context().stats.corp_credits;
                    g.gain(Side::Corp, if pool >= 5 { 7 } else { -pool })
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_executive_retreat",
        &Definition {
            triggers: &[
                when(Event::Scored, |_| {
                    Decision::Apply(|g| g.add_agenda_counters(Side::Corp, 2))
                }),
                on(Event::Scored, Effect::ShuffleHandBack),
            ],
            abilities: &[action(Cost::ClickAgenda(1), &[Effect::Draw(5)], |_| {
                Offer {
                    badge: Badge::Verb(Number("Draw {0}", 5)),
                    ..Offer::new(Number("Draw {0} cards", 5))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_fly_on_the_wall",
        &Definition {
            triggers: &[on(Event::Scored, Effect::Tag(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_genetic_resequencing",
        &Definition {
            triggers: &[when(Event::Scored, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Agenda counter")),
                    yes: Branch::new(Label::Optional, |g| {
                        g.add_counters_to_agendas(Side::Corp, 1)
                    }),
                    no: Branch::new(Label::Optional, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_geothermal_fracking",
        &Definition {
            ai: &[Hint::EconomyAction {
                mode: None,
                payout: Payout::Fixed(9),
            }],
            reactions: &[Reaction::fixed(Event::Scored)],
            triggers: &[when(Event::Scored, |_| {
                Decision::Apply(|g| g.add_agenda_counters(Side::Corp, 2))
            })],
            abilities: &[action(
                Cost::ClickAgenda(1),
                &[Effect::Gain(9), Effect::BadPublicity(1)],
                |_| Offer {
                    detail: Some(Key("Take 1 bad publicity")),
                    ..Offer::new(Number("Gain {0}₡", 9))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    ("reboot_government_contracts", &income::<2, 5>()),
    ("reboot_hades_fragment", &hades_fragment::<2>()),
    (
        "reboot_market_research",
        &Definition {
            scoring: Some(&Scoring {
                points: |printed, _| printed + 2,
                ..Scoring::COUNTER_BONUS
            }),
            triggers: &[when(Event::Scored, |c| {
                if c.stats.tags > 0 {
                    Decision::Apply(|g| g.add_agenda_counters(Side::Corp, 1))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_napd_contract",
        &Definition {
            requirement: Some(|s| s.bad_pub.into()),
            steal_fee: 3,
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_priority_requisition",
        &Definition {
            triggers: &[on(Event::Scored, Effect::SelectRezIce(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_restructured_datapool",
        &Definition {
            trace: Some(&Trace::new(3, Number("Give {0} tag", 1), &[Effect::Tag(1)])),
            abilities: &[action(
                Cost::Click(1),
                &[Effect::Trace(Bid::ABILITY)],
                |_| Offer {
                    detail: Some(Number("Give {0} tag", 1)),
                    ..Offer::new(Number("Trace {0}", 3))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_the_future_is_now",
        &Definition {
            triggers: &[on(
                Event::Scored,
                Effect::Corp(CorpEffect::ToHq(Search::Many {
                    reveal: false,
                    count: 2,
                    optional: true,
                })),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_tgtbt",
        &Definition {
            modifiers: &[Modifier::RevealFromRd],
            triggers: &[on(Event::Accessed, Effect::Tag(2))],
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_veterans_program",
        &Definition {
            triggers: &[on(Event::Scored, order(Orders::ChooseAmount))],
            amount: Some(&Amount::remove_publicity::<3>(|b| {
                Some(Number("Remove {0} bad publicity?", b.bad_pub.min(3).into()))
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "reboot_vulcan_coverup",
        &Definition {
            triggers: &[
                on(Event::Scored, Effect::Damage(Damage::Meat, 3)),
                on(Event::Stolen, Effect::BadPublicity(1)),
            ],
            ..Definition::EMPTY
        },
    ),
];
