//! Installed targets are discovered and rechecked through the same rule.
//! A facedown Corp print never reaches a card predicate.
use super::{
    Action, Choice, Effect, Game, INVALID, Pending, Result, Runner, Uid, definition, finish,
    interrupt,
};
use crate::{Kind, Piece, Side, pay, run};
use trace7_cards::selection::{BoardAction as Mode, BoardCard, BoardTarget, BoardTiming};

pub fn rule(g: &Game, source: Uid) -> Option<&'static BoardTarget> {
    definition(g.piece(source)?.id)?.board_target
}

/// Only installed, active sources can respond to the run that just ended.
/// A later install cannot open a retroactive response.
pub(crate) fn responses(g: &Game, server: &str) -> Vec<Uid> {
    super::active(g)
        .filter(|p| matches!(definition(p.id).and_then(|d| d.board_target).map(|r| r.timing), Some(BoardTiming::Response(site)) if site == server))
        .map(|p| p.uid)
        .collect()
}

fn matches(g: &Game, source: Uid, rule: &BoardTarget, p: &Piece) -> bool {
    let timely = match rule.timing {
        BoardTiming::Any => true,
        BoardTiming::ThisTurn(server) => {
            g.run.is_none() && g.successful.servers().iter().any(|s| s == server)
        }
        BoardTiming::Response(_) => {
            g.run.is_none() && g.runner_state.run_responses.contains(&source)
        }
    };
    if p.id.card().side != rule.side || !timely {
        return false;
    }
    if matches!(rule.action, Mode::RehostNonAi { .. })
        && (g.piece(source).and_then(|q| q.host) == Some(p.uid) || g.is_ai(p))
    {
        return false;
    }
    if matches!(rule.action, Mode::BuyTrash)
        && !g
            .trash_cost(p)
            .is_some_and(|n| n <= pay::ability(g, source))
    {
        return false;
    }
    if matches!(rule.action, Mode::PayToDerezRecentIce)
        && (!p.rezzed
            || !g.runner_state.ice_rezzed_this_turn.contains(&p.uid)
            || p.id.card().cost.unwrap_or(0) > pay::ability(g, source))
    {
        return false;
    }
    let visible = rule.side == Runner || p.rezzed || p.faceup;
    let remote = rule.side == Side::Corp
        && g.servers
            .iter()
            .any(|s| !run::central(&s.id) && s.ice.iter().chain(&s.root).any(|q| q.uid == p.uid));
    (rule.filter)(BoardCard {
        print: visible.then_some(p.id),
        ice: p.id.card().kind == Kind::Ice,
        remote,
        rezzed: p.rezzed,
        faceup: p.faceup,
    })
}

fn cards(g: &Game, source: Uid) -> impl Iterator<Item = &Piece> {
    let rule = rule(g, source);
    g.rig
        .iter()
        .chain(g.corp_targets())
        .filter(move |p| rule.is_some_and(|rule| matches(g, source, rule, p)))
}

/// An authored rig can include both ordinary installs and rehosted copies.
/// Apply the same eligibility and capacity checks without charging again.
pub(crate) fn can_attach(g: &Game, source: &Piece, host: &Piece) -> bool {
    source.id.card().side == Runner
        && host.id.card().side == Runner
        && source.faceup
        && host.faceup
        && source.uid != host.uid
        && (super::program_hosts::placement(g, source, host).is_some()
            || definition(source.id)
                .and_then(|d| d.board_target)
                .is_some_and(|r| {
                    matches!(r.action, Mode::RehostNonAi { .. }) && matches(g, source.uid, r, host)
                }))
}

pub(crate) fn available(g: &Game, source: Uid) -> bool {
    cards(g, source).next().is_some()
}

pub(super) fn start(g: &mut Game, source: Uid) -> Result<()> {
    if available(g, source) {
        interrupt(g, Pending::BoardTarget { source })
    } else {
        Ok(())
    }
}

pub(super) fn options(g: &Game, source: Uid, out: &mut Vec<Action>) {
    out.extend(cards(g, source).map(|p| Action::Runner(Choice::Pick(p.uid))));
    if rule(g, source).is_some_and(|r| matches!(r.action, Mode::RehostNonAi { optional: true })) {
        out.push(Action::Runner(Choice::Pass));
    }
}

pub(super) fn apply(g: &mut Game, source: Uid, choice: &Choice) -> Result<()> {
    if matches!(choice, Choice::Pass)
        && rule(g, source).is_some_and(|r| matches!(r.action, Mode::RehostNonAi { optional: true }))
    {
        return finish(g);
    }
    let Choice::Pick(uid) = *choice else {
        return Err(INVALID);
    };
    let target = cards(g, source).find(|p| p.uid == uid).ok_or(INVALID)?;
    let rule = rule(g, source).ok_or(INVALID)?;
    let fee = g.trash_cost(target);
    let target_is_event = target.id.card().kind == Kind::Event;
    let price = target.id.card().cost.unwrap_or(0);
    finish(g)?;
    match rule.action {
        Mode::RehostNonAi { .. } => {
            let old = g.piece(source).and_then(|p| p.host);
            g.piece_mut(source).ok_or(INVALID)?.host = Some(uid);
            if let Some(old) = old {
                g.expire_pump(old);
            }
        }
        Mode::RemoveForNonVirus => {
            g.remove_from_game(uid)?;
            super::stack::start(
                g,
                source,
                trace7_cards::selection::StackChoice::Program {
                    virus: false,
                    discount: price,
                },
            )?;
        }
        Mode::PayToDerezRecentIce => {
            g.effects(Runner, source, &[Effect::DerezTarget(uid)])?;
            if price > 0 {
                pay::ability_pay(g, source, price)?;
            }
        }
        Mode::TurnFaceup => {
            // Turning an installed card faceup is not a new install.
            let targets = if target_is_event {
                vec![uid]
            } else {
                super::install::conflicts(g, g.piece(uid).ok_or(INVALID)?)
                    .map(|p| p.uid)
                    .collect()
            };
            g.piece_mut(uid).ok_or(INVALID)?.faceup = true;
            for victim in targets {
                g.trash(victim)?;
            }
        }
        Mode::Blank => g.runner_state.muted.push((uid, g.serial)),
        Mode::TaxRez(n) => g.runner_state.extra_rez.push((uid, g.serial, n)),
        Mode::ReturnToHq => {
            g.return_to_hand(uid)?;
        }
        Mode::Trash => g.trash_by(Runner, uid)?,
        Mode::Derez => g.derez_by(Runner, uid)?,
        Mode::TrashToDerez => {
            g.effects(Runner, source, &[Effect::DerezTarget(uid)])?;
            g.trash_as_cost(source)?;
        }
        Mode::BuyTrash => {
            g.effects(
                Runner,
                source,
                &[Effect::TrashSourceAsCost, Effect::TrashChosen(uid)],
            )?;
            let price = fee.ok_or(INVALID)?;
            if price > 0 {
                pay::ability_pay(g, source, price)?;
            }
        }
    }
    Ok(())
}
