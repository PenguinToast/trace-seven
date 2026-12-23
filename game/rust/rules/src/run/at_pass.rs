//! Reactions to a passed piece of ice. Freeze the subject, but compute
//! the legal destinations and rez quote only after the trash cost resolves.
use super::current;
use crate::{
    Action, Effect, Event, Game, Piece, Result,
    Side::{Corp, Runner},
    Uid, runner,
};
use trace7_cards::selection::Passing::{self, *};

const INVALID: &str = "No longer passing that ice";

fn installed(g: &Game, uid: Uid) -> Option<&Piece> {
    g.servers.iter().flat_map(|s| &s.ice).find(|p| p.uid == uid)
}

fn copies(g: &Game, ice: Uid) -> impl Iterator<Item = Uid> + '_ {
    let id = g.piece(ice).map(|p| p.id);
    g.servers
        .iter()
        .flat_map(|s| &s.ice)
        .filter(move |q| q.uid != ice && q.rezzed && Some(q.id) == id)
        .map(|q| q.uid)
}

pub(super) fn notify(g: &mut Game, ice: Uid) -> Result<()> {
    let Some(p) = installed(g, ice) else {
        return Ok(());
    };
    let rezzed = p.rezzed;
    if rezzed || g.run.as_ref().is_some_and(|r| r.bypassed == Some(ice)) {
        let identity =
            crate::corp_extra::pass_discount(g).is_some_and(|(kind, _)| g.ice_has_type(p, kind));
        let scored = g
            .corp
            .scored
            .iter()
            .filter(|q| {
                q.used != Some(g.serial)
                    && g.matches_trigger(q, Event::FirstPassOfSubtype)
                    && crate::definition(q.id).is_some_and(|d| {
                        d.modifiers.iter().any(|m| {
                            matches!(m, trace7_cards::Modifier::FirstPassOf(kinds)
                    if kinds.iter().any(|kind| g.ice_has_type(p, kind)))
                        })
                    })
            })
            .map(|q| q.uid)
            .collect();
        if identity {
            g.first_identity_trigger(Event::FirstMatchingIcePassed, Some(ice))?;
        }
        g.order_triggers_on(Event::FirstPassOfSubtype, Some(ice), scored, Vec::new())?;
    }
    let event = if !rezzed {
        Some(Event::PassedUnrezzed)
    } else if copies(g, ice).next().is_some() {
        Some(Event::PassedWithRezzedCopy)
    } else {
        None
    };
    let first_broken_outer = g.run.as_ref().is_some_and(|run| {
        run.last_encountered == Some(ice)
            && run.bypassed != Some(ice)
            && !run.subs.is_empty()
            && run.subs.iter().all(|s| s.broken)
            && g.server(&run.server)
                .and_then(|s| s.ice.last())
                .is_some_and(|p| p.uid == ice)
    }) && g.runner_state.broke_outer.replace(g.serial) != Some(g.serial);
    runner::passed_ice(g, ice, event, first_broken_outer)
}

fn quote(g: &Game, ice: Uid) -> Option<i16> {
    let mut offers = Vec::new();
    g.rez_options(&mut offers, Some(ice));
    offers.into_iter().find_map(|a| match a {
        Action::Rez { uid, cost } if uid == ice => Some(cost),
        _ => None,
    })
}

fn at_depth(g: &Game) -> impl Iterator<Item = Uid> + '_ {
    let index = g.run.as_ref().and_then(|run| run.position.checked_sub(1));
    g.servers
        .iter()
        .filter(|s| super::central(&s.id))
        .filter_map(move |s| s.ice.get(index?).map(|card| card.uid))
}

pub(crate) fn central_at_depth(g: &Game, ice: Uid) -> bool {
    installed(g, ice).is_some_and(|p| p.rezzed) && at_depth(g).next().is_some()
}

pub(crate) fn begin(g: &mut Game, source: Uid, ice: Uid, offer: Passing) -> Result<()> {
    let side = match offer {
        TrashToReapproach
            if at_depth(g).next().is_none() || !g.rig.iter().any(|p| p.uid == source) =>
        {
            return Ok(());
        }
        Reapproach => {
            let Some(site) = g
                .servers
                .iter()
                .find(|s| s.ice.iter().any(|p| p.uid == ice))
            else {
                return Ok(());
            };
            let destination = site.id.clone();
            current(g)?.server = destination;
            return super::reroute::repeat(g, source, ice, false);
        }
        SwapOnce => {
            let serial = g.serial;
            let Some(p) = g.rig.iter_mut().find(|p| p.uid == source) else {
                return Ok(());
            };
            p.used = Some(serial);
            if installed(g, ice).is_none() || other_ice(g, ice).next().is_none() {
                return Ok(());
            }
            Runner
        }
        MillForFired if g.runner.deck.is_empty() => return Ok(()),
        TrashRd(count) => {
            for _ in 0..count {
                let Some(p) = g.corp.deck.first() else { break };
                g.trash_installed(Some(Runner), p.uid)?;
            }
            return Ok(());
        }
        FollowCopy if copies(g, ice).next().is_none() => return Ok(()),
        RezOrReturn => {
            if installed(g, ice).is_none_or(|p| p.rezzed) {
                return Ok(());
            }
            if quote(g, ice).is_none() {
                return g.return_to_hand(ice).map(|_| ());
            }
            Corp
        }
        TrashForCopy | TrashToForceRez if !g.rig.iter().any(|p| p.uid == source) => return Ok(()),
        _ => Runner,
    };
    g.ask(side, Runner, source, Effect::OnPass { ice, offer })
}

fn other_ice(g: &Game, ice: Uid) -> impl Iterator<Item = Uid> + '_ {
    g.servers
        .iter()
        .flat_map(|s| &s.ice)
        .filter(move |p| p.uid != ice)
        .map(|p| p.uid)
}

pub(crate) fn options(g: &Game, ice: Uid, offer: Passing, out: &mut Vec<Action>) {
    if offer == TrashToReapproach {
        out.extend(at_depth(g).map(Action::Select));
        out.push(Action::Answer(false));
    } else if offer == SwapOnce {
        out.extend(other_ice(g, ice).map(Action::Select));
        out.push(Action::Answer(false));
    } else if offer == FollowCopy {
        out.extend(copies(g, ice).map(Action::Select));
    } else {
        out.extend([Action::Answer(true), Action::Answer(false)]);
    }
}

pub(crate) fn answer(
    g: &mut Game,
    source: Uid,
    ice: Uid,
    offer: Passing,
    action: Action,
) -> Result<()> {
    match (offer, action) {
        (TrashToReapproach, Action::Select(target)) if at_depth(g).any(|id| id == target) => {
            g.effects(
                Runner,
                source,
                &[Effect::OnPass {
                    ice: target,
                    offer: Reapproach,
                }],
            )?;
            g.trash_as_cost(source)
        }
        (
            SwapOnce | MillForFired | TrashForCopy | TrashToForceRez | TrashToReapproach,
            Action::Answer(false),
        ) => Ok(()),
        (SwapOnce, Action::Select(uid)) if other_ice(g, ice).any(|q| q == uid) => {
            runner::swap_ice(g, crate::Side::Runner, ice, uid)
        }
        (MillForFired, Action::Answer(true)) => {
            let top = g.runner.deck.first().ok_or(INVALID)?.uid;
            let amount = current(g)?.subs.iter().filter(|row| row.fired).count();
            if amount > 0 {
                let offer = TrashRd(u16::try_from(amount).map_err(|_| INVALID)?);
                g.effects(Runner, source, &[Effect::OnPass { ice, offer }])?;
            }
            g.trash_as_cost(top)
        }
        (TrashForCopy | TrashToForceRez, Action::Answer(true)) => {
            let next = if offer == TrashForCopy {
                FollowCopy
            } else {
                RezOrReturn
            };
            g.effects(Runner, source, &[Effect::OnPass { ice, offer: next }])?;
            g.trash_as_cost(source)
        }
        (RezOrReturn, Action::Answer(true)) => {
            let price = quote(g, ice).ok_or(INVALID)?;
            g.begin_rez(ice, price)
        }
        (RezOrReturn, Action::Answer(false)) => g.return_to_hand(ice).map(|_| ()),
        (FollowCopy, Action::Select(uid)) if copies(g, ice).any(|other| other == uid) => {
            let (server, position) = g
                .servers
                .iter()
                .find_map(|s| {
                    s.ice
                        .iter()
                        .position(|p| p.uid == uid)
                        .map(|index| (s.id.clone(), index + 1))
                })
                .ok_or(INVALID)?;
            // Movement still owes the inward step. No second pass occurs.
            let r = current(g)?;
            r.server = server;
            r.position = position;
            r.ice = Some(uid);
            r.bypassed = None;
            r.subs.clear();
            Ok(())
        }
        _ => Err(INVALID),
    }
}
