use crate::behavior::{Branch, Choice, Damage, Decision, Label as Answer, Price, Prompt, when};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

fn search_and_rez(_: &crate::behavior::Context) -> Decision {
    Decision::Choose(Choice {
        side: Side::Corp,
        prompt: Prompt::Message(Key("Search R&D for ice to install and rez?")),
        yes: Branch::new(Answer::Answer, |g| {
            g.queue(&[order(Orders::InstallFrom(Origin::Deck))])
        }),
        no: Branch::new(Answer::Answer, |_| Ok(())),
    })
}

const PRICE: i16 = 4;
const ACCESS_PRICE: i16 = 2;
const ACCESS_DAMAGE: u8 = 2;
fn counters(installed_in_hq: bool) -> i16 {
    if installed_in_hq { 2 } else { 3 }
}

const MOVE_AT_END: crate::Trigger = crate::Trigger::question(
    Event::TurnEnded,
    CorpEffect::Orders(Orders::Move { optional: true }),
);
fn before_turn_end(w: &crate::eligibility::Window<'_>) -> bool {
    w.name == "end-window" && w.active == Side::Corp
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "tucana",
        &Definition {
            modifiers: &[Modifier::RemoteOnly],
            persistent_events: &[Event::ScoredFromServer, Event::StolenFromServer],
            order_rule: Some(&crate::orders::Rule::Install(crate::orders::Install {
                prompt: "Choose ice",
                filter: crate::orders::Filter::Ice,
                price: crate::orders::InstallPrice::Split(3),
                focus: false,
                purpose: false,
                ..crate::orders::Install::DEFAULT
            })),
            triggers: &[
                when(Event::ScoredFromServer, search_and_rez),
                when(Event::StolenFromServer, search_and_rez),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "brasilia_government_grid",
        &Definition {
            turn_limits: &[TurnLimit::new("Ice boost", Usage::Source)],
            reactions: &[
                Reaction::when(Event::IceRezzed, |f| f.in_attacked_root() && !f.used())
                    .available_if(|f| f.rezzed_ice_count() > 1),
            ],
            triggers: &[crate::on_subject(Event::IceRezzed, |ice| {
                selection(Selection::DerezToBoost { ice, amount: 3 })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "adrian_seis",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_rez: Some(before_turn_end),
                ..crate::eligibility::Timing::DEFAULT
            },
            psi: Some(&crate::psi::Psi::new(
                crate::psi::Stakes::AccessOnlySource,
                crate::ability::Text::Wrapped(
                    "Skip {0}",
                    &crate::ability::Text::Alias("Adrian Seis"),
                ),
                crate::ability::Text::Wrapped(
                    "Access only {0}",
                    &crate::ability::Text::Alias("Adrian Seis"),
                ),
                &[Effect::SkipAccessSource],
                &[Effect::AccessOnlySource],
            )),
            reactions: &[Reaction::move_root(Event::TurnEnded)],
            triggers: &[MOVE_AT_END, on(Event::SuccessfulRun, Effect::Psi(None))],
            ..Definition::EMPTY
        },
    ),
    (
        "angelique_garza_correa",
        &Definition {
            ai: &[crate::ai::Hint::RezzedAccessDamage {
                amount: ACCESS_DAMAGE,
                credits: ACCESS_PRICE,
            }],
            abilities: &[action(
                Cost::Expend {
                    clicks: 1,
                    credits: 1,
                },
                &[Effect::Damage(Damage::Meat, 1)],
                |_| Offer {
                    label: Label::Custom(Key("Expend for 1 meat damage")),
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Do 1 meat damage"))
                },
            )
            .requires(Requirement::Threat(3))],
            triggers: &[when(Event::AccessedInstalled, |ctx| {
                if !ctx.rezzed || ctx.stats.corp_credits < ACCESS_PRICE {
                    return Decision::Done;
                }
                Decision::Choose(Choice {
                    side: Side::Corp,
                    prompt: Prompt::Message(Key("Pay 2₡ to do 2 meat damage?")),
                    yes: Branch::new(
                        Answer::PurposeChoice("optional", Number("Pay {0}₡", 2)),
                        |g| g.damage(usize::from(ACCESS_DAMAGE), Damage::Meat),
                    )
                    .paying(Price::credits(ACCESS_PRICE)),
                    no: Branch::new(
                        Answer::PurposeChoice("optional", Key("Skip damage")),
                        |_| Ok(()),
                    ),
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "daniela_jorge_inacio",
        &Definition {
            modifiers: &[Modifier::TrashGrip(2), Modifier::StealGripHere(2)],
            ..Definition::EMPTY
        },
    ),
    (
        "vovo_ozetti",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_rez: Some(before_turn_end),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[
                Modifier::IceRezDiscountHere(2),
                Modifier::RootRezDiscountAtThreat {
                    minimum: 4,
                    amount: 2,
                },
            ],
            reactions: &[Reaction::move_root(Event::TurnEnded)],
            triggers: &[MOVE_AT_END],
            ..Definition::EMPTY
        },
    ),
    (
        "isaac_liberdade",
        &Definition {
            timing: crate::eligibility::Timing {
                encounter_rez: Some(crate::eligibility::EncounterRez::Root(|ice| ice.advanced)),
                smart_rez: Some(|w| before_turn_end(w) || (w.at_server && w.advanced_ice_ahead)),
                ..crate::eligibility::Timing::DEFAULT
            },
            modifiers: &[Modifier::AdvancedIceStrengthHere(2)],
            reactions: &[Reaction::move_root(Event::TurnEnded)],
            triggers: &[
                MOVE_AT_END,
                on(
                    Event::UpgradeMoved,
                    selection(Selection::OfferFirstAdvancement),
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_holo_man",
        &Definition {
            turn_limits: &[TurnLimit::new("Place advancement counters", Usage::Source)],
            triggers: &[crate::Trigger::question(
                Event::TurnStarted,
                CorpEffect::Orders(Orders::Move { optional: true }),
            )],
            order_rule: Some(&crate::orders::Rule::AdvanceLocal {
                targets: crate::orders::LocalCards::IceAndRoot,
                cost: PRICE,
                counters: crate::orders::LocalAdvancement::Place(counters),
                prompt: "Place advancement counters",
            }),
            abilities: &[action(
                Cost::ClickThenPay(PRICE),
                &[order(Orders::AdvanceLocal), Effect::MarkUsed],
                |p| Offer {
                    badge: Badge::Hidden,
                    detail: Some(Key("Choose a card in this server’s root or protecting it.")),
                    ..Offer::new(Number(
                        "Place {0} advancement counters",
                        counters(p.installed_hq).into(),
                    ))
                },
            )
            .once_by_effect()],
            ..Definition::EMPTY
        },
    ),
];
