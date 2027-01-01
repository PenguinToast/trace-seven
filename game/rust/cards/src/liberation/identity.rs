use crate::behavior::{Branch, Context, Decision, Label as AnswerLabel, when};
use crate::limits::{TurnLimit, Usage};
use crate::orders::{Benefit, Rule};
use crate::shared::prelude::*;

const EXTRA_ACCESS: u8 = 1;

fn extra_access(_: &Context) -> Decision {
    Decision::runner_offer(
        Key("Access 1 additional card this breach?"),
        Branch::steps(
            AnswerLabel::Answer,
            &[
                Effect::MarkUsed,
                Effect::Runner(RunnerEffect::ExtraAccess(EXTRA_ACCESS)),
            ],
        ),
    )
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "nuvem_sa_law_of_the_land",
        &Definition {
            reactions: &[Reaction::new(Event::OperationOrExpend, |_| None)],
            turn_limits: &[TurnLimit::new("R&D trash bonus", Usage::Source).on_owner_turn()],
            triggers: &[
                when(Event::OperationOrExpend, |facts| {
                    crate::shared::top_rd_question(
                        facts,
                        "Trash {0} from R&D?",
                        &[Effect::TrashTopRd],
                    )
                }),
                on(Event::FirstOwnRdTrash, Effect::Gain(2)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "sebastiao_souza_pessoa_activist_organizer",
        &Definition {
            modifiers: &[Modifier::ResourceTrashTax {
                subtype: "connection",
                amount: 1,
            }],
            triggers: &[on(
                Event::TaggedFromZero,
                Effect::Runner(RunnerEffect::DiscountInstall {
                    review_target: false,
                    amount: 2,
                    cards: crate::selection::GripInstall::Connection,
                }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "thunderbolt_armaments_peace_through_power",
        &Definition {
            reactions: &[Reaction::when(Event::IceRezzed, |f| {
                f.during_run()
                    && (f.subject_ice_has_subtype("ap") || f.subject_ice_has_subtype("destroyer"))
            })],
            triggers: &[crate::on_subject(Event::IceRezzed, |ice| {
                Effect::GrantIceRow { ice, strength: 1 }
            })],
            granted: Some(crate::ice::Row {
                label: crate::ice::RowLabel::Granted(Key(
                    "End the run unless the Runner trashes an installed card",
                )),
                instruction: Subroutine::Trash(crate::ice::Trash {
                    alternative: crate::ice::TrashChoice::WithTargets {
                        otherwise: crate::ice::OnDecline::EndRun,
                        as_cost: false,
                        allow_empty: false,
                        prompt: crate::ice::TrashPrompt::ContinueRun,
                    },
                    ..crate::ice::Trash::OWN
                }),
            }),
            ..Definition::EMPTY
        },
    ),
    (
        "arissana_rocha_nahu_street_artist",
        &Definition {
            identity_caption: Some("Install a program"),
            turn_limits: &[TurnLimit::new("Once per turn", Usage::Source)],
            timing: crate::eligibility::Timing {
                // A nonempty grip conceals whether a program is available.
                // A legal offer can also come from outside the grip.
                smart_bluff: Some(|w| w.grip > 0 && w.runner.grip_install_window(w.paid)),
                smart_stop: Some(|w| w.runner.grip_install_window(w.paid)),
                ..crate::eligibility::Timing::DEFAULT
            },
            abilities: &[action(
                Cost::Pay(0),
                &[Effect::Runner(RunnerEffect::DiscountInstall {
                    review_target: true,
                    cards: crate::selection::GripInstall::ProgramsDuringRun,
                    amount: 0,
                })],
                |_| Offer {
                    label: Label::Custom(Key(
                        "Install a program during the run · Only trojans stay",
                    )),
                    badge: Badge::Hidden,
                    detail: Some(Key("Trash at run end unless it’s a trojan")),
                    cue: Some("install"),
                    cost: Some(Key("Install cost")),
                    ..Offer::new(Key("Install a program from your grip"))
                },
            )
            .once()
            .requires(Requirement::GripInstall(
                crate::selection::GripInstall::ProgramsDuringRun,
                0,
            ))],
            ..Definition::EMPTY
        },
    ),
    (
        "a_teia_ip_recovery",
        &Definition {
            turn_limits: &[TurnLimit::new("Second install", Usage::Source)],
            modifiers: &[Modifier::RemoteLimit(2)],
            triggers: &[crate::on_subject(Event::FirstRemoteInstall, |installed| {
                selection(Selection::InstallInOtherRemote(
                    crate::orders::InstallSite::Incoming(installed),
                ))
            })],
            order_rule: Some(&Rule::Install(crate::orders::Install {
                prompt: "Install in the other remote for free?",
                price: crate::orders::InstallPrice::Free,
                after: Some(|_| Some(Benefit::PreventScore)),
                ..crate::orders::Install::DEFAULT
            })),
            ..Definition::EMPTY
        },
    ),
    (
        "epiphany_analytica_nations_undivided",
        &Definition {
            identity_caption: Some("Top 3 · spend 1 power"),
            turn_limits: &[TurnLimit::new("Power gain", Usage::StealOrTrash)],
            order_rule: Some(&Rule::Install(crate::orders::Install {
                prompt: "Install from top of R&D?",
                price: crate::orders::InstallPrice::Standard,
                quote: true,
                ..crate::orders::Install::DEFAULT
            })),
            observes: |change, _| change == Change::Trash,
            triggers: &[on(
                Event::FirstInterference,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            abilities: &[action(
                Cost::ClickPower(1),
                &[order(Orders::InstallFrom(Origin::Top(3)))],
                |_| Offer {
                    detail: Some(Key("You may install 1 of those cards")),
                    ..Offer::new(Key("Look at the top 3 cards of R&D"))
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "mercury_chrome_libertador",
        &Definition {
            turn_limits: &[TurnLimit::new("Extra access", Usage::Source)],
            triggers: &[
                when(Event::HqBreach, extra_access),
                when(Event::RdBreach, extra_access),
            ],
            reactions: &[
                Reaction::unbroken_access(Event::HqBreach, EXTRA_ACCESS),
                Reaction::unbroken_access(Event::RdBreach, EXTRA_ACCESS),
            ],
            ..Definition::EMPTY
        },
    ),
];
