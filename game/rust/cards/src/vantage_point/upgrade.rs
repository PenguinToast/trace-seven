use crate::shared::prelude::*;

use crate::eligibility::Timing;
use crate::limits::{TurnLimit, Usage};

pub(crate) const CARDS: crate::Definitions = &[
    ("perfect_recall", &Definition {
        timing:Timing{
            smart_rez:Some(|w|w.paid==PaidWindow::ApproachServer && w.hq>0 && w.runner.may_access_during_run()),
            smart_stop:Some(|w|w.paid==PaidWindow::ApproachServer && w.runner.may_access_during_run()),
            ..Timing::DEFAULT
        },
        triggers:&[on(Event::Rezzed,Effect::Corp(CorpEffect::ChangePower(1))),
                   on(Event::ScoredFromServer,Effect::Corp(CorpEffect::ChangePower(1))),
                   on(Event::StolenFromServer,Effect::Corp(CorpEffect::ChangePower(1)))],
        reactions:&[
            Reaction::fixed(Event::Rezzed),
            Reaction::fixed(Event::ScoredFromServer),
            Reaction::fixed(Event::StolenFromServer),
        ],
        abilities:&[action(Cost::SelectPayment,&[selection(Selection::ProtectCopies(1))], |_|Offer {
            cost:Some(crate::ability::Text::Nested("Spend {0}","{0} power counter",Some(1))),
            detail:Some(Key("The Runner can’t steal or trash copies of this card for the rest of the run.")),
            ..Offer::new(Key("Reveal 1 card from HQ"))
        }).requires(Requirement::RevealFromHqDuringRun(1))],
        ..Definition::EMPTY
    }),
    ("shackleton_grid",&Definition {
        timing:Timing {
            encounter_rez: Some(crate::eligibility::EncounterRez::Root(|ice| ice.rezzed && ice.runner.can_spend_outside_pool())),
            before_encounter:true,
            ..Timing::DEFAULT
        },
        turn_limits:&[TurnLimit::new("Meat damage",Usage::Source)],
        reactions:&[Reaction::when(Event::OutsideSpent,|f|!f.used()).decline_for_break()],
        triggers:&[crate::behavior::when(Event::OutsideSpent,|_|{
            use crate::behavior::{Branch,Choice,Damage,Decision,Label,Prompt};
            Decision::Choose(Choice {
                side:Side::Corp,
                prompt:Prompt::Message(Number("Do {0} meat damage?",4)),
                yes:Branch::new(Label::Answer,|g|g.queue(&[Effect::MarkUsed,Effect::Damage(Damage::Meat,4)])),
                no:Branch::new(Label::Answer,|_|Ok(()))
            })
        })],
        ..Definition::EMPTY
    }),
    (
        "hype_machine",
        &Definition {
            modifiers: &[Modifier::RezDiscountAfterAgenda(6)],
            timing: Timing {
                smart_rez: Some(|w| w.paid == PaidWindow::End && !w.first_agenda),
                smart_stop: Some(|w| match w.paid {
                    PaidWindow::Start => w.active == Side::Corp && w.early_advance,
                    PaidWindow::ApproachServer => w.at_server,
                    _ => false,
                }),
                ..Timing::DEFAULT
            },
            order_rule: Some(&crate::orders::Rule::AdvanceLocal {
                targets: crate::orders::LocalCards::AdvanceableRoot,
                cost: 0,
                counters: crate::orders::LocalAdvancement::TrashThenPlace(1),
                prompt: "Place 1 advancement counter",
            }),
            abilities: &[action(
                Cost::TrashAfterSelection,
                &[order(Orders::AdvanceLocal)],
                |_| Offer {
                    badge: Badge::Hidden,
                    detail: Some(Key(
                        "Choose another card you can advance in this server’s root.",
                    )),
                    ..Offer::new(Key("Place 1 advancement counter"))
                },
            )
            .requires(Requirement::OtherRoot { advanceable: true })],
            ..Definition::EMPTY
        },
    ),
    (
        "the_red_room",
        &Definition {
            modifiers: &[Modifier::CentralOnly],
            turn_limits: &[TurnLimit::new("Power gain", Usage::FirstAgenda)],
            timing: Timing {
                smart_rez: Some(|w| w.first_agenda && w.may_steal),
                before_steal: true,
                ..Timing::END_RUN
            },
            triggers: &[on(
                Event::FirstAgenda,
                Effect::Corp(CorpEffect::ChangePower(1)),
            )],
            reactions: &[Reaction::fixed(Event::FirstAgenda)],
            abilities: &[
                action(Cost::Power(1), &[Effect::Corp(CorpEffect::EndRun)], |_| {
                    Offer {
                        badge: Badge::Hidden,
                        ..Offer::new(Key("End the run"))
                    }
                })
                .requires(Requirement::DuringOtherRun),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "flagship",
        &Definition {
            modifiers: &[
                Modifier::HqOrRdOnly,
                Modifier::SuppressSuccess,
                Modifier::LimitOtherAccess,
            ],
            ..Definition::EMPTY
        },
    ),
];
