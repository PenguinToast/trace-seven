//! Public server targets and private stack searches. The Runner sees
//! breaker titles sorted by stable print id, never the stack order.
use super::{Choice, INVALID, Pending, ask, install};
use crate::{Action, Game, Piece, Result, Side::Runner, Uid, run};
use trace7_cards::{FollowUp, Initiation, NextServer, Run, Target};

impl Pending {
    /// An announced budget may be visible before the Runner chooses a
    /// server or pays an initiation cost. It cannot yet fund run payments.
    pub(crate) fn run_credit_source(&self) -> Option<Uid> {
        match self {
            Self::Route { source, spec }
            | Self::RunToll { source, spec, .. }
            | Self::ScoreToll {
                source: Some(source),
                spec,
                ..
            } if spec.credits > 0 => Some(*source),
            _ => None,
        }
    }
}

impl Game {
    pub fn follow_up(&self) -> Option<FollowUp> {
        self.run.as_ref()?.spec.follow_up
    }

    /// A normal route offers the instruction before checking initiation.
    /// A prohibition then leaves only Pass in the route picker, preserving
    /// the choice and order of other run-end triggers. A filtered route
    /// or immediate retry must already have a legal destination.
    pub(crate) fn offers_follow_up(&self, next: FollowUp) -> bool {
        match (next.destination, next.initiation) {
            (NextServer::Choose(target), Initiation::Normal) => {
                candidates(self, target).next().is_some()
            }
            _ => self.follow_up_targets(next).next().is_some(),
        }
    }

    /// Quote the actual toll only when offering or answering the follow-up.
    pub fn follow_up_targets(&self, next: FollowUp) -> impl Iterator<Item = &str> {
        allowed(self, next.target(), Some(next)).map(|site| site.id.as_str())
    }

    pub(crate) fn follow_up_run(&mut self, source: Uid) -> Result<()> {
        let previous = self.run.as_ref().ok_or(INVALID)?;
        if previous.source != Some(source) || !previous.follows(self) {
            return Err(INVALID);
        }
        let next = previous.spec.follow_up.ok_or(INVALID)?;
        // Only ordinary run credits need to be reactivated. A locked
        // event account is continuously available between the two runs.
        let credits = if next.carry_credits {
            self.piece(source).ok_or(INVALID)?.credits
        } else {
            0
        };
        let spec = Run {
            target: next.target(),
            credits,
            ..Run::ANY
        };
        if next.destination == NextServer::Previous {
            let server = previous.server.clone();
            run::start(self, &server, Some(source), spec)
        } else {
            choose_run(self, source, spec)
        }
    }

    pub fn has_run_target(&self, target: Target) -> bool {
        targets(self, target).next().is_some()
    }
}

/// Limit an explanation to the servers the printed effect could select.
/// An unrelated card elsewhere on the board is never a reason.
impl Game {
    pub fn prohibited_runs(
        &self,
        target: Target,
    ) -> impl Iterator<Item = (&str, run::fees::RunWarning)> {
        candidates(self, target)
            .filter_map(move |s| Some((s.id.as_str(), run::fees::prohibition(self, s)?)))
    }
}

/// Activation checks the card's own server restriction. A prohibition
/// against starting a run can still leave a paid ability with no effect.
pub(super) fn candidates(g: &Game, target: Target) -> impl Iterator<Item = &crate::Server> {
    g.servers
        .iter()
        .filter(move |s| matches_target(g, target, s))
}

fn matches_target(g: &Game, target: Target, site: &crate::Server) -> bool {
    let server = site.id.as_str();
    match target {
        Target::Any => true,
        Target::WithUnrezzedIce => site.ice.iter().any(|p| !p.rezzed),
        Target::Central => run::central(server),
        Target::Remote => !run::central(server),
        Target::Protected => !site.ice.is_empty(),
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

fn allowed(
    g: &Game,
    target: Target,
    next: Option<FollowUp>,
) -> impl Iterator<Item = &crate::Server> {
    let initiation = next.map_or(Initiation::Normal, |next| next.initiation);
    candidates(g, target).filter(move |site| {
        if let Some(next) = next {
            let Some(previous) = &g.run else { return false };
            if next.destination == NextServer::Previous && site.id != previous.server {
                return false;
            }
            if next.initiation == Initiation::Affordable
                && previous.phase == run::Window::RunEnd
                && !run::fees::quote(g, site).can_pay(g, false)
            {
                return false;
            }
        }
        run::fees::prohibition_for(g, site, initiation).is_none()
    })
}

pub(super) fn permitted(g: &Game, target: Target) -> impl Iterator<Item = &crate::Server> {
    allowed(g, target, None)
}

pub fn targets(g: &Game, target: Target) -> impl Iterator<Item = &str> {
    permitted(g, target).map(|s| s.id.as_str())
}

fn destinations(g: &Game, source: Uid, spec: Run) -> impl Iterator<Item = &str> {
    let next = g
        .run
        .as_ref()
        .and_then(|r| r.continuation(Some(source), spec.target));
    allowed(g, spec.target, next).map(|site| site.id.as_str())
}

pub(crate) fn can_offer(g: &Game, target: Target) -> bool {
    permitted(g, target).any(|s| run::fees::quote(g, s).can_pay(g, false))
}

pub fn choose_run(g: &mut Game, source: Uid, spec: Run) -> Result<()> {
    let single = {
        let mut targets = destinations(g, source, spec);
        match targets.next() {
            None if g.prohibited_runs(spec.target).next().is_none() => return Ok(()),
            Some(first)
                if targets.next().is_none()
                    && matches!(spec.target, Target::Rd | Target::Hq | Target::Archives) =>
            {
                Some(first.to_owned())
            }
            _ => None,
        }
    };
    // A run granted by an ability or a triggered instruction suspends
    // its siblings just as a run printed on the event itself does.
    g.queue.push(crate::effects::Task::AwaitRun(source));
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
        Pending::ScoreToll { .. } => out.extend(
            g.runner
                .scored
                .iter()
                .map(|p| Action::Runner(Choice::Pick(p.uid))),
        ),
        Pending::RunToll { server, .. } => {
            if let Some(site) = g.server(server)
                && run::fees::prohibition(g, site).is_none()
                && run::fees::quote(g, site).can_pay(g, false)
            {
                out.extend([true, false].map(|yes| Action::Runner(Choice::Confirm(yes))));
            } else {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        Pending::Route { source, spec } => {
            let start = out.len();
            out.extend(
                destinations(g, *source, *spec).map(|s| Action::Runner(Choice::Run(s.into()))),
            );
            if out.len() == start {
                out.push(Action::Runner(Choice::Pass));
            }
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

fn add(g: &mut Game, found: Piece, reveal: Option<crate::EventRef>) -> Result<()> {
    g.give_revealed_to_hand(found, crate::Location::Deck, reveal);
    g.after_action()
}

/// A blocked destination and a refused payment both leave the enclosing
/// run in charge of its remaining reactions, cleanup and suspended effects.
/// Only an actual refused toll can fire a payment-refusal instruction.
fn without_run(g: &mut Game, refused: Option<Uid>) -> Result<()> {
    if g.run
        .as_ref()
        .is_some_and(|r| r.phase == run::Window::RunEnd)
    {
        g.phase = crate::Phase::Run;
        g.side = Runner;
        return Ok(());
    }
    if let Some(source) = refused
        && g.piece(source)
            .is_some_and(|p| g.matches_trigger(p, crate::Event::RunRefused))
    {
        g.trigger(source, crate::Event::RunRefused)?;
    }
    super::finish(g)
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (
            Pending::ScoreToll {
                owner,
                source,
                spec,
                server,
            },
            Choice::Pick(uid),
        ) => {
            let site = g.server(&server).ok_or(INVALID)?;
            if run::fees::score_toll(g, site) != Some(owner) {
                return Err(INVALID);
            }
            let position = site.ice.len();
            g.start_card(owner);
            let mut card = g.take_scored(Runner, *uid)?;
            g.record_occurrence(crate::Occurrence::Trash {
                from: crate::Location::Scored,
                card: crate::Source::from(&card),
                by: Some(Runner),
                faceup: true,
                prevented_draw: false,
                payment: None,
                into_deck: false,
            });
            card.faceup = true;
            g.discard_card(card);
            run::begin(g, &server, position, source, spec)
        }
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
            run::fees::quote(g, site).pay(g, &server, false)?;
            run::enter(g, &server, position, Some(source), spec)
        }
        (Pending::RunToll { source, server, .. }, Choice::Confirm(false) | Choice::Pass) => {
            if g.server(&server)
                .is_some_and(|site| run::fees::prohibition(g, site).is_some())
            {
                return without_run(g, None);
            }
            run::fees::refused(g, &server);
            without_run(g, Some(source))
        }
        (Pending::Route { source, spec }, Choice::Pass)
            if destinations(g, source, spec).next().is_none() =>
        {
            without_run(g, None)
        }
        (Pending::Route { source, spec }, Choice::Run(server))
            if destinations(g, source, spec).any(|s| s == server) =>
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
            // The direct search reveals in the stack. An install offer
            // instead sets aside the physical copy and reveals it after
            // shuffling. Both must shuffle exactly the same remainder.
            let direct = matches!(search, Pending::SearchToGrip { .. });
            let reveal = if direct {
                let id = g.runner.deck[slot].id;
                g.reveal_group(Runner, vec![id], Some(crate::Location::Deck), true)
            } else {
                None
            };
            let mut found = g.edit_deck(Runner).remove(slot);
            g.shuffle(Runner);
            found.faceup = true;
            if direct {
                return add(g, found, reveal);
            }
            let reveal = g.reveal_one(Runner, found.id, Some(crate::Location::Deck));
            if !g.successful.is_empty() && install::eligible(g, &found) {
                ask(
                    g,
                    Pending::Searched {
                        source,
                        found,
                        reveal,
                    },
                )
            } else {
                add(g, found, reveal)
            }
        }
        (Pending::Searched { found, .. }, Choice::Install(true)) => {
            install::begin(g, found, crate::Location::Deck)
        }
        (Pending::Searched { found, reveal, .. }, Choice::Install(false)) => add(g, found, reveal),
        _ => Err(INVALID),
    }
}
