use crate::behavior::{Branch, Choice, Damage, Decision, Label, Prompt, Scoring, when};
use crate::eligibility::{Timing, Window};
use crate::limits::{TurnLimit, Usage};
use crate::orders::Rule;
use crate::selection::{FollowUp, Swap};
use crate::shared::prelude::*;

const FALSE_LEAD_CLICKS: u8 = 2;

pub(crate) const CARDS: crate::Definitions = &[
    ("divested_trust", &Definition {
        decline_window: Some(crate::reactions::Decline::Copies(Event::AgendaStolen)),
        scoring: Some(&Scoring::CORP_EFFECT),
        triggers: &[when(Event::AgendaStolen, |ctx| {
            let Some(agenda) = ctx.scored_subject.filter(|card| card.side == Side::Runner) else {
                return Decision::Done;
            };
            Decision::Choose(Choice {
                side: Side::Corp,
                prompt: Prompt::SourceAndCard("Forfeit {0} to recover {1}?", agenda.print),
                yes: Branch::forfeiting_self(Label::Purpose("forfeit"), [
                    Effect::ReturnFromScore { side: Side::Runner, uid: agenda.uid },
                    Effect::Gain(5),
                ]),
                no: Branch::steps(Label::Purpose("forfeit"), &[]),
            })
        })],
        ..Definition::EMPTY
    }),
    ("flower_sermon", &Definition {
        turn_limits: &[TurnLimit::new("Reveal and draw", Usage::AgendaCounter)],
        timing: Timing {
            smart_stop: Some(|w| w.rd >= 2 && (w.paid == PaidWindow::End || w.hq < w.approach_cards
                || w.paid == PaidWindow::ApproachServer && matches!(w.server, Some("hq" | "rd")))),
            ..Timing::DEFAULT
        },
        triggers: &[crate::Trigger::agenda_counters::<5>(Side::Corp)],
        abilities: &[action(Cost::Agenda(1), &[
            Effect::RevealRdTop,
            Effect::Draw(2),
            selection(Selection::PutOnTop)
        ], |_| Offer {
            badge: Badge::Verb(Key("Reveal")),
            cue: Some("draw"),
            detail: Some(Key("Add 1 card from HQ to the top of R&D")),
            ..Offer::new(crate::ability::Text::Join(&Key("Reveal the top card of R&D"), &Key("Draw 2 cards")))
        }).once()],
        ..Definition::EMPTY
    }),
    ("transport_monopoly",&Definition{
        scoring:Some(&Scoring::CORP_EFFECT),
        turn_limits:&[TurnLimit::new("Prevent run success",Usage::AgendaCounter)],
        timing:Timing{
            smart_stop:Some(|w|w.paid==PaidWindow::ApproachServer && !w.success_blocked),
            ..Timing::DEFAULT
        },
        triggers: &[crate::Trigger::agenda_counters::<2>(Side::Corp)],
        abilities:&[action(Cost::Agenda(1),&[Effect::Corp(CorpEffect::PreventSuccess)],|_|Offer{
            badge:Badge::Verb(Key("Prevent")), ..Offer::new(Key("Prevent successful run"))
        }).once().requires(Requirement::DuringRun)],
        ..Definition::EMPTY
    }),
    ("false_lead", &Definition {
        scoring:Some(&Scoring::CORP_EFFECT),
        ai: &[crate::ai::Hint::ForfeitToDenyClicks(FALSE_LEAD_CLICKS)],
        timing:Timing {
            carry_from_start:true,
            smart_stop:Some(|w| w.active == Side::Runner && w.runner_clicks >= FALSE_LEAD_CLICKS
                && match w.paid {
                    PaidWindow::Start=>true,
                    PaidWindow::Response=>w.runner_clicks == FALSE_LEAD_CLICKS,
                    PaidWindow::ApproachIce=>w.runner.demands_clicks(w.paid),
                    PaidWindow::ApproachServer=>w.runner_clicks < 4 && w.runner.demands_clicks(w.paid),
                    _=>false,
                }),
            ..Timing::DEFAULT
        },
        abilities:&[action(Cost::ForfeitSelf,&[Effect::Resolve(Event::Activated)], |_| Offer {
            badge: Badge::Verb(Key("Forfeit")),
            ..Offer::new(crate::ability::Text::WithNumber(
                "The Runner loses {0} if they have at least {1} left",
                &Number("{0}[click]", FALSE_LEAD_CLICKS as i32),
                FALSE_LEAD_CLICKS as i32,
            ))
        })],
        triggers:&[when(Event::Activated, |ctx| {
            if ctx.stats.runner_clicks >= FALSE_LEAD_CLICKS {
                Decision::Apply(|g|g.queue(&[Effect::LoseClicks(Side::Runner,FALSE_LEAD_CLICKS)]))
            } else { Decision::Done }
        })],
        ..Definition::EMPTY
    }),
    ("sds_drone_deployment", &Definition {
        reactions: &[Reaction::optional(Event::Scored, |g| g.has_target())],
        order_rule: Some(&Rule::Target(crate::selection::Target {
            prompt:"Trash a program",
            ..crate::selection::Target::trash(|t| t.faceup && t.card.kind == trace7_catalog::Kind::Program)
        })),
        steal_trash: Some(("trash 1 installed program", "Trash 1 installed program to steal {0}")),
        triggers: &[on(Event::Scored, selection(Selection::Installed {margin:0}))],
        ..Definition::EMPTY
    }),
    ("architect_deployment_test", &Definition {
        transcript: &crate::TranscriptStyle {
            look_separator: " / ",
            ..crate::TranscriptStyle::STANDARD
        },
        order_rule: Some(&Rule::Install(crate::orders::Install {
            prompt: "Install and rez for free",
            price: crate::orders::InstallPrice::Free,
            after: Some(|_| Some(crate::orders::Benefit::RezFree)),
            ..crate::orders::Install::DEFAULT
        })),
        triggers: &[on(Event::Scored, order(Orders::InstallFrom(Origin::Top(5))))],
        ..Definition::EMPTY
    }),
    ("remastered_edition", &Definition {
        triggers: &[crate::Trigger::agenda_counters::<1>(Side::Corp)],
        timing: Timing {
            smart_stop: Some(|w| w.early_advance || w.can_advance_ice || (w.paid == PaidWindow::ApproachServer && w.root_occupied)),
            ..Timing::DEFAULT
        },
        abilities: &[action(
            Cost::Agenda(1),
            &[order(Orders::PlaceOn { count: 1, target: crate::orders::Placement::Installed })],
            |_| Offer {
                badge: Badge::Verb(Number("Place {0}", 1)),
                ..Offer::new(Key("Place 1 advancement counter on an installed card"))
            },
        ).useful_when(Requirement::AdvancementTarget(crate::orders::Placement::Installed))],
        ..Definition::EMPTY
    }),
    ("cyberdex_sandbox", &Definition {
        scoring: Some(&Scoring::CORP_EFFECT),
        turn_limits: &[TurnLimit::new("Purge bonus", Usage::Purge)],
        triggers: &[
            when(Event::Scored, |_| Decision::Choose(Choice {
                side: Side::Corp,
                prompt: Prompt::Message(Key("Purge virus counters?")),
                yes: Branch::new(Label::Purpose("purge"), |g| g.queue(&[Effect::Corp(CorpEffect::Purge)])),
                no: Branch::new(Label::Purpose("purge"), |_| Ok(())),
            })),
            crate::Trigger::ordered(&Reaction::agenda_op_income(Event::Purged), Effect::Gain(4)),
        ],
        ..Definition::EMPTY
    }),
    (
        "sting",
        &Definition {
            triggers: &[
                sting(Side::Runner).on(Event::Scored),
                sting(Side::Corp).on(Event::Stolen),
            ],
            ..Definition::EMPTY
        },
    ),
    (
        "megaprix_qualifier",
        &Definition {
            scoring: Some(&Scoring::COUNTER_BONUS),
            reactions: &[Reaction::optional(Event::Scored, |g| g.other_scored_copy())],
            triggers: &[when(Event::Scored, |_| Decision::Apply(|game| {
                if game.other_scored_copy() {
                    game.add_agenda_counters(Side::Corp, 1)?;
                }
                Ok(())
            }))],
            ..Definition::EMPTY
        },
    ),
    (
        "project_vacheron",
        &Definition {
            scoring: Some(&Scoring {
                added_counters: |entry| {
                    if entry.side == Side::Runner && !entry.from_archives {
                        4
                    } else {
                        0
                    }
                },
                active: |side, counters| side == Side::Runner && counters > 0,
                points: |_, _| 0,
                ..Scoring::DEFAULT
            }),
            // The last counter can win the game before another trigger resolves.
            reactions: &[Reaction::new(Event::OpponentTurnStarted, |g| {
                (g.agenda() > 1).then_some(OrderHint::FIXED)
            })
            .only_if(|g| g.stolen())],
            triggers: &[when(Event::OpponentTurnStarted, |_| {
                Decision::Apply(|g| g.remove_agenda_counters(Side::Runner, 1))
            })],
            ..Definition::EMPTY
        },
    ),
    (
        "project_yagi_uda",
        &Definition {
            order_rule: Some(&Rule::Swap(Swap {
                outgoing: "Return which card to HQ?",
                outgoing_hint: "Next, choose its replacement from HQ. The Runner may then jack out.",
                incoming: "Choose a replacement from HQ",
                incoming_hint: "Replace {0} in {1} · {2}.",
                after: Some(FollowUp {
                    prompt: "Corp replaced {0} in {1}. Jack out?",
                    effect: |slot| selection(Selection::JackOut {
                        ice: slot.ice,
                        position: slot.position,
                        site: slot.site,
                    }),
                }),
            })),
            timing: Timing {
                smart_stop: Some(approach),
                smart_bluff: Some(|w| approach(w) && w.agenda > 0 && w.hq > 0 && w.occupied),
                ..Timing::DEFAULT
            },
            modifiers: &[Modifier::AgendaPerExcess { rate: 1, threshold: Some(3) }],
            reactions: &[Reaction::excess_placement()],
            triggers: &[when(Event::Scored, |_| Decision::Apply(|g| g.set_excess_counters()))],
            abilities: &[action(
                Cost::Agenda(1),
                &[selection(Selection::Swap)],
                |_| Offer {
                    detail: Some(Key("The Runner may jack out")),
                    cue: Some("move"),
                    badge: Badge::Verb(Key("Swap")),
                    ..Offer::new(Key(
                        "Swap 1 card from HQ with 1 card in the root of or protecting the attacked server",
                    ))
                },
            ).requires(Requirement::CanSwap)],
            ..Definition::EMPTY
        },
    ),
    (
        "vulnerability_audit",
        &Definition {
            modifiers: &[Modifier::CannotScoreOnInstallTurn],
            ..Definition::EMPTY
        },
    ),
    (
        "bellona",
        &Definition {
            reactions: &[Reaction::score_credits::<5>()],
            triggers: &[on(Event::Scored, Effect::Gain(5))],
            steal_fee: 5,
            ..Definition::EMPTY
        },
    ),
];

fn approach(w: &Window<'_>) -> bool {
    matches!(w.paid, PaidWindow::ApproachIce | PaidWindow::ApproachServer)
}

const fn sting(opponent: Side) -> crate::combat::Access {
    crate::combat::Access::Damage {
        credits: 0,
        hit: crate::combat::ScaledDamage::copies(Damage::Net, 1, opponent),
    }
}
