//! Installed targets are discovered and rechecked through the same rule.
//! A facedown Corp print never reaches a card predicate.
use super::{
    Action, Choice, Effect, Game, INVALID, Pending, Result, Runner, Uid, definition, finish,
    interrupt,
};
use crate::{Kind, Piece, Side, Source, effects::Task, pay, run};
use serde::{Deserialize, Serialize};
use trace7_cards::selection::{BoardAction as Mode, BoardCard, BoardTarget, BoardTiming};

pub fn rule(g: &Game, source: Uid) -> Option<&'static BoardTarget> {
    definition(g.piece(source)?.id)?.board_target
}

/// The effect survives its source. The print supplies the instruction
/// and its live filter. The paid amount fixes X, never a new debit.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Paid {
    print: crate::PrintId,
    amount: i16,
}

impl Paid {
    fn rule(self) -> Option<&'static BoardTarget> {
        definition(self.print)?.board_target
    }

    fn resolve(self, g: &mut Game, uid: Uid) -> Result<()> {
        match self.rule().ok_or(INVALID)?.action {
            Mode::BuyTrash => g.trash_by(Runner, uid),
            Mode::PayToDerezRecentIce | Mode::TrashToDerez => g.derez_by(Runner, uid),
            _ => Err(INVALID),
        }
    }

    /// CR 9.5.7. The early pick supplied the amount and a shortcut.
    /// Announce that copy only if its installation still qualifies.
    pub(crate) fn announce(
        self,
        g: &mut Game,
        source: Uid,
        intended: Option<Source>,
    ) -> Result<()> {
        if let Some(target) = intended
            && selected(g, source, target.uid, Some(self))
                .is_some_and(|t| Source::from(t.card) == target)
        {
            return self.resolve(g, target.uid);
        }
        if cards(g, source, Some(self)).next().is_some() {
            interrupt(
                g,
                Pending::BoardTarget {
                    source,
                    paid: Some(self),
                },
            )?;
        }
        Ok(())
    }
}

pub(super) fn pay(g: &mut Game, source: Uid, amount: i16, intended: Option<Source>) -> Result<()> {
    let paid = Paid {
        print: g.ability_print(g.piece(source).ok_or(INVALID)?),
        amount,
    };
    let action = paid.rule().ok_or(INVALID)?.action;
    g.queue.push(Task::AnnounceBoardTarget {
        source,
        paid,
        intended,
    });
    if matches!(action, Mode::BuyTrash) {
        let _ = g.begin_cost_group();
    }
    if amount > 0 {
        pay::ability_pay(g, source, amount)?;
    }
    if matches!(action, Mode::BuyTrash | Mode::TrashToDerez) {
        g.trash_for_ability(source)?;
    }
    Ok(())
}

pub fn pending_rule(g: &Game, source: Uid, paid: Option<Paid>) -> Option<&'static BoardTarget> {
    match paid {
        Some(paid) => paid.rule(),
        None => rule(g, source),
    }
}

/// Only installed, active sources can respond to the run that just ended.
/// A later install cannot open a retroactive response.
pub(crate) fn responses(g: &Game, server: &str) -> Vec<Uid> {
    super::active(g)
        .filter(|p| matches!(definition(p.id).and_then(|d| d.board_target).map(|r| r.timing), Some(BoardTiming::Response(site)) if site == server))
        .map(|p| p.uid)
        .collect()
}

/// A board selection buys an effect on this copy. Its credit cost is an
/// ability payment even when the amount comes from a trash or rez price.
struct Target<'g> {
    card: &'g Piece,
    action: Mode,
    credits: i16,
}

fn quote<'g>(
    g: &Game,
    source: Uid,
    rule: &BoardTarget,
    p: &'g Piece,
    paid: Option<Paid>,
) -> Option<Target<'g>> {
    let timely = paid.is_some()
        || match rule.timing {
            BoardTiming::Any => true,
            BoardTiming::ThisTurn(server) => {
                g.run.is_none() && g.successful.servers().iter().any(|s| s == server)
            }
            BoardTiming::Response(_) => {
                g.run.is_none() && g.runner_state.run_responses.contains(&source)
            }
        };
    if p.id.card().side != rule.side || !timely {
        return None;
    }
    if matches!(rule.action, Mode::RehostNonAi { .. })
        && (g.piece(source).and_then(|q| q.host) == Some(p.uid) || g.is_ai(p))
    {
        return None;
    }
    let visible = rule.side == Runner || p.rezzed || p.faceup;
    let remote = rule.side == Side::Corp
        && g.servers
            .iter()
            .any(|s| !run::central(&s.id) && s.ice.iter().chain(&s.root).any(|q| q.uid == p.uid));
    if !(rule.filter)(BoardCard {
        print: visible.then_some(p.id),
        ice: p.id.card().kind == Kind::Ice,
        remote,
        rezzed: p.rezzed,
        faceup: p.faceup,
    }) {
        return None;
    }
    let credits = match rule.action {
        Mode::BuyTrash => g.trash_cost(p)?,
        Mode::PayToDerezRecentIce => {
            if !p.rezzed || !g.runner_state.ice_rezzed_this_turn.contains(&p.uid) {
                return None;
            }
            p.id.card().cost.unwrap_or(0)
        }
        _ => 0,
    };
    match paid {
        Some(paid) if paid.amount != credits => return None,
        None if credits > 0 && credits > pay::ability(g, source) => return None,
        _ => {}
    }
    Some(Target {
        card: p,
        action: rule.action,
        credits,
    })
}

fn cards(g: &Game, source: Uid, paid: Option<Paid>) -> impl Iterator<Item = Target<'_>> {
    let rule = pending_rule(g, source, paid);
    g.rig
        .iter()
        .chain(g.corp_targets())
        .filter_map(move |p| quote(g, source, rule?, p, paid))
}

fn selected(g: &Game, source: Uid, uid: Uid, paid: Option<Paid>) -> Option<Target<'_>> {
    let card = g.installed().find(|p| p.uid == uid)?;
    quote(g, source, pending_rule(g, source, paid)?, card, paid)
}

pub(super) fn payment(g: &Game, source: Uid, uid: Uid) -> Option<(Uid, i16)> {
    let credits = selected(g, source, uid, None)?.credits;
    (credits > 0).then_some((source, credits))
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
                    matches!(r.action, Mode::RehostNonAi { .. })
                        && quote(g, source.uid, r, host, None).is_some()
                }))
}

pub(crate) fn available(g: &Game, source: Uid) -> bool {
    cards(g, source, None).next().is_some()
}

pub(super) fn start(g: &mut Game, source: Uid) -> Result<()> {
    if available(g, source) {
        interrupt(g, Pending::BoardTarget { source, paid: None })
    } else {
        Ok(())
    }
}

pub(super) fn options(g: &Game, source: Uid, paid: Option<Paid>, out: &mut Vec<Action>) {
    out.extend(cards(g, source, paid).map(|target| Action::Runner(Choice::Pick(target.card.uid))));
    if paid.is_none()
        && rule(g, source).is_some_and(|r| matches!(r.action, Mode::RehostNonAi { optional: true }))
    {
        out.push(Action::Runner(Choice::Pass));
    }
}

pub(super) fn apply(g: &mut Game, source: Uid, paid: Option<Paid>, choice: &Choice) -> Result<()> {
    if paid.is_none()
        && matches!(choice, Choice::Pass)
        && rule(g, source).is_some_and(|r| matches!(r.action, Mode::RehostNonAi { optional: true }))
    {
        return finish(g);
    }
    let Choice::Pick(uid) = *choice else {
        return Err(INVALID);
    };
    let Target {
        card,
        action,
        credits,
    } = selected(g, source, uid, paid).ok_or(INVALID)?;
    let intended = Source::from(card);
    let printed = card.id.card();
    finish(g)?;
    if let Some(paid) = paid {
        return paid.resolve(g, uid);
    }
    if super::WRITE_PAID_INSTRUCTIONS
        && matches!(
            action,
            Mode::BuyTrash | Mode::PayToDerezRecentIce | Mode::TrashToDerez
        )
    {
        // Older unresolved Maxwell prompts have no paid marker. The pick
        // still owes the original [trash] and can express intent once.
        return pay(g, source, credits, Some(intended));
    }
    match action {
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
                    discount: printed.cost.unwrap_or(0),
                },
            )?;
        }
        Mode::PayToDerezRecentIce => {
            g.effects(Runner, source, &[Effect::DerezTarget(uid)])?;
        }
        Mode::TurnFaceup => {
            // Turning an installed card faceup is not a new install.
            let targets = if printed.kind == Kind::Event {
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
            g.trash_for_ability(source)?;
        }
        Mode::BuyTrash => {
            // X and the printed [trash] form one trigger cost. Keep the
            // chosen effect below the whole payment window.
            g.effects(Runner, source, &[Effect::TrashChosen(uid)])?;
            let _ = g.begin_cost_group();
            pay::ability_pay(g, source, credits)?;
            return g.trash_for_ability(source);
        }
    }
    // The effect waits below any payment reactions on the same stack.
    if credits > 0 {
        pay::ability_pay(g, source, credits)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, restore, table};

    #[test]
    fn the_operative_pays_x_and_trashes_itself_before_either_observer_resolves() {
        let mut g = table();
        g.phase = crate::Phase::Response;
        g.manual_funding[Runner as usize] = true;
        let uid = install(&mut g, "political_operative");
        let asset = install(&mut g, "pad_campaign");
        let trader = install(&mut g, "tech_trader");
        let twin = install(&mut g, "the_twinning");
        let bank = install(&mut g, "net_mercur");
        g.piece_mut(bank).unwrap().credits = 1;
        let credits = g.runner.credits;
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        g.apply(Action::Runner(Choice::Pick(asset))).unwrap();
        let mut g = restore(&g);
        g.apply(Action::Funding(1)).unwrap();
        assert_eq!(g.runner.credits, credits - 3);
        assert_eq!(g.piece(bank).unwrap().credits, 0);
        assert!(g.runner.discard.iter().any(|p| p.uid == uid));
        assert!(g.piece(asset).unwrap().rezzed);
        assert_eq!(g.piece(twin).unwrap().power, 0);
        for first in [trader, twin] {
            let mut paid = restore(&g);
            paid.apply(Action::Runner(Choice::Order(first))).unwrap();
            assert!(paid.corp.discard.iter().any(|p| p.uid == asset));
            assert_eq!(paid.runner.credits, credits - 2);
            assert_eq!(paid.piece(twin).unwrap().power, 1);
        }
    }

    #[test]
    fn board_payment_rechecks_the_selected_copy_before_allocating_ability_credits() {
        for (ability, target, cost) in [
            ("political_operative", "pad_campaign", 3),
            ("rubicon_switch", "ice_wall", 1),
        ] {
            let mut g = table();
            g.manual_funding[Runner as usize] = true;
            let source = install(&mut g, ability);
            let uid = install(&mut g, target);
            let trash = ability == "political_operative";
            if trash {
                g.phase = crate::Phase::Response;
                // Pay the modified trash price, using ability credits.
                install(&mut g, "skulljack");
            } else {
                // Pay the printed rez price, ignoring the temporary increase.
                g.runner_state.ice_rezzed_this_turn.push(uid);
                g.runner_state.extra_rez.push((uid, g.serial, 2));
            }
            let activate = Action::Ability {
                uid: source,
                index: 0,
            };
            let pick = Action::Runner(Choice::Pick(uid));
            g.runner.credits = cost - 1;
            assert!(!g.actions().contains(&activate));
            let bank = install(&mut g, "net_mercur");
            g.piece_mut(bank).unwrap().credits = 1;
            let mut exact = g.clone();
            exact.apply(activate.clone()).unwrap();
            exact.apply(pick.clone()).unwrap();
            assert!(exact.funding.is_none());
            assert_eq!(exact.runner.credits, 0);
            assert_eq!(exact.piece(bank).unwrap().credits, 0);

            g.runner.credits = cost;
            g.apply(activate).unwrap();
            g.apply(pick).unwrap();
            assert_eq!(g.funding.as_ref().unwrap().cost, cost);
            assert!(crate::view::view(&g, Side::Corp, &[])["funding"].is_null());
            let mut stale = restore(&g);
            if trash {
                stale.piece_mut(uid).unwrap().rezzed = false;
            } else {
                stale.runner_state.ice_rezzed_this_turn.clear();
            }
            assert!(pay::validate_commitment(&stale).is_err());
            assert!(stale.apply(Action::Funding(1)).is_err());
            assert_eq!(stale.runner.credits, cost);
            assert_eq!(stale.piece(bank).unwrap().credits, 1);
            assert!(stale.rig.iter().any(|p| p.uid == source));

            for mut paid in [g.clone(), restore(&g)] {
                paid.apply(Action::Funding(1)).unwrap();
                assert_eq!(paid.runner.credits, 1);
                assert_eq!(paid.piece(bank).unwrap().credits, 0);
                assert_eq!(paid.runner.discard.iter().any(|p| p.uid == source), trash);
                assert_eq!(paid.corp.discard.iter().any(|p| p.uid == uid), trash);
                assert!(!paid.piece(uid).unwrap().rezzed);
                assert!(paid.apply(Action::Funding(1)).is_err());
            }
        }
    }
}
