use crate::behavior::{
    Branch, Choice, Confirmation, Decision, Immediate, Label as Answer, Prompt, when,
};
use crate::limits::{TurnLimit, Usage};
use crate::orders::{Install, InstallPrice, Rule};
use crate::selection::{Destination, Target as Pick};
use crate::shared::prelude::*;

const FILTER_COST: u8 = 2;
const FILTER_LOOK: u8 = 3;
const TRASH_BIOROID: &str =
    "Trash 1 rezzed bioroid card in the root of or protecting the attacked server";
const PAYMENT: crate::selection::SitePayment =
    crate::selection::SitePayment(|card, rezzed| rezzed && card.has_subtype("bioroid"));

pub(crate) const CARDS: crate::Definitions = &[
    (
        "poetri_luxury_brands_all_the_rage",
        &Definition {
            order_rule: Some(&Rule::Install(Install {
                prompt: "Install from hand?",
                top_prompt: Some("Install from top of R&D?"),
                filter: crate::orders::Filter::NonAgenda,
                quote: true,
                ..Install::DEFAULT
            })),
            reactions: &[
                Reaction::optional(Event::Scored, |f| f.rd_size() > 0),
                Reaction::optional(Event::Stolen, |f| f.hq_size() > 0),
            ],
            triggers: &[
                on(Event::Scored, order(Orders::InstallFrom(Origin::Top(3)))),
                on(Event::Stolen, order(Orders::InstallFrom(Origin::Hand))),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "magdalene_keino_chemutai_cryptarchitect",
        &Definition {
            modifiers: &[Modifier::InstallDiscarded([
                trace7_catalog::Kind::Hardware,
                trace7_catalog::Kind::Program,
            ])],
            ..Definition::EMPTY
        },
    ),
    (
        "dewi_subrotoputri_pedagogical_dhalang",
        &Definition {
            prompt_alias: Some("Dewi"),
            reactions: &[Reaction::optional(Event::SuccessfulRun, |g| {
                if g.face() != 0 {
                    g.unused_memory() > 0
                } else {
                    g.unused_memory() == 0
                }
            })],
            triggers: &[crate::Trigger::preview(
                Event::SuccessfulRun,
                crate::TurnQuestion::FlipForCreditOrDraw,
                |ctx| {
                    if !ctx.available {
                        return Decision::Done;
                    }
                    Decision::Choose(Choice {
                        side: Side::Runner,
                        prompt: Prompt::Message(crate::ability::Text::Alias(if ctx.face == 0 {
                            "Flip {0} and gain a credit?"
                        } else {
                            "Flip {0} and draw a card?"
                        })),
                        yes: if ctx.face == 0 {
                            Branch::immediate(
                                Answer::Answer,
                                Immediate::Together(&[
                                    Immediate::Flip,
                                    Immediate::Gain(Side::Runner, 1),
                                ]),
                            )
                        } else {
                            Branch::before(Answer::Answer, Immediate::Flip, &[Effect::Draw(1)])
                        },
                        no: Branch::pass(Answer::Answer),
                    })
                },
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "muslihat_multifarious_marketeer",
        &Definition {
            reactions: &[Reaction::new(Event::TurnStarted, |_| {
                Some(OrderHint::CHOICE)
            })],
            timing: crate::eligibility::Timing {
                reads_stack: Some(|w| w.paid == PaidWindow::Start && w.active == Side::Runner),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[when(Event::TurnStarted, |_| {
                Decision::Apply(|g| {
                    if let Some((top, id)) = g.runner_look(Side::Runner) {
                        let card = id.card();
                        if card.has_subtype("icebreaker") || card.is_run_event() {
                            g.queue(&[Effect::OfferTopToGrip(top)])?;
                        }
                    }
                    Ok(())
                })
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "topan_ormas_leader",
        &Definition {
            identity_caption: Some("Install · suffer 1 meat"),
            turn_limits: &[TurnLimit::new("Once per turn", Usage::Source)],
            abilities: &[action(
                Cost::Click(1),
                &[Effect::Runner(RunnerEffect::DiscountInstall {
                    review_target: false,
                    cards: crate::selection::GripInstall::Any,
                    amount: 2,
                })],
                |_| Offer {
                    label: Label::Brief,
                    badge: Badge::Hidden,
                    ..Offer::new(Key("Install · save 2 credits, suffer 1 meat damage"))
                },
            )
            .once()
            .requires(Requirement::GripInstall(
                crate::selection::GripInstall::Any,
                2,
            ))],
            triggers: &[on(
                Event::SponsoredInstall,
                Effect::Damage(crate::behavior::Damage::Meat, 1),
            )],
            ..Definition::EMPTY
        },
    ),
    (
        "nebula_talent_management_making_stars",
        &Definition {
            turn_limits: &[TurnLimit::new("Operation click", Usage::OperationOnReverse)],
            reactions: &[
                Reaction::when(Event::CorpActionPhaseEnded, |g| {
                    g.face() == 0 && g.operation_played()
                }),
                Reaction::when(Event::FirstOperation, |g| g.face() != 0),
                Reaction::when(Event::SuccessfulRun, |g| {
                    g.face() != 0 && (g.attacked("hq") || g.attacked("rd"))
                }),
            ],
            triggers: &[
                on(Event::CorpActionPhaseEnded, Effect::Gain(1)),
                on(Event::CorpActionPhaseEnded, Effect::SetFace(1)),
                on(Event::FirstOperation, Effect::GainClicks(1)),
                on(Event::SuccessfulRun, Effect::SetFace(0)),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "au_co_the_gold_standard_in_clones",
        &Definition {
            reactions: &[
                Reaction::fixed(Event::CorpDamageDealt),
                Reaction::fixed(Event::CorpTrashedFromHq),
                // Other start-of-turn cards can earn the missing counters.
                Reaction::optional(Event::TurnStarted, |g| g.power() >= i16::from(FILTER_COST)),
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
                crate::Trigger::preview_if(
                    Event::TurnStarted,
                    crate::TurnQuestion::SpendPowerToFilterRd(FILTER_COST, FILTER_LOOK),
                    |g| g.power >= i16::from(FILTER_COST),
                    |g| {
                        if g.power < i16::from(FILTER_COST) {
                            return Decision::Done;
                        }
                        Decision::Choose(Choice {
                            side: Side::Corp,
                            prompt: Prompt::Message(Key(
                                "Spend 2 power to look at the top 3 cards of R&D?",
                            )),
                            yes: Branch::steps(
                                Confirmation::Draw,
                                const { &[selection(Selection::FilterRd(FILTER_LOOK))] },
                            )
                            .spending_power(FILTER_COST),
                            no: Branch::pass(Confirmation::Draw),
                        })
                    },
                ),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "leo_construction_labor_solutions",
        &Definition {
            ai: &[crate::ai::Hint::TrashToStop(PAYMENT)],
            identity_caption: Some("Trash bioroid · end run"),
            turn_limits: &[TurnLimit::new("Once per turn", Usage::Source)],
            timing: crate::eligibility::Timing::END_RUN,
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Choose a bioroid to trash",
                owner: Some(Side::Corp),
                ..Pick::trash(|c| PAYMENT.eligible(c))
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
            // Expose only that a facedown target exists. The Corp's
            // private picker determines whether it can actually advance.
            reactions: &[
                Reaction::new(Event::TurnEnded, |_| Some(OrderHint::ASSIGNMENT)).available_if(
                    |g| g.hq_size() <= 3 && g.corp_credits() >= 1 && g.has_unrezzed_card(),
                ),
            ],
            order_rule: Some(&Rule::Target(Pick {
                prompt: "Pay 1 to place an advancement?",
                detail: None,
                purpose: crate::selection::PickPurpose::Advance,
                focus: true,
                owner: Some(Side::Corp),
                optional: true,
                remote_root: false,
                runner_first: false,
                eligible: |c| !c.rezzed && c.advanceable,
                destination: Destination::PayToAdvance(1),
            })),
            triggers: &[when(Event::TurnEnded, |g| {
                if g.available {
                    Decision::Apply(|g| g.queue(&[selection(Selection::Installed { margin: 0 })]))
                } else {
                    Decision::Done
                }
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "ryo_phoenix_ono_out_of_the_ashes",
        &Definition {
            turn_limits: &[TurnLimit::new(
                "Credit and HQ trash",
                Usage::SuccessfulAfterSubroutine,
            )],
            order_rule: Some(&Rule::TrashFromHq {
                optional: false,
                prompt: crate::ability::Text::Key("Trash from HQ"),
                effects: &[],
            }),
            triggers: &[when(Event::FirstMatchingSuccess, |_| {
                Decision::Apply(|g| {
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
