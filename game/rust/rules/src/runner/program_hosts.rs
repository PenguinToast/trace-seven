//! Attachment to a program is independent of installation on ice. The
//! target must still exist when a replacement plan and payment commit.
use super::{Choice, INVALID, Result, finish, install, memory::requirement, modifiers};
use super::{Pending, ask, discount::Funding};
use crate::{Action, Side::Runner};
use crate::{Game, Kind, Piece, Uid, definition};
use trace7_cards::selection::{Program, ProgramArea as Area};
use trace7_cards::{Modifier, selection::ProgramHost};

pub(super) fn stack_targets(g: &Game, filter: Program) -> impl Iterator<Item = &Piece> {
    g.rig
        .iter()
        .filter(move |p| p.faceup && filter.accepts(p.id))
}

pub(super) fn swap_source(g: &Game, source: Uid) -> Option<&Piece> {
    g.rig.iter().find(|p| p.uid == source && p.faceup)
}

/// Quote a swap and announce it against the same slot rules. The ordinary
/// install cost and a choice to trash other programs do not apply here.
pub(crate) fn replacements<'a>(
    g: &'a Game,
    outgoing: &Piece,
    filter: Program,
) -> impl Iterator<Item = &'a Piece> {
    let (uid, host) = (outgoing.uid, outgoing.host);
    g.runner.hand.iter().filter(move |p| {
        filter.accepts(p.id)
            && install::permitted(g, p)
            && host.is_none_or(|id| {
                g.piece(id)
                    .is_some_and(|host| placement_after(g, p, host, Some(uid)).is_some())
            })
    })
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
    if let Some(price) = swap_cost {
        let program = swap_source(g, source).ok_or(INVALID)?;
        if !replacements(g, program, filter).any(|p| p.uid == target) {
            return Err(INVALID);
        }
        return super::PaidMove::Swap(program.installation_id(), filter).pay(g, price, target);
    }
    if !stack_targets(g, filter).any(|p| p.uid == target) {
        return Err(INVALID);
    }
    if let Some(p) = g.leave_play(target)? {
        g.place_in_deck(p, false);
    }
    finish(g)
}

pub(crate) fn rules(g: &Game, p: &Piece) -> Option<ProgramHost> {
    host_rule(g, p).map(|(_, rule)| rule)
}

pub(super) fn discount(g: &Game, p: &Piece) -> i16 {
    rules(g, p).map_or(0, |rule| rule.discount)
}

/// Resolve price and copy together. Once an install is paid, even a
/// reaction that trashes the host cannot change the source of the discount.
pub(super) fn host_rule<'a>(g: &'a Game, p: &Piece) -> Option<(&'a Piece, ProgramHost)> {
    host_rule_in(g, p, g.rig.iter())
}

pub(super) fn host_rule_in<'a>(
    g: &Game,
    p: &Piece,
    mut rig: impl Iterator<Item = &'a Piece>,
) -> Option<(&'a Piece, ProgramHost)> {
    let host = p.host?;
    let parent = rig.find(|q| q.uid == host && q.faceup)?;
    Some((parent, g.live_text(parent)?.program_host?))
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
        out.extend(Area::ALL.map(|area| Action::Runner(Choice::Area(area))));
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
        (None, &Choice::Area(area)) => {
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
            let from = g.location_before_move(*uid);
            let mut target = if area == Area::Stack {
                g.shuffle_then_take(Runner, *uid)?
            } else {
                g.take(*uid)?
            };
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
        use trace7_cards::ice::TrashTarget;
        // A facedown card in the rig is installed but has no printed
        // characteristics. Even offering a typed target would reveal them.
        match target {
            TrashTarget::Installed | TrashTarget::OneInstalled => true,
            _ if !p.faceup => false,
            TrashTarget::AiProgram => p.id.card().kind == Kind::Program && self.is_ai(p),
            _ => target.accepts(p.id.card()),
        }
    }
}

/// Valid after installation, including a program put here by a search.
/// An ordinary install checks the separate permission on the returned rule.
pub(super) fn placement(g: &Game, incoming: &Piece, host: &Piece) -> Option<ProgramHost> {
    placement_after(g, incoming, host, None)
}

pub(super) fn placement_after(
    g: &Game,
    incoming: &Piece,
    host: &Piece,
    outgoing: Option<Uid>,
) -> Option<ProgramHost> {
    if !host.faceup || host.uid == incoming.uid {
        return None;
    }
    if requires_breaker(incoming) {
        return (host.id.card().has_subtype("icebreaker")
            && (!modifiers(incoming).contains(&Modifier::AttachToNonAiBreaker) || !g.is_ai(host)))
        .then_some(ProgramHost::ANY);
    }
    let rules = g.live_text(host)?.program_host?;
    if incoming.id.card().kind != rules.kind
        || !(rules.accepts)(incoming.id)
        || (host.id == incoming.id && incoming.id.card().unique)
    {
        return None;
    }
    let mut memory = requirement(g, incoming);
    for (i, p) in g
        .rig
        .iter()
        .filter(|p| p.host == Some(host.uid) && Some(p.uid) != outgoing)
        .enumerate()
    {
        if i + 1 >= rules.slots || (rules.distinct && p.id == incoming.id) {
            return None;
        }
        memory = memory.saturating_add(requirement(g, p));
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
    /// An installed program can outgrow its host after gaining counters.
    /// Only that program leaves, regardless of the Runner's unused MU.
    pub(crate) fn outgrew_host(&self, program: &Piece) -> bool {
        let Some(id) = program.host else { return false };
        if !self
            .live_text(program)
            .into_iter()
            .flat_map(|d| d.modifiers)
            .any(|m| matches!(m, Modifier::MemoryPerPower(_)))
        {
            return false;
        }
        let Some(host) = self.rig.iter().find(|p| p.uid == id && p.faceup) else {
            return false;
        };
        self.live_text(host)
            .and_then(|d| d.program_host)
            .is_some_and(|rules| {
                self.rig
                    .iter()
                    .filter(|p| p.host == Some(id))
                    .map(|p| requirement(self, p))
                    .fold(0, i16::saturating_add)
                    > capacity(self, host, rules)
            })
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
            .filter(|p| p.faceup && p.id == id && !self.suppressed(p.uid))
            .filter(|p| {
                let memory = self
                    .rig
                    .iter()
                    .filter(|child| child.host == Some(p.uid))
                    .map(|p| requirement(self, p))
                    .fold(0, i16::saturating_add);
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
    // A card held before the install still has its storage host. That
    // attachment ends when the card moves and cannot fix its destination.
    let unplaced = p.host.is_none()
        || g.hosted
            .iter()
            .any(|held| held.uid == p.uid && held.host == p.host && !held.is_condition());
    let enabled = unplaced
        && (matches!(p.id.card().kind, Kind::Program | Kind::Resource) || requires_breaker(p))
        && !modifiers(p).contains(&Modifier::HostIce);
    let hosts = if enabled { &g.rig[..] } else { &[] };
    hosts.iter().filter_map(move |host| {
        let rule = placement(g, p, host)?;
        rule.ordinary.then_some((host, rule))
    })
}

pub fn choices<'a>(
    g: &'a Game,
    p: &'a Piece,
    discount: i16,
) -> impl Iterator<Item = (&'a Piece, i16)> {
    funded_choices(
        g,
        p,
        Funding {
            reduction: discount,
            ..Funding::default()
        },
    )
}

pub(super) fn funded_choices<'a>(
    g: &'a Game,
    p: &'a Piece,
    funding: Funding,
) -> impl Iterator<Item = (&'a Piece, i16)> {
    destinations(g, p).filter_map(move |(host, _)| {
        let mut proposed = p.clone();
        proposed.host = Some(host.uid);
        install::affordable(g, &proposed, funding).then(|| {
            (
                host,
                install::price(g, &proposed).discounted(funding.reduction),
            )
        })
    })
}

/// Removing a host also removes each of its descendants. A bounded walk
/// accepts ordinary chains without allocating any temporary graph.
pub(crate) fn leaving(g: &Game, p: &Piece, removed: &[Uid], candidate: Option<Uid>) -> bool {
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
