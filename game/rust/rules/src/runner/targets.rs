//! Installed targets are discovered and rechecked through the same rule.
//! A facedown Corp print never reaches a card predicate.
use super::{
    Action, Choice, Game, INVALID, Pending, Result, Runner, Uid, definition, finish, interrupt,
};
use crate::{Kind, Piece, Side, Source, effects::Task, pay, run};
use serde::{Deserialize, Serialize};
use trace7_cards::selection::{BoardAction as Mode, BoardCard, BoardTarget, BoardTiming};

pub fn rule(g: &Game, source: Uid) -> Option<&'static BoardTarget> {
    pending_rule(g, source, None)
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
        print: g.instruction_print(source).ok_or(INVALID)?,
        amount,
    };
    let action = paid.rule().ok_or(INVALID)?.action;
    g.queue.push(Task::AnnounceBoardTarget {
        source,
        paid,
        intended,
    });
    use crate::resolution::cost::{credits, optional};
    let sacrifice = matches!(action, Mode::BuyTrash | Mode::TrashToDerez).then_some(source);
    credits(amount, |g, n| pay::ability_pay(g, source, n))
        .and(optional(sacrifice, Game::trash_for_ability))
        .settle(g)
}

pub(crate) fn pending_print(g: &Game, source: Uid, paid: Option<Paid>) -> Option<crate::PrintId> {
    paid.map(|payment| payment.print)
        .or_else(|| g.instruction_print(source))
}

pub fn pending_rule(g: &Game, source: Uid, paid: Option<Paid>) -> Option<&'static BoardTarget> {
    definition(pending_print(g, source, paid)?)?.board_target
}

/// Only installed, active sources can respond to the run that just ended.
/// A later install cannot open a retroactive response.
pub(crate) fn responses(g: &Game, server: &str) -> Vec<Uid> {
    super::active(g)
        .filter(|p| matches!(g.ability_text(p).and_then(|d| d.board_target).map(|r| r.timing), Some(BoardTiming::Response(site)) if site == server))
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

/// The destination filter is also needed for a card already at that
/// destination. The timing and requirement to move belong to the action.
fn accepts_target(g: &Game, rule: &BoardTarget, p: &Piece) -> bool {
    if p.id.card().side != rule.side
        || matches!(rule.action, Mode::RehostNonAi { .. }) && g.is_ai(p)
    {
        return false;
    }
    let visible = rule.side == Runner || p.rezzed || p.faceup;
    let remote = rule.side == Side::Corp
        && g.servers
            .iter()
            .any(|s| !run::central(&s.id) && s.target_order().any(|q| q.uid == p.uid));
    (rule.filter)(BoardCard {
        print: visible.then_some(p.id),
        ice: p.id.card().kind == Kind::Ice,
        remote,
        rezzed: p.rezzed,
        faceup: p.faceup,
    })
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
                g.run.is_none() && g.this_turn.successful.servers().iter().any(|s| s == server)
            }
            BoardTiming::Response(_) => {
                g.run.is_none() && g.runner_state.run_responses.contains(&source)
            }
        };
    if !timely || !accepts_target(g, rule, p) {
        return None;
    }
    if matches!(rule.action, Mode::RehostNonAi { .. })
        && g.piece(source).and_then(|q| q.host) == Some(p.uid)
    {
        return None;
    }
    let credits = match rule.action {
        Mode::BuyTrash => g.trash_cost(p)?,
        Mode::PayToDerezRecentIce => {
            if !p.rezzed || !g.runner_state.this_turn.rezzed_ice.known().contains(&p.uid) {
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
        && (super::program_hosts::placement_after(g, source, host, Some(source.uid)).is_some()
            || g.ability_text(source)
                .and_then(|d| d.board_target)
                .is_some_and(|r| {
                    matches!(r.action, Mode::RehostNonAi { .. }) && accepts_target(g, r, host)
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
    match action {
        // Earlier Maxwell prompts still owe the cost. An early pick
        // supplies intent, including X for abilities with a variable cost.
        Mode::BuyTrash | Mode::PayToDerezRecentIce | Mode::TrashToDerez => {
            return pay(g, source, credits, Some(intended));
        }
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
        Mode::TaxRez(n) => g
            .runner_state
            .turn_effects
            .extra_rez
            .push((uid, g.serial, n)),
        Mode::ReturnToHq => {
            g.return_to_hand(uid)?;
        }
        Mode::Trash => g.trash_by(Runner, uid)?,
        Mode::Derez => g.derez_by(Runner, uid)?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terms::PickPurpose;
    use crate::test_support::{install, restore, table};

    #[test]
    fn an_installed_pick_describes_what_happens_to_the_target() {
        use PickPurpose::*;
        for (print, target, expected) in [
            ("gamedragon_pro", "gauss", Host),
            ("gebrselassie", "gauss", Host),
            ("rosetta_2_0", "gauss", RemoveFromGame),
            ("assimilator", "gauss", TurnFaceup),
            ("dr_lovegood", "gauss", Blank),
            ("cortez_chip", "ice_wall", TaxRez),
        ] {
            let mut g = table();
            let source = install(&mut g, print);
            let uid = install(&mut g, target);
            if expected == TurnFaceup {
                g.piece_mut(uid).unwrap().faceup = false;
            }
            start(&mut g, source).unwrap();
            let mut g = restore(&g);
            let actions = g.actions();
            let pick = Action::Runner(Choice::Pick(uid));
            let i = actions.iter().position(|a| a == &pick).unwrap();
            let offer = &g.observe(Runner, &actions).unwrap().offers[i];
            assert_eq!(offer.pick_purpose, Some(expected), "{print}");
            g.apply(pick).unwrap();
            match expected {
                Host => assert_eq!(g.piece(source).unwrap().host, Some(uid)),
                RemoveFromGame => assert!(g.runner.removed.iter().any(|p| p.uid == uid)),
                TurnFaceup => assert!(g.piece(uid).unwrap().faceup),
                Blank => assert!(g.suppressed(uid)),
                TaxRez => assert!(
                    g.runner_state
                        .turn_effects
                        .extra_rez
                        .contains(&(uid, g.serial, 2))
                ),
                _ => unreachable!(),
            }
        }
    }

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
    fn a_paid_trash_keeps_x_and_rechecks_the_intended_installation_after_reopen() {
        let mut g = table();
        g.phase = crate::Phase::Response;
        g.runner.identity.id = crate::id("armand_geist_walker_tech_lord").unwrap();
        install(&mut g, "the_class_act");
        let source = install(&mut g, "political_operative");
        let original = install(&mut g, "pad_campaign");
        let alternative = install(&mut g, "pad_campaign");
        let cheaper = install(&mut g, "adonis_campaign");
        let grip = g.runner.hand.len();
        let pick = |uid| Action::Runner(Choice::Pick(uid));
        g.runner.credits = 4;
        g.apply(Action::Ability {
            uid: source,
            index: 0,
        })
        .unwrap();
        g.apply(pick(original)).unwrap();
        assert_eq!(g.prompt.unwrap().effect, crate::Effect::BottomBeforeDraw(1));
        assert_eq!(g.runner.credits, 0);
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
        let answer = Action::Select(g.runner.deck[0].uid);

        let mut valid = restore(&g);
        valid.apply(answer.clone()).unwrap();
        assert!(valid.corp.discard.iter().any(|p| p.uid == original));
        assert!(valid.piece(alternative).unwrap().rezzed);

        let mut gone = restore(&g);
        gone.piece_mut(original).unwrap().rezzed = false;
        gone.piece_mut(alternative).unwrap().rezzed = false;
        gone.apply(answer.clone()).unwrap();
        assert!(gone.corp.discard.is_empty());
        assert!(gone.runner_pending.is_none());
        assert_eq!(gone.runner.credits, 0);

        for manual in [false, true] {
            for mut branch in [g.clone(), restore(&g)] {
                branch.manual_windows = [manual; 2];
                branch.piece_mut(original).unwrap().rezzed = false;
                branch.apply(answer.clone()).unwrap();
                assert!(branch.corp.discard.is_empty());
                assert_eq!(branch.actions(), [pick(alternative)]);
                assert!(crate::runner::ability_price(&branch, &pick(alternative)).is_none());
                let mut branch = restore(&branch);
                assert_eq!(
                    branch.selection_purpose(&pick(alternative)),
                    Some(PickPurpose::Trash)
                );
                branch.apply(pick(alternative)).unwrap();
                assert!(branch.corp.discard.iter().any(|p| p.uid == alternative));
                assert_eq!(branch.runner.credits, 0);
                assert_eq!(branch.runner.hand.len(), grip + 1);
            }
        }

        // Install the very same UID in a fresh slot. It can now be
        // chosen, but the previous shortcut must not choose it again.
        let mut replaced = restore(&g);
        let old = Source::from(replaced.piece(original).unwrap());
        replaced.return_to_hand(original).unwrap();
        let mut card = replaced.take(original).unwrap();
        card.rezzed = true;
        replaced.server_mut("hq").unwrap().root.push(card);
        assert_ne!(Source::from(replaced.piece(original).unwrap()), old);
        replaced.apply(answer.clone()).unwrap();
        assert!(replaced.actions().contains(&pick(original)));
        assert!(replaced.actions().contains(&pick(alternative)));
        assert!(!replaced.actions().contains(&pick(cheaper)));

        // A live price modifier admits a different card at exactly X.
        let mut taxed = restore(&g);
        install(&mut taxed, "encryption_protocol");
        taxed.apply(answer).unwrap();
        assert!(!taxed.actions().contains(&pick(original)));
        assert!(taxed.actions().contains(&pick(cheaper)));
        taxed.apply(pick(cheaper)).unwrap();
        assert_eq!(taxed.runner.credits, 0);
        assert!(taxed.corp.discard.iter().any(|p| p.uid == cheaper));
    }

    #[test]
    fn a_paid_derez_can_only_select_an_ice_rezzed_this_turn_at_the_original_x() {
        let mut g = table();
        let source = install(&mut g, "rubicon_switch");
        let first = install(&mut g, "ice_wall");
        let same = install(&mut g, "ice_wall");
        let costly = install(&mut g, "enigma");
        let untracked = install(&mut g, "ice_wall");
        for ice in [first, same, costly] {
            g.runner_state.this_turn.rezzed_ice.record(ice);
        }
        let twin = install(&mut g, "the_twinning");
        let net = install(&mut g, "net_mercur");
        g.piece_mut(net).unwrap().credits = 1;
        g.runner.credits = 0;
        // Isolate the cost checkpoint, then invalidate the intended ice.
        let intended = Source::from(g.piece(first).unwrap());
        pay(&mut g, source, 1, Some(intended)).unwrap();
        g.piece_mut(first).unwrap().rezzed = false;
        g.settle().unwrap();
        let pick = |uid| Action::Runner(Choice::Pick(uid));
        assert_eq!(g.actions(), [pick(same)]);
        let mut paid = restore(&g);
        assert_eq!(
            paid.selection_purpose(&pick(same)),
            Some(PickPurpose::Derez)
        );
        paid.apply(pick(same)).unwrap();
        assert!(!paid.piece(same).unwrap().rezzed);
        assert!(paid.piece(costly).unwrap().rezzed);
        assert!(paid.piece(untracked).unwrap().rezzed);
        assert_eq!(paid.piece(twin).unwrap().power, 1);
        assert_eq!(paid.piece(net).unwrap().credits, 0);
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
                g.runner_state.this_turn.rezzed_ice.record(uid);
                g.runner_state
                    .turn_effects
                    .extra_rez
                    .push((uid, g.serial, 2));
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
                stale.runner_state.this_turn.rezzed_ice = Default::default();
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
