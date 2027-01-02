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

/// Capture how this pass arose, before queuing either seat's reactions.
/// Bypassing still encounters the ice. A replacement or an unrezzed
/// approach has no encounter, even if this installation was met earlier.
#[derive(Clone, Copy)]
pub(crate) enum Passage {
    Encountered(Uid),
    Unencountered(Uid),
}

impl Passage {
    pub(crate) fn ice(self) -> Uid {
        match self {
            Self::Encountered(ice) | Self::Unencountered(ice) => ice,
        }
    }

    pub(crate) fn encountered(self) -> bool {
        matches!(self, Self::Encountered(_))
    }
}

fn installed(g: &Game, uid: Uid) -> Option<&Piece> {
    g.servers.iter().flat_map(|s| &s.ice).find(|p| p.uid == uid)
}

// Copycat resumes from the chosen copy's position protecting a server.
fn copies(g: &Game, ice: Uid) -> impl Iterator<Item = Uid> + '_ {
    let id = g.piece(ice).map(|p| p.id);
    g.servers
        .iter()
        .flat_map(|s| &s.ice)
        .filter(move |q| q.uid != ice && q.rezzed && Some(q.id) == id)
        .map(|q| q.uid)
}

impl Game {
    /// CR 6.9.4a. Capture the whole Corp window before any swaps or nested
    /// encounters. An instruction about passing *all* ice has no target,
    /// unlike an instruction about passing this particular copy.
    pub(crate) fn pass_ice_reactions(&mut self, pass: Passage) -> Result<()> {
        use crate::triggers::CorpInstruction;
        use Event::*;

        let ice = pass.ice();
        let Some((site, passed)) = self
            .servers
            .iter()
            .find_map(|s| s.ice.iter().find(|p| p.uid == ice).map(|p| (s, p)))
        else {
            return Ok(());
        };
        let run = super::active(self)?;
        let mut remaining = Vec::new();
        let mut observe = |card: &Piece, event| {
            if let Some(t) = self.instruction_on(card, event, passed) {
                remaining.push(t.for_target(ice, None));
            }
        };
        if passed.rezzed {
            observe(passed, PassedIce);
            // Only the current encounter's break history counts.
            let encounter = pass.encountered().then_some(run);
            if encounter.is_some_and(|r| r.fully_broken()) {
                observe(passed, PassedFullyBroken);
            }
            // This condition concerns the printed subroutine, which can
            // move behind a granted prefix. It does not require a full break.
            if let Some(encounter) = encounter
                && !encounter.subs.iter().any(|row| {
                    matches!(row.origin, super::RowOrigin::Printed(_))
                        && row.broken
                        && row
                            .by
                            .and_then(|uid| self.piece(uid))
                            .is_some_and(|p| p.id.card().has_subtype("decoder"))
                })
            {
                observe(passed, PassedWithoutDecoder);
            }
        }
        for p in site.non_ice().filter(|p| p.rezzed) {
            if passed.rezzed {
                observe(p, PassedHere);
            }
            observe(p, PassedIceHere);
        }
        let by_type = passed.rezzed || pass.encountered() && run.bypassed == Some(ice);
        if by_type {
            for p in self.corp_agenda_text() {
                if p.used != Some(self.serial)
                    && crate::definition(self.ability_print(p)).is_some_and(|d| {
                        d.modifiers.iter().any(|m| {
                            matches!(m,
                            trace7_cards::Modifier::FirstPassOf(kinds)
                            if kinds.iter().any(|kind| self.ice_has_type(passed, kind)))
                        })
                    })
                {
                    observe(p, FirstPassOfSubtype);
                }
            }
        }
        for p in self.operations_on(ice) {
            observe(p, HostPassed);
        }
        if run.position == 1 {
            remaining.extend(
                self.attacked_root_observers(PassedAllIceHere)
                    .map(|p| CorpInstruction::new(p.uid, PassedAllIceHere)),
            );
        }
        if by_type
            && crate::corp_extra::pass_discount(self)
                .is_some_and(|(kind, _)| self.ice_has_type(passed, kind))
            && let Some(uid) =
                self.claim_identity_occurrence(Corp, FirstMatchingIcePassed, Some(ice))
        {
            remaining.insert(
                0,
                CorpInstruction::new(uid, FirstMatchingIcePassed).for_target(ice, None),
            );
        }
        self.queue_instructions(PassedIce, None, remaining);
        Ok(())
    }
}

pub(super) fn notify(g: &mut Game, pass: Passage) -> Result<()> {
    let ice = pass.ice();
    let Some(p) = installed(g, ice) else {
        return Ok(());
    };
    let rezzed = p.rezzed;
    let event = if !rezzed {
        Some(Event::PassedUnrezzed)
    } else if copies(g, ice).next().is_some() {
        Some(Event::PassedWithRezzedCopy)
    } else {
        None
    };
    let first_broken_outer = g.run.as_ref().is_some_and(|run| {
        pass.encountered()
            && run.bypassed != Some(ice)
            && run.fully_broken()
            && g.server(&run.server)
                .and_then(|s| s.ice.last())
                .is_some_and(|p| p.uid == ice)
    }) && g.runner_state.this_turn.broke_outer.replace(g.serial)
        != Some(g.serial);
    runner::passed_ice(g, pass, event, first_broken_outer)
}

pub(crate) fn quote(g: &Game, ice: Uid) -> Option<i16> {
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

pub(crate) fn queue_reapproach(g: &mut Game, source: Uid, ice: Uid) -> Result<()> {
    g.queue_on_installation(source, ice, |ice| Effect::OnPass {
        ice,
        offer: Reapproach,
    })
}

pub(crate) fn begin(
    g: &mut Game,
    owner: crate::Side,
    source: Uid,
    ice: Uid,
    offer: Passing,
) -> Result<()> {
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
            return super::reroute::repeat_and_offer(g, owner, source, ice);
        }
        SwapOnce => {
            let serial = g.serial;
            let Some(p) = g.rig.iter_mut().find(|p| p.uid == source) else {
                return Ok(());
            };
            p.used = Some(serial);
            if g.ice_swap_choices(crate::Side::Runner, Some(ice))
                .next()
                .is_none()
            {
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
    g.ask(side, owner, source, Effect::OnPass { ice, offer })
}

pub(crate) fn options(g: &Game, ice: Uid, offer: Passing, out: &mut Vec<Action>) {
    if offer == TrashToReapproach {
        out.extend(at_depth(g).map(Action::Select));
        out.push(Action::Answer(false));
    } else if offer == SwapOnce {
        out.extend(
            g.ice_swap_choices(crate::Side::Runner, Some(ice))
                .map(Action::Select),
        );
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
            queue_reapproach(g, source, target)?;
            g.trash_as_cost(source)
        }
        (
            SwapOnce | MillForFired | TrashForCopy | TrashToForceRez | TrashToReapproach,
            Action::Answer(false),
        ) => Ok(()),
        (SwapOnce, Action::Select(uid))
            if g.ice_swap_choices(crate::Side::Runner, Some(ice))
                .any(|q| q == uid) =>
        {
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
