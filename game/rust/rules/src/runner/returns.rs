//! Returning a card to hand removes counters and detaches hosted programs.
//! A cost based on the returned card uses its original printed price.
use super::{Choice, INVALID, Pending, choose_run, finish, install, reactions::interrupt};
use crate::{Action, Game, Kind, Piece, Result, Side, Side::Runner, Uid, effects::Task};
use serde::{Deserialize, Serialize};
use trace7_cards::selection::GripInstall;

/// The continuation belongs to the instruction offering the discount.
/// It must survive the choice and run after any installation triggers.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum AfterInstall {
    Done,
    Charge,
}

fn hardware_or_program(p: &Piece) -> bool {
    matches!(p.id.card().kind, Kind::Hardware | Kind::Program)
}

pub(super) fn start(g: &mut Game, source: Uid, owner: Side) -> Result<()> {
    if owner == Runner
        || g.servers
            .iter()
            .any(|s| !s.ice.is_empty() || !s.root.is_empty())
    {
        interrupt(g, Pending::Return { source, owner })?;
    }
    Ok(())
}

fn accepts(p: &Piece, cards: Option<GripInstall>) -> bool {
    match cards {
        Some(GripInstall::JustFound(uid) | GripInstall::RevealedTop(uid)) => p.uid == uid,
        Some(GripInstall::ReinstallProgram) => p.id.card().kind == Kind::Program,
        Some(GripInstall::Connection) => p.id.card().has_subtype("connection"),
        Some(GripInstall::Copy(id)) => p.id == id,
        Some(GripInstall::SameType(kind)) => kind == p.id.card().kind,
        Some(GripInstall::Resources) => p.id.card().kind == Kind::Resource,
        Some(GripInstall::HardwareOrResourcesUpTo(_)) => {
            matches!(p.id.card().kind, Kind::Hardware | Kind::Resource)
        }
        Some(GripInstall::Hardware) => p.id.card().kind == Kind::Hardware,
        Some(GripInstall::Icebreaker) => p.id.card().has_subtype("icebreaker"),
        Some(
            GripInstall::ProgramsDuringRun
            | GripInstall::ProgramsOnPower
            | GripInstall::Programs
            | GripInstall::ProgramsUpTo(_),
        ) => p.id.card().kind == Kind::Program,
        Some(GripInstall::PrintedCostAtMost(limit)) => {
            p.id.card().cost.unwrap_or_default() <= limit
        }
        Some(GripInstall::Any | GripInstall::UpTo(_)) => true,
        Some(GripInstall::Equipment | GripInstall::OptionalEquipment) | None => {
            hardware_or_program(p)
        }
    }
}

pub(crate) fn has_install(g: &Game, cards: GripInstall, discount: i16) -> bool {
    (cards != GripInstall::ProgramsDuringRun || g.run.is_some())
        && install::discounted_grip(g, discount).any(|p| accepts(p, Some(cards)))
}

fn candidates(g: &Game, cards: Option<GripInstall>) -> impl Iterator<Item = &Piece> {
    let heap = matches!(cards, Some(GripInstall::ReinstallProgram)) && !g.heap_locked();
    let top = matches!(cards, Some(GripInstall::RevealedTop(_)));
    g.runner
        .hand
        .iter()
        .chain(heap.then_some(&g.runner.discard).into_iter().flatten())
        .chain(g.runner.deck.first().filter(|_| top))
        .filter(move |p| can_install(g, p, cards))
}

fn can_install(g: &Game, p: &Piece, cards: Option<GripInstall>) -> bool {
    accepts(p, cards) && install::eligible(g, p)
}

pub(super) fn offer_install(
    g: &mut Game,
    source: Uid,
    amount: i16,
    after_install: AfterInstall,
    cards: Option<GripInstall>,
    review_target: bool,
) -> Result<()> {
    g.runner_state.install_discount = amount;
    if candidates(g, cards).next().is_some() {
        interrupt(
            g,
            Pending::Discount {
                review_target,
                source,
                amount,
                after_install,
                cards,
            },
        )?;
    } else {
        g.runner_state.install_discount = 0;
        g.runner_state.free_install = false;
        if let Some(GripInstall::RevealedTop(uid)) = cards {
            g.trash_by(Runner, uid)?;
        }
    }
    Ok(())
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    let pick = |p: &Piece| Action::Runner(Choice::Pick(p.uid));
    match pending {
        Pending::OptionalRun { .. } => {
            out.extend([true, false].map(|yes| Action::Runner(Choice::Confirm(yes))))
        }
        Pending::Return { owner: Runner, .. } => out.extend(
            g.rig
                .iter()
                .filter(|p| p.faceup && hardware_or_program(p))
                .map(pick),
        ),
        Pending::Return { .. } => out.extend(
            g.servers
                .iter()
                .flat_map(|s| s.ice.iter().chain(&s.root))
                .map(pick),
        ),
        Pending::Discount { cards, .. } => {
            out.extend(candidates(g, *cards).map(pick));
            if cards.is_some_and(GripInstall::optional) {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        _ => {}
    }
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (Pending::OptionalRun { source, target }, Choice::Confirm(yes)) => {
            finish(g)?;
            if *yes {
                choose_run(
                    g,
                    source,
                    trace7_cards::Run {
                        target,
                        ..trace7_cards::Run::ANY
                    },
                )?;
            }
            Ok(())
        }
        (Pending::Return { source, owner }, Choice::Pick(uid)) => {
            let amount = g.return_to_hand(*uid)?;
            finish(g)?;
            if owner == Runner {
                // The return is an additional cost. Carry the printed price
                // through memory pressure before announcing the event.
                for effect in g.pending_play(source)? {
                    if let trace7_cards::Effect::Runner(
                        trace7_cards::RunnerEffect::InstallEquipment { discount, .. },
                    ) = effect
                    {
                        *discount = amount;
                    }
                }
                install::enforce_memory(g);
            }
            Ok(())
        }
        (
            Pending::Discount {
                cards: Some(rule), ..
            },
            Choice::Pass,
        ) if rule.optional() => {
            g.runner_state.install_discount = 0;
            if let GripInstall::RevealedTop(uid) = rule {
                g.trash_by(Runner, uid)?;
            }
            finish(g)
        }
        (
            Pending::Discount {
                source,
                after_install,
                cards,
                amount,
                ..
            },
            Choice::Pick(uid),
        ) => {
            if !candidates(g, cards).any(|p| p.uid == *uid) {
                return Err(INVALID);
            }
            if matches!(cards, Some(GripInstall::ProgramsOnPower)) {
                g.effects(
                    Runner,
                    source,
                    &[trace7_cards::Effect::Runner(
                        trace7_cards::RunnerEffect::SpendPowerIfAny,
                    )],
                )?;
            }
            if matches!(after_install, AfterInstall::Charge) {
                g.queue
                    .push(Task::RunnerAfter(super::After::ChargeInstalled {
                        source,
                        target: *uid,
                    }));
            }
            if let Some(next) = cards.and_then(GripInstall::next_install) {
                // Continue only after this install, including any replacement
                // and memory prompts, has actually resolved.
                g.effects(
                    Runner,
                    source,
                    &[trace7_cards::Effect::Runner(
                        trace7_cards::RunnerEffect::DiscountInstall {
                            cards: next,
                            amount,
                            review_target: false,
                        },
                    )],
                )?;
            }
            if cards == Some(GripInstall::ProgramsDuringRun) {
                g.queue.push(Task::RunnerAfter(super::After::ExpireProgram {
                    source,
                    target: *uid,
                }));
            }
            if g.piece(source)
                .is_some_and(|p| g.matches_trigger(p, trace7_cards::Event::SponsoredInstall))
            {
                g.runner_state.sponsored_install = Some((source, *uid));
            }
            let from = g.location_before_move(*uid);
            let mut incoming = if let Some(index) = g.runner.hand.iter().position(|p| p.uid == *uid)
            {
                g.runner_state.from_grip = Some(*uid);
                g.runner_state.check_grip |= g.runner.hand.len() == 1;
                g.runner.hand.remove(index)
            } else {
                g.take(*uid)?
            };
            incoming.faceup = true;
            install::begin(g, incoming, from)
        }
        _ => Err(INVALID),
    }
}
