use crate::behavior::Immediate;
use crate::behavior::{Branch, Choice, Damage, Decision, Label as Answer, Prompt, Scoring, when};
use crate::limits::{TurnLimit, Usage};
use crate::shared::prelude::*;

fn award(_: &crate::behavior::Context) -> Decision {
    Decision::Apply(|g| {
        g.mark_scored_this_turn(true)?;
        g.queue(&[Effect::BadPublicity(1)])
    })
}

pub(crate) const CARDS: crate::Definitions = &[
    (
        "sacrifice_zone_expansion",
        &Definition {
            modifiers: &[Modifier::InstallFaceup],
            turn_limits: &[
                TurnLimit::new("Advancement bonus", Usage::FirstAdvancement),
                TurnLimit::new("Meat damage", Usage::InstalledSource),
            ],
            reactions: &[
                Reaction::agenda_op_income(Event::Advanced).only_if(|p| !p.claimed_first_advance()),
                Reaction::when(Event::SuccessfulRunElsewhere, |p| {
                    !p.used() && p.advancement() > 0
                }),
            ],
            triggers: &[
                when(Event::Advanced, |_| {
                    Decision::Apply(|g| {
                        if g.claim_first_advance() {
                            g.gain(Side::Corp, 3)?;
                        }
                        Ok(())
                    })
                }),
                when(Event::SuccessfulRunElsewhere, |_| {
                    Decision::Choose(Choice {
                        side: Side::Corp,
                        prompt: Prompt::Message(Key("Remove an advancement to do 1 meat damage?")),
                        yes: Branch::immediate(
                            Answer::Answer,
                            Immediate::Together(&[
                                Immediate::SpendAdvancement(1),
                                Immediate::MarkUsed,
                                Immediate::Impact(crate::combat::Impact::Damage(Damage::Meat, 1)),
                            ]),
                        ),
                        no: Branch::pass(Answer::Answer),
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "lotus_haze",
        &Definition {
            timing: crate::eligibility::Timing {
                smart_stop: Some(|w| {
                    (w.paid == PaidWindow::Initiation && w.has_ice_ahead)
                        || w.paid == PaidWindow::ApproachServer
                }),
                ..crate::eligibility::Timing::DEFAULT
            },
            triggers: &[crate::Trigger::agenda_counters::<3>(Side::Corp)],
            abilities: &[
                action(Cost::Agenda(1), &[order(Orders::ChooseUpgrade)], |_| {
                    Offer {
                        badge: Badge::Verb(Key("Move")),
                        cue: Some("move"),
                        ..Offer::new(Key("Move 1 rezzed upgrade to the root of another server"))
                    }
                })
                .useful_when(Requirement::MoveUpgrade),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "let_them_dream",
        &Definition {
            scoring: Some(&Scoring {
                active: |side, _| side == Side::Runner,
                points: |printed, _| printed - 1,
                score_effect: Some(Side::Runner),
                ..Scoring::DEFAULT
            }),
            triggers: &[on(Event::Scored, order(Orders::ChooseCentral))],
            ..Definition::EMPTY
        },
    ),
    (
        "witch_hunt",
        &Definition {
            scoring: Some(&Scoring {
                pending_this_turn: true,
                ..Scoring::DEFAULT
            }),
            triggers: &[
                when(Event::Scored, award),
                when(Event::Stolen, award),
                when(Event::ScoredActionPhaseEnded, |_| {
                    Decision::Apply(|g| {
                        g.remove_all_tags()?;
                        g.mark_scored_this_turn(false)?;
                        g.tag(3)
                    })
                }),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "melies_city_luxury_line",
        &Definition {
            steal_clicks: 1,
            triggers: &[on(Event::Scored, Effect::GainClicks(1))],
            reactions: &[Reaction::fixed(Event::Scored)],
            ..Definition::EMPTY
        },
    ),
];
