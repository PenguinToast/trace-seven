//! Attachment to a program is independent of installation on ice. The
//! target must still exist when a replacement plan and payment commit.
use super::{Choice, INVALID, Result, finish, install, modifiers};
use super::{Pending, ask};
use crate::{Action, Side::Runner};
use crate::{Game, Kind, Piece, Uid, definition};
use trace7_cards::selection::{Program, ProgramArea as Area};
use trace7_cards::{Modifier, selection::ProgramHost};

pub(super) fn targets(g: &Game, filter: Program, from_grip: bool) -> impl Iterator<Item = &Piece> {
    let source = if from_grip { &g.runner.hand } else { &g.rig };
    source
        .iter()
        .filter(move |p| (from_grip || p.faceup) && filter.accepts(p.id))
}

pub(super) fn resolve(
    g: &mut Game,
    source: Uid,
    filter: Program,
    swap_cost: Option<i16>,
    choice: &Choice,
) -> Result<()> {
    let Choice::Pick(target) = *choice else {
        return Err(INVALID);
    };
    if !targets(g, filter, swap_cost.is_some()).any(|p| p.uid == target) {
        return Err(INVALID);
    }
    if let Some(price) = swap_cost {
        let host = g
            .rig
            .iter()
            .find(|p| p.uid == source && p.faceup)
            .ok_or(INVALID)?
            .host;
        crate::pay::ability_pay(g, source, price)?;
        g.return_to_hand(source)?;
        let mut incoming = g.take(target)?;
        incoming.faceup = true;
        incoming.host = host;
        g.runner_state.free_install = true;
        return install::begin(g, incoming, crate::Location::Hand);
    }
    if let Some(mut p) = g.leave_play(target)? {
        g.rotate(&mut p);
        p.faceup = false;
        g.runner.deck.insert(0, p);
    }
    finish(g)
}

pub(crate) fn rules(g: &Game, p: &Piece) -> Option<ProgramHost> {
    let host = p.host?;
    let parent = g.rig.iter().find(|q| q.uid == host && q.faceup)?;
    definition(parent.id)?.program_host
}

fn pile(g: &Game, area: Area) -> &[Piece] {
    match area {
        Area::Stack => &g.runner.deck,
        Area::Grip => &g.runner.hand,
        Area::Heap if !g.heap_locked() => &g.runner.discard,
        Area::Heap => &[],
    }
}

/// Quote against the actual destination. Programs requiring their own
/// ice host are installed through the usual target and memory choices.
pub fn proposed(g: &Game, source: Uid, p: &Piece) -> Option<Piece> {
    if p.id.card().kind != Kind::Program {
        return None;
    }
    let host = g.rig.iter().find(|q| q.uid == source && q.faceup)?;
    let rule = definition(host.id)?.program_host?;
    if !(rule.search?.accepts)(p.id) {
        return None;
    }
    let mut offered = p.clone();
    offered.faceup = true;
    if (rule.accepts)(p.id) {
        if g.rig.iter().filter(|q| q.host == Some(source)).count() >= rule.slots {
            return None;
        }
        offered.host = Some(source);
    }
    install::eligible(g, &offered).then_some(offered)
}

pub(super) fn search_options(g: &Game, source: Uid, area: Option<Area>, out: &mut Vec<Action>) {
    let Some(area) = area else {
        out.extend((0..Area::ALL.len()).map(|i| Action::Runner(Choice::Amount(i as i16))));
        return;
    };
    let mut candidates: Vec<_> = pile(g, area)
        .iter()
        .filter(|p| proposed(g, source, p).is_some())
        .collect();
    if area == Area::Stack {
        candidates.sort_by_key(|p| p.id.name());
    }
    out.extend(
        candidates
            .into_iter()
            .map(|p| Action::Runner(Choice::Pick(p.uid))),
    );
    if area == Area::Stack {
        out.push(Action::Runner(Choice::Pass));
    }
}

pub(super) fn search_resume(
    g: &mut Game,
    source: Uid,
    area: Option<Area>,
    choice: &Choice,
) -> Result<()> {
    match (area, choice) {
        (None, Choice::Amount(n)) => {
            let area = *Area::ALL.get(*n as usize).ok_or(INVALID)?;
            if area == Area::Stack {
                return super::search_stack(g, super::After::SearchHost(source));
            }
            if !pile(g, area)
                .iter()
                .any(|p| proposed(g, source, p).is_some())
            {
                return finish(g);
            }
            ask(
                g,
                Pending::HostFromPile {
                    source,
                    area: Some(area),
                },
            )
        }
        (Some(Area::Stack), Choice::Pass) => {
            g.shuffle(Runner);
            finish(g)
        }
        (Some(area), Choice::Pick(uid)) => {
            let p = pile(g, area)
                .iter()
                .find(|p| p.uid == *uid)
                .ok_or(INVALID)?;
            let host = proposed(g, source, p).ok_or(INVALID)?.host;
            // This search shuffles the complete stack, including the chosen
            // card, before removing the physical copy. The RNG stream and
            // public handles must advance exactly once for that full stack.
            if area == Area::Stack {
                g.shuffle(Runner);
            }
            if area == Area::Heap {
                g.runner_state.heap_install = Some(*uid);
            }
            let from = g.location_before_move(*uid);
            let mut target = g.take(*uid)?;
            target.faceup = true;
            target.host = host;
            install::begin(g, target, from)
        }
        _ => Err(INVALID),
    }
}

pub(super) fn requires_breaker(incoming: &Piece) -> bool {
    modifiers(incoming).iter().any(|m| {
        matches!(
            m,
            Modifier::AttachToBreaker | Modifier::AttachToNonAiBreaker
        )
    })
}

impl Game {
    pub(crate) fn is_ai(&self, p: &Piece) -> bool {
        p.id.card().has_subtype("ai")
            || self.rig.iter().any(|q| {
                q.faceup
                    && q.host == Some(p.uid)
                    && !self.suppressed(q.uid)
                    && modifiers(q).contains(&Modifier::GrantsAi)
            })
    }

    pub(crate) fn can_target_for_trash(
        &self,
        target: trace7_cards::ice::TrashTarget,
        p: &Piece,
    ) -> bool {
        match target {
            trace7_cards::ice::TrashTarget::AiProgram => {
                p.faceup && p.id.card().kind == Kind::Program && self.is_ai(p)
            }
            _ => target.accepts(p.id.card()),
        }
    }
}

fn legal(g: &Game, incoming: &Piece, host: &Piece) -> Option<ProgramHost> {
    if !host.faceup || host.uid == incoming.uid {
        return None;
    }
    if requires_breaker(incoming) {
        return (host.id.card().has_subtype("icebreaker")
            && (!modifiers(incoming).contains(&Modifier::AttachToNonAiBreaker) || !g.is_ai(host)))
        .then_some(ProgramHost::ANY);
    }
    let rules = definition(host.id)?.program_host?;
    if !rules.ordinary
        || incoming.id.card().kind != rules.kind
        || !(rules.accepts)(incoming.id)
        || (host.id == incoming.id && incoming.id.card().unique)
    {
        return None;
    }
    let mut memory = incoming.id.card().memory.unwrap_or_default();
    for (i, p) in g
        .rig
        .iter()
        .filter(|p| p.host == Some(host.uid))
        .enumerate()
    {
        if i + 1 >= rules.slots || (rules.distinct && p.id == incoming.id) {
            return None;
        }
        memory += p.id.card().memory.unwrap_or_default();
    }
    (memory <= capacity(g, host, rules)).then_some(rules)
}

fn capacity(g: &Game, host: &Piece, rules: ProgramHost) -> i16 {
    if rules.capacity_per_copy {
        let count = g.rig.iter().filter(|p| p.faceup && p.id == host.id).count();
        rules
            .capacity
            .saturating_mul(i16::try_from(count).unwrap_or(i16::MAX))
    } else {
        rules.capacity
    }
}

impl Game {
    pub fn has_attachment_target(&self) -> bool {
        self.rig
            .iter()
            .any(|p| p.faceup && p.id.card().has_subtype("icebreaker"))
    }

    pub(crate) fn check_host_capacity(&mut self, id: crate::PrintId) -> Result<()> {
        let Some(rules) = definition(id)
            .and_then(|d| d.program_host)
            .filter(|h| h.capacity_per_copy)
        else {
            return Ok(());
        };
        let overflow: Vec<_> = self
            .rig
            .iter()
            .filter(|p| p.faceup && p.id == id)
            .filter(|p| {
                let memory = self
                    .rig
                    .iter()
                    .filter(|child| child.host == Some(p.uid))
                    .map(|child| child.id.card().memory.unwrap_or(0))
                    .sum::<i16>();
                memory > capacity(self, p, rules)
            })
            .map(|p| p.uid)
            .collect();
        for host in overflow {
            self.trigger(host, crate::Event::HostedMemoryExceeded)?;
        }
        Ok(())
    }
}

pub fn destinations<'a>(
    g: &'a Game,
    p: &'a Piece,
) -> impl Iterator<Item = (&'a Piece, ProgramHost)> {
    let enabled = p.host.is_none()
        && (matches!(p.id.card().kind, Kind::Program | Kind::Resource) || requires_breaker(p))
        && !modifiers(p).contains(&Modifier::HostIce);
    let hosts = if enabled { &g.rig[..] } else { &[] };
    hosts
        .iter()
        .filter_map(move |host| Some((host, legal(g, p, host)?)))
}

pub fn choices<'a>(
    g: &'a Game,
    p: &'a Piece,
    extra: i16,
) -> impl Iterator<Item = (&'a Piece, i16)> {
    destinations(g, p).filter_map(move |(host, _)| {
        let mut proposed = p.clone();
        proposed.host = Some(host.uid);
        install::affordable(g, &proposed, extra)
            .then(|| (host, (install::cost(g, &proposed) - extra).max(0)))
    })
}

/// Removing a host also removes each of its descendants. A bounded walk
/// accepts ordinary chains without allocating any temporary graph.
pub(super) fn leaving(g: &Game, p: &Piece, removed: &[Uid], candidate: Option<Uid>) -> bool {
    if removed.is_empty() && candidate.is_none() {
        return false;
    }
    let mut current = Some(p);
    for _ in 0..=g.rig.len() {
        let Some(q) = current else { return false };
        if removed.contains(&q.uid) || Some(q.uid) == candidate {
            return true;
        }
        current = q.host.and_then(|uid| g.rig.iter().find(|p| p.uid == uid));
    }
    true
}
