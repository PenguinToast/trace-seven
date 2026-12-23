//! Public server targets and private stack searches. The Runner sees
//! breaker titles sorted by stable print id, never the stack order.
use super::{Choice, INVALID, Pending, ask, install};
use crate::{Action, Game, Piece, Result, Side::Runner, Uid, run};
use trace7_cards::{Run, Target};

impl Game {
    pub(crate) fn follow_up_target(&self) -> Option<Target> {
        self.run.as_ref()?.follow_up_target()
    }

    pub(crate) fn follow_up_run(&mut self, source: Uid) -> Result<()> {
        let target = self.follow_up_target().ok_or(INVALID)?;
        let credits = self.piece(source).ok_or(INVALID)?.credits;
        choose_run(
            self,
            source,
            Run {
                target,
                credits,
                ..Run::ANY
            },
        )
    }

    pub fn has_run_target(&self, target: Target) -> bool {
        targets(self, target).next().is_some()
    }
}

pub(super) fn permitted(g: &Game, server: &str) -> bool {
    if g.runner_state.runs_blocked {
        return false;
    }
    if g.server(server)
        .is_some_and(|site| run::fees::restricted(g, site))
    {
        return false;
    }
    run::central(server)
        || !crate::definition(g.corp.identity.id).is_some_and(|d| {
            d.modifiers
                .contains(&trace7_cards::Modifier::CentralRunBeforeRemote)
        })
        || g.suppressed(g.corp.identity.uid)
        || g.ran.servers().iter().any(|s| run::central(s))
}

fn eligible(g: &Game, target: Target, server: &str) -> bool {
    if !permitted(g, server) {
        return false;
    }
    match target {
        Target::Any => true,
        Target::WithUnrezzedIce => g
            .server(server)
            .is_some_and(|s| s.ice.iter().any(|p| !p.rezzed)),
        Target::Central => run::central(server),
        Target::Remote => {
            !run::central(server)
                && (!g
                    .run
                    .as_ref()
                    .is_some_and(|r| r.phase == run::Window::RunEnd)
                    || g.server(server)
                        .is_some_and(|s| run::fees::quote(g, s).can_pay(g, false)))
        }
        Target::Protected => g.server(server).is_some_and(|s| !s.ice.is_empty()),
        Target::HqOrRd => matches!(server, "hq" | "rd"),
        Target::UnrunCentral => {
            matches!(server, "hq" | "rd" | "archives")
                && !g.ran.servers().iter().any(|id| id == server)
        }
        Target::Rd => server == "rd",
        Target::Archives => server == "archives",
        Target::Hq => server == "hq",
    }
}

pub fn targets(g: &Game, target: Target) -> impl Iterator<Item = &str> {
    g.servers
        .iter()
        .map(|s| s.id.as_str())
        .filter(move |server| eligible(g, target, server))
}

pub(super) fn can_offer(g: &Game, target: Target) -> bool {
    targets(g, target).any(|id| {
        g.server(id)
            .is_some_and(|s| run::fees::quote(g, s).can_pay(g, false))
    })
}

pub fn choose_run(g: &mut Game, source: Uid, spec: Run) -> Result<()> {
    let single = {
        let mut targets = targets(g, spec.target);
        let Some(first) = targets.next() else {
            return Ok(());
        };
        (targets.next().is_none()
            && (matches!(spec.target, Target::Rd | Target::Hq | Target::Archives)
                || !g.manual_windows[Runner as usize]))
            .then(|| first.to_owned())
    };
    match single {
        Some(server) => run::start(g, &server, Some(source), spec),
        None => ask(g, Pending::Route { source, spec }),
    }
}

fn breaker(p: &Piece) -> bool {
    p.id.card().has_subtype("icebreaker")
}

pub(super) fn search_to_grip(
    g: &mut Game,
    source: Uid,
    filter: trace7_cards::selection::Program,
) -> Result<()> {
    if !g.runner.deck.iter().any(|p| filter.accepts(p.id)) {
        g.shuffle(Runner);
        return Ok(());
    }
    ask(g, Pending::SearchToGrip { source, filter })
}

fn matches_search(pending: &Pending, p: &Piece) -> bool {
    match pending {
        Pending::Search { .. } => breaker(p),
        Pending::SearchToGrip { filter, .. } => filter.accepts(p.id),
        _ => false,
    }
}

pub fn search(g: &mut Game, source: Uid) -> Result<()> {
    if !g.runner.deck.iter().any(breaker) {
        g.shuffle(Runner);
        return Ok(());
    }
    ask(g, Pending::Search { source })
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    match pending {
        Pending::RunToll { server, .. } => {
            if let Some(site) = g.server(server)
                && run::fees::quote(g, site).can_pay(g, false)
            {
                out.extend([true, false].map(|yes| Action::Runner(Choice::Confirm(yes))));
            } else {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        Pending::Route { spec, .. } => {
            out.extend(targets(g, spec.target).map(|s| Action::Runner(Choice::Run(s.into()))))
        }
        Pending::Search { .. } | Pending::SearchToGrip { .. } => {
            let mut cards: Vec<_> = g
                .runner
                .deck
                .iter()
                .filter(|p| matches_search(pending, p))
                .collect();
            cards.sort_by_key(|p| p.id.name());
            out.extend(
                cards
                    .into_iter()
                    .map(|p| Action::Runner(Choice::Reveal(p.uid))),
            );
            out.push(Action::Runner(Choice::Decline));
        }
        Pending::Searched { .. } => {
            out.extend([true, false].map(|yes| Action::Runner(Choice::Install(yes))))
        }
        _ => {}
    }
}

fn add(g: &mut Game, mut found: Piece) -> Result<()> {
    found.faceup = false;
    g.rotate(&mut found);
    g.runner.hand.push(found);
    g.after_action()
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (
            Pending::RunToll {
                source,
                server,
                spec,
            },
            Choice::Confirm(true),
        ) => {
            let site = g.server(&server).ok_or(INVALID)?;
            let position = site.ice.len();
            run::fees::quote(g, site).pay(g)?;
            run::enter(g, &server, position, Some(source), spec)
        }
        (Pending::RunToll { .. }, Choice::Confirm(false) | Choice::Pass)
            if g.run
                .as_ref()
                .is_some_and(|r| r.phase == run::Window::RunEnd) =>
        {
            g.phase = crate::Phase::Run;
            g.side = Runner;
            Ok(())
        }
        (Pending::RunToll { .. }, Choice::Confirm(false) | Choice::Pass) => super::finish(g),
        (Pending::Route { source, spec }, Choice::Run(server))
            if targets(g, spec.target).any(|s| s == server) =>
        {
            run::start(g, server, Some(source), spec)
        }
        (Pending::Search { .. } | Pending::SearchToGrip { .. }, Choice::Decline) => {
            g.shuffle(Runner);
            g.after_action()
        }
        (
            ref search @ (Pending::Search { source } | Pending::SearchToGrip { source, .. }),
            Choice::Reveal(uid),
        ) => {
            let slot = g
                .runner
                .deck
                .iter()
                .position(|p| p.uid == *uid && matches_search(search, p))
                .ok_or(INVALID)?;
            let mut found = g.runner.deck.remove(slot);
            g.shuffle(Runner);
            found.faceup = true;
            g.revealed.push(found.id);
            if matches!(search, Pending::Search { .. })
                && !g.successful.is_empty()
                && install::eligible(g, &found)
            {
                ask(g, Pending::Searched { source, found })
            } else {
                add(g, found)
            }
        }
        (Pending::Searched { found, .. }, Choice::Install(true)) => install::begin(g, found),
        (Pending::Searched { found, .. }, Choice::Install(false)) => add(g, found),
        _ => Err(INVALID),
    }
}
