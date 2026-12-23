use crate::behavior::{
    Branch, Choice, Context, Damage, Decision, Label, Prompt, paid_trigger, when,
};
use crate::eligibility::Timing;
use crate::limits::{TurnLimit, Usage};
use crate::orders::modes::ModeId;
use crate::orders::modes::{Benefit, Count, Menu, Progress};
use crate::shared::prelude::*;

pub(crate) const CARDS: crate::Definitions = &[
    (
        "prana_condenser",
        &Definition {
            timing: Timing {
                encounter_rez: Some(crate::eligibility::EncounterRez::Remote(|ice| {
                    ice.rezzed && ice.runner.faces_net_damage()
                })),
                before_encounter: true,
                ..Timing::DEFAULT
            },
            triggers: &[on(
                Event::BeforeNetDamage,
                selection(Selection::PreventNetForCredits(3)),
            )],
            abilities: &[crate::ability::cash_out(
                Cost::ClickAndTrash(2),
                |p| Effect::Damage(Damage::Net, p.power.max(0) as u16),
                |p| Offer {
                    cost: Some(Key("Trash this card")),
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(Number("Deal {0} net damage", p.power.into()))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "vaporframe_fabricator",
        &Definition {
            turn_limits: &[TurnLimit::new("Free install", Usage::Source)],
            abilities: &[action(
                Cost::Click(1),
                &[order(Orders::InstallFrom(Origin::Hand))],
                |_| Offer {
                    badge: Badge::Verb(Key("Install")),
                    ..Offer::new(Key("Install from HQ ignoring costs"))
                },
            )
            .once()],
            triggers: &[crate::on_site(Event::TrashedRezzedByRunner, |site| {
                order(Orders::InstallFrom(Origin::HandExceptRoot(site)))
            })],
            order_rule: Some(&crate::orders::Rule::InstallOrExpend {
                install: crate::orders::Install {
                    optional: false,
                    quote: true,
                    price: crate::orders::InstallPrice::Free,
                    ..crate::orders::Install::DEFAULT
                },
                expend: crate::orders::Install {
                    prompt: "Install from HQ ignoring costs?",
                    destination: Some("Choose a server"),
                    quote: true,
                    price: crate::orders::InstallPrice::Free,
                    ..crate::orders::Install::DEFAULT
                },
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "storgotic_resonator",
        &Definition {
            turn_limits: &[TurnLimit::new("Power gain", Usage::FactionTrash)],
            triggers: &[on(
                Event::FirstFactionTrash,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[action(
                Cost::ClickPower(1),
                &[Effect::Damage(Damage::Net, 1)],
                |_| Offer {
                    badge: Badge::Verb(Key("Net damage")),
                    ..Offer::new(Number("Deal {0} net damage", 1))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "wall_to_wall",
        &Definition {
            ai: &[crate::ai::Hint::TrashPriority],
            order_rule: Some(&crate::orders::Rule::Modes(Menu {
                public_trigger: Some(Event::TurnStarted),
                count: Count::MoreIfOnlyAsset {
                    maximum: 3,
                    one: "Another asset is rezzed. Choose one effect.",
                    many: "Choose up to 3 different effects",
                },
                rows: &[
                    (ModeId::Draw, Benefit::Draw(1)),
                    (ModeId::Gain, Benefit::Credits(1)),
                    (
                        ModeId::Advance,
                        Benefit::AdvanceIce("Place 1 advancement on ice"),
                    ),
                    (ModeId::Return, Benefit::ReturnSource),
                ],
                install: None,
            })),
            triggers: &[crate::Trigger::question(
                Event::TurnStarted,
                CorpEffect::Orders(Orders::Modes(Progress::First)),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "daily_quest",
        &Definition {
            ai: &[Hint::ActionPhaseRez],
            rez_restriction: Some(|s| {
                (!s.corp_action_phase).then_some("Only during your action phase.")
            }),
            triggers: &[
                on(Event::TurnStarted, Effect::Gain(3)),
                when(Event::SuccessfulRun, |_| {
                    Decision::Apply(|g| g.gain(Side::Runner, 2))
                }),
            ],
            reactions: &[
                Reaction::fixed(Event::TurnStarted)
                    .only_if(|g| !g.successful_here_last_turn())
                    .quoted(|_| crate::campaigns::income(3)),
                Reaction::fixed(Event::SuccessfulRun),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "public_health_portal",
        &Definition {
            ai: &[Hint::DeferredIncome],
            triggers: &[
                on(Event::TurnStarted, Effect::RevealRdTop),
                on(Event::TurnStarted, Effect::Gain(2)),
            ],
            reactions: &[Reaction::new(Event::TurnStarted, |_| {
                Some(OrderHint {
                    group: Some(crate::reactions::Group::RevealRd),
                    corp_draws: 0,
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "roughneck_repair_squad",
        &Definition {
            abilities: &[action(
                Cost::Click(3),
                &[Effect::Gain(6), Effect::Resolve(Event::Activated)],
                |c| Offer {
                    detail: (c.bad_pub > 0)
                        .then_some(Number("You may remove {0} bad publicity.", 1)),
                    ..Offer::gain(6)
                },
            )],
            triggers: &[when(Event::Activated, |c| {
                if c.stats.bad_pub == 0 {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Number("Remove {0} bad publicity?", 1)),
                    yes: Branch::new(Label::Answer, |g| g.queue(&[Effect::RemoveBadPublicity(1)])),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "tiered_subscription",
        &Definition {
            turn_limits: &[TurnLimit::new("First run credit", Usage::RunStarted)],
            timing: Timing {
                smart_rez: Some(|w| w.active == Side::Corp && w.name == "end-window"),
                ..Timing::DEFAULT
            },
            triggers: &[on(Event::FirstRunStarted, Effect::Gain(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "bass_ch1r180g4",
        &Definition {
            abilities: &[action(
                Cost::ClickAndTrash(1),
                &[Effect::GainClicks(2)],
                |_| Offer {
                    badge: Badge::Verb(Key("Trash")),
                    ..Offer::new(crate::ability::Text::Nested(
                        "Gain {0}",
                        "{0}[click]",
                        Some(2),
                    ))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "calvin_b4l3y",
        &Definition {
            turn_limits: &[TurnLimit::new("Draw 2", Usage::Source)],
            abilities: &[click(&[Effect::Draw(2)], |_| Offer {
                badge: Badge::Verb(Number("Draw {0}", 2)),
                cue: Some("draw"),
                ..Offer::new(Number("Draw {0} cards", 2))
            })
            .once()],
            triggers: &[when(Event::TrashedRezzedByRunner, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Number("Draw {0} cards?", 2)),
                    yes: Branch::new(Label::Answer, |g| g.queue(&[Effect::Draw(2)])),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "cerebral_overwriter",
        &Definition {
            ai: &[crate::ai::Hint::AccessDamage {
                cost: 3,
                base: 0,
                per_advance: 1,
                installed_only: true,
            }],
            advanceable: true,
            timing: Timing::ADVANCED_AMBUSH,
            triggers: &[when(Event::AccessedInstalled, overwriter)],
            ..Definition::EMPTY
        },
    ),
    (
        "csr_campaign",
        &Definition {
            ai: &[crate::ai::Hint::OptionalStartDraw(1)],
            triggers: &[crate::Trigger::preview(
                Event::TurnStarted,
                crate::TurnQuestion::Draw(1),
                |_| {
                    crate::campaigns::public_question(Key("Draw a card?"), |g| {
                        g.queue(&[Effect::Draw(1)])
                    })
                },
            )],
            reactions: &[crate::campaigns::optional_draw_order(Event::TurnStarted)],
            ..Definition::EMPTY
        },
    ),
    (
        "nanoetching_matrix",
        &Definition {
            turn_limits: &[TurnLimit::new("Gain 2 credits", Usage::Source)],
            abilities: &[click(&[Effect::Gain(2)], |_| Offer::gain(2)).once()],
            triggers: &[when(Event::TrashedRezzedByRunner, |_| {
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Gain 2 credits?")),
                    yes: Branch::new(Label::Answer, |g| g.gain(Side::Corp, 2)),
                    no: Branch::new(Label::Answer, |_| Ok(())),
                })
            })],
            ..Definition::EMPTY
        },
    ),
];

fn overwriter(_: &Context) -> Decision {
    paid_trigger(Side::Corp, 3, |game| {
        game.damage(game.context().advancement, Damage::Core)
    })
}
