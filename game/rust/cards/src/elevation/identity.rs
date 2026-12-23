use crate::behavior::{Branch, Choice, Decision, Label as Answer, Prompt, when};
use crate::limits::{TurnLimit, Usage};
use crate::orders::{Install, InstallPrice, Rule};
use crate::selection::{Destination, Target as Pick};
use crate::shared::prelude::*;

const TRASH_BIOROID: &str =
    "Trash 1 rezzed bioroid card in the root of or protecting the attacked server";

pub(crate) const CARDS: crate::Definitions = &[
    (
        "au_co_the_gold_standard_in_clones",
        &Definition {
            reactions: &[
                Reaction::fixed(Event::CorpDamageDealt),
                Reaction::fixed(Event::CorpTrashedFromHq),
                Reaction::new(Event::TurnStarted, |_| Some(OrderHint::CHOICE))
                    .only_if(|g| g.power() >= 2),
            ],
            triggers: &[
                on(
                    Event::CorpDamageDealt,
                    Effect::Corp(CorpEffect::ChangePower(1)),
                ),
                on(
                    Event::CorpTrashedFromHq,
                    Effect::Corp(CorpEffect::ChangePower(1)),
                ),
                when(Event::TurnStarted, |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Key(
                            "Spend 2 power to look at the top 3 cards of R&D?",
                        )),
                        yes: Branch::new(Answer::Purpose("draw"), |g| {
                            g.queue(&[
                                Effect::Corp(CorpEffect::ChangePower(-2)),
                                selection(Selection::FilterRd(3)),
                            ])
                        }),
                        no: Branch::new(Answer::Purpose("draw"), |_| Ok(())),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "leo_construction_labor_solutions",
        &Definition {
            identity_caption: Some("Trash bioroid · end run"),
            turn_limits: &[TurnLimit::new("Once per turn", Usage::Source)],
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| w.name == "approach-server"),
                ..crate::eligibility::Timing::DEFAULT
            },
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Choose a bioroid to trash",
                owner: Some(Side::Corp),
                ..Pick::trash(|c| c.attacked && c.rezzed && c.card.has_subtype("bioroid"))
            })),
            abilities: &[action(
                Cost::TrashTarget,
                &[Effect::Corp(CorpEffect::EndRun)],
                |_| Offer {
                    cost: Some(Key(TRASH_BIOROID)),
                    badge: Badge::Hidden,
                    ..Offer::new(Key("End the run"))
                },
            )
            .requires(Requirement::RunTarget(
                "No rezzed bioroid at the attacked server.",
            ))
            .once()],
            ..Definition::EMPTY
        },
    ),
    (
        "bangun_when_disaster_strikes",
        &Definition {
            modifiers: &[Modifier::OfferFaceup(trace7_catalog::Kind::Agenda)],
            triggers: &[
                on(
                    Event::FaceupAgendaAccessed,
                    Effect::Damage(crate::behavior::Damage::Meat, 2),
                ),
                on(Event::FaceupAgendaAccessed, Effect::Tag(1)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "the_zwicky_group_invisible_hands",
        &Definition {
            turn_limits: &[TurnLimit::new("Bonus draw", Usage::AgendaOpCredit)],
            observes: |change, g| change == Change::AgendaOpCredit && !g.agenda_op_credit(),
            triggers: &[on(Event::FirstAgendaOpCredit, Effect::OptionalDraw(1))],
            ..Definition::EMPTY
        },
    ),
    (
        "synapse_global_faster_than_thought",
        &Definition {
            identity_caption: Some("Remove 1 tag · +2₡"),
            turn_limits: &[TurnLimit::new("Free install", Usage::TagRemoved)],
            order_rule: Some(&Rule::Install(Install {
                prompt: "Reveal and install from HQ for free?",
                reveal: true,
                purpose: false,
                quote: true,
                price: InstallPrice::Free,
                ..Install::DEFAULT
            })),
            reactions: &[Reaction::optional(Event::FirstTagRemoved, |g| {
                g.hq_size() > 0
            })],
            triggers: &[on(
                Event::FirstTagRemoved,
                order(Orders::InstallFrom(Origin::Hand)),
            )],
            abilities: &[action(Cost::ClickRemoveTag, &[Effect::Gain(2)], |_| {
                Offer {
                    badge: Badge::Hidden,
                    ..Offer::new(Number("Gain {0}₡", 2))
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "pt_untaian_lifes_building_blocks",
        &Definition {
            reactions: &[Reaction::when(Event::DiscardEnded, |g| {
                g.hq_size() <= 3 && g.corp_credits() >= 1
            })],
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Pay 1 to place an advancement?",
                detail: None,
                purpose: "advance",
                focus: true,
                owner: Some(Side::Corp),
                optional: true,
                remote_root: false,
                eligible: |c| !c.rezzed && c.advanceable,
                destination: Destination::PayToAdvance(1),
            })),
            triggers: &[on(
                Event::DiscardEnded,
                selection(Selection::Installed { margin: 0 }),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "ryo_phoenix_ono_out_of_the_ashes",
        &Definition {
            turn_limits: &[TurnLimit::new("Credit and HQ trash", Usage::Source)],
            order_rule: Some(&Rule::TrashFromHq {
                optional: false,
                prompt: "Trash from HQ",
                effects: &[],
            }),
            reactions: &[Reaction::when(Event::SuccessfulRun, |g| {
                !g.used() && g.resolved_subroutine()
            })],
            triggers: &[when(Event::SuccessfulRun, |_| {
                Decision::Apply(|g| {
                    g.mark_used()?;
                    g.gain(Side::Runner, 1)?;
                    g.queue(&[selection(Selection::TrashFromHq)])
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "barry_baz_wong_tri_maf_veteran",
        &Definition {
            triggers: &[on(
                Event::IceRezzed,
                Effect::Runner(RunnerEffect::InstallHardwareOrResource),
            )],
            ..Definition::EMPTY
        },
    ),
];
