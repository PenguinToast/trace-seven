//! Public server targets and private stack searches. The Runner sees
//! breaker titles sorted by stable print id, never the stack order.
use super::{Choice, INVALID, Pending, ask, install};
use crate::{Action, Game, Piece, Result, Side::Runner, Uid, run};
use trace7_cards::{Run, Target};

impl Game {
    pub fn follow_up_target(&self) -> Option<Target> {
        self.run.as_ref()?.follow_up_target()
    }

    pub(crate) fn follow_up_run(&mut self, source: Uid) -> Result<()> {
        let target = self.follow_up_target().ok_or(INVALID)?;
        if let Some(previous) = self.run.as_ref()
            && previous.retries_with_bypass()
        {
            if previous.source != Some(source) || previous.successful {
                return Err(INVALID);
            }
            let site = self.server(&previous.server).ok_or(INVALID)?;
            let server = site.id.clone();
            let position = site.ice.len();
            let marked = previous.last_encountered;
            // A free repetition skips both the normal fee and any agenda toll.
            // Start with an empty specification so another failure cannot repeat.
            run::begin(self, &server, position, Some(source), Run::ANY)?;
            if let Some(run) = self.run.as_mut() {
                run.retry_ice = marked;
            }
            return Ok(());
        }
        let credits = if self.locked_pool_event().is_some_and(|p| p.uid == source) {
            // Already funded before paying the second server's toll.
            0
        } else {
            self.piece(source).ok_or(INVALID)?.credits
        };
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
    g.server(server)
        .is_some_and(|s| run::fees::prohibition(g, s).is_none())
}

/// Limit an explanation to the servers the printed effect could select.
/// An unrelated card elsewhere on the board is never a reason.
impl Game {
    pub fn prohibited_runs(
        &self,
        target: Target,
    ) -> impl Iterator<Item = (&str, run::fees::RunWarning)> {
        self.servers
            .iter()
            .filter(move |s| matches_target(self, target, &s.id))
            .filter_map(move |s| Some((s.id.as_str(), run::fees::prohibition(self, s)?)))
    }
}

fn matches_target(g: &Game, target: Target, server: &str) -> bool {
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
        .filter(move |server| matches_target(g, target, server) && permitted(g, server))
}

pub(crate) fn can_offer(g: &Game, target: Target) -> bool {
    targets(g, target).any(|id| {
        g.server(id)
            .is_some_and(|s| run::fees::quote(g, s).can_pay(g, false))
    })
}

pub fn choose_run(g: &mut Game, source: Uid, spec: Run) -> Result<()> {
    let single = {
        let mut targets = targets(g, spec.target);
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
                && run::fees::quote(g, site).can_pay(g, false)
            {
                out.extend([true, false].map(|yes| Action::Runner(Choice::Confirm(yes))));
            } else {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        Pending::Route { spec, .. } => {
            let start = out.len();
            out.extend(targets(g, spec.target).map(|s| Action::Runner(Choice::Run(s.into()))));
            if out.len() == start && g.prohibited_runs(spec.target).next().is_some() {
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

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    if let Pending::RunToll { server, .. } = &pending
        && matches!(choice, Choice::Confirm(false) | Choice::Pass)
    {
        run::fees::refused(g, server);
    }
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
        (Pending::RunToll { .. }, Choice::Confirm(false) | Choice::Pass)
            if g.run
                .as_ref()
                .is_some_and(|r| r.phase == run::Window::RunEnd) =>
        {
            g.phase = crate::Phase::Run;
            g.side = Runner;
            Ok(())
        }
        (Pending::RunToll { source, .. }, Choice::Confirm(false) | Choice::Pass) => {
            if g.piece(source)
                .is_some_and(|p| g.matches_trigger(p, crate::Event::RunRefused))
            {
                g.trigger(source, crate::Event::RunRefused)?;
            }
            super::finish(g)
        }
        (Pending::Route { spec, .. }, Choice::Pass)
            if !g.has_run_target(spec.target)
                && g.prohibited_runs(spec.target).next().is_some() =>
        {
            super::finish(g)
        }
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
            let mut found = g.edit_deck(crate::Side::Runner).remove(slot);
            g.shuffle(Runner);
            found.faceup = true;
            let reveal = g.reveal_one(crate::Side::Runner, found.id, Some(crate::Location::Deck));
            if matches!(search, Pending::Search { .. })
                && !g.successful.is_empty()
                && install::eligible(g, &found)
            {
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
