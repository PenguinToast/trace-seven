//! Private stack searches. Keep the physical source, search rule and phase
//! through search interrupts; identify selected cards by UID before shuffling.
use super::INVALID;
use super::{After, Choice, Pending, finish, install, interrupt, search_stack};
use crate::{Action, Game, Piece, Result, Side::Runner, Uid};
use trace7_cards::selection::StackChoice as Search;

pub fn targets(g: &Game, source: Uid, search: Search) -> impl Iterator<Item = &Piece> {
    let eligible = g
        .piece(source)
        .and_then(|s| crate::definition(s.id)?.stack_target);
    let count = match search {
        Search::InstallFromTop { count, .. } => usize::from(count),
        _ => g.runner.deck.len(),
    };
    g.runner
        .deck
        .iter()
        .take(count)
        .filter(move |p| match search {
            Search::PlayMatching => {
                eligible.is_some_and(|accepts| accepts(p.id))
                    && crate::definition(p.id)
                        .is_some_and(|d| g.play_restriction(d, true).is_none())
                    && install::printed_cost(g, p.id) <= crate::pay::event(g, p.id)
            }
            Search::Take => true,
            Search::Hardware => p.id.card().kind == crate::Kind::Hardware,
            Search::Resource(kind) => {
                p.id.card().kind == crate::Kind::Resource && p.id.card().has_subtype(kind.name())
            }
            Search::Connection => p.id.card().has_subtype("connection"),
            Search::RevealCopy(id) | Search::MillCopies(id) => id == p.id,
            Search::InstallCopy(id) => id == p.id && install::eligible(g, p),
            Search::AnyProgram(_) => {
                p.id.card().kind == crate::Kind::Program && install::eligible(g, p)
            }
            Search::TemporaryProgram(_) => {
                p.id.card().kind == crate::Kind::Program
                    && !p.id.card().has_subtype("virus")
                    && install::eligible(g, p)
            }
            Search::Program { virus, .. } => {
                p.id.card().kind == crate::Kind::Program
                    && p.id.card().has_subtype("virus") == virus
                    && install::eligible(g, p)
            }
            Search::InstallMatching { .. } | Search::InstallFromTop { .. } => {
                eligible.is_some_and(|accepts| accepts(p.id)) && install::eligible(g, p)
            }
            Search::Equipment(_) => {
                matches!(
                    p.id.card().kind,
                    crate::Kind::Hardware | crate::Kind::Program
                ) && install::eligible(g, p)
            }
            Search::RunProgram => {
                p.id.card().kind == crate::Kind::Program
                    && !p.id.card().has_subtype("virus")
                    && install::eligible(g, p)
            }
            Search::Install => install::eligible(g, p),
        })
}

pub(super) fn start(g: &mut Game, source: Uid, search: Search) -> Result<()> {
    if let Search::InstallFromTop { count, .. } = search {
        g.look_at_top(Runner, Runner, count.into(), true);
        let handles = g
            .runner
            .deck
            .iter()
            .take(count.into())
            .map(|p| p.handle)
            .collect();
        g.queue
            .push(crate::effects::Task::RunnerAfter(After::TrashInspected(
                handles,
            )));
        return select(g, source, search);
    }
    if matches!(
        search,
        Search::PlayMatching
            | Search::InstallMatching { .. }
            | Search::RunProgram
            | Search::Equipment(_)
            | Search::Resource(_)
            | Search::Install
            | Search::Hardware
            | Search::Connection
            | Search::TemporaryProgram(_)
            | Search::AnyProgram(_)
            | Search::Program { .. }
    ) {
        return search_stack(g, After::StackChoice { source, search });
    }
    interrupt(
        g,
        Pending::Stack {
            source,
            search,
            offer: true,
        },
    )
}

pub(super) fn select(g: &mut Game, source: Uid, search: Search) -> Result<()> {
    if search == Search::RunProgram {
        g.runner_state.free_install = true;
    }
    if let Search::InstallFromTop { discount, .. }
    | Search::InstallMatching { discount, .. }
    | Search::Equipment(discount)
    | Search::TemporaryProgram(discount)
    | Search::AnyProgram(discount)
    | Search::Program { discount, .. } = search
    {
        g.runner_state.install_discount = discount;
    }
    if matches!(
        search,
        Search::Take
            | Search::RevealCopy(_)
            | Search::Resource(_)
            | Search::InstallFromTop { .. }
            | Search::InstallMatching { .. }
    ) && targets(g, source, search).next().is_none()
    {
        if matches!(search, Search::InstallFromTop { .. }) {
            g.runner_state.install_discount = 0;
            return Ok(());
        }
        if matches!(search, Search::InstallMatching { .. }) {
            g.runner_state.install_discount = 0;
        }
        g.shuffle(Runner);
        return Ok(());
    }
    interrupt(
        g,
        Pending::Stack {
            source,
            search,
            offer: false,
        },
    )
}

pub(super) fn options(g: &Game, source: Uid, search: Search, offer: bool, out: &mut Vec<Action>) {
    if matches!(search, Search::MillCopies(_)) {
        out.extend(
            (-1..=targets(g, source, search).count() as i16)
                .map(|n| Action::Runner(Choice::Amount(n))),
        );
    } else if offer {
        out.extend([true, false].map(|yes| Action::Runner(Choice::Confirm(yes))));
    } else {
        let mut cards: Vec<_> = targets(g, source, search).collect();
        // All stack pickers use title order. The projection keeps the original
        // deck position on individual copies when inspecting the top cards.
        cards.sort_by_key(|p| p.id.name());
        out.extend(cards.into_iter().map(|p| {
            Action::Runner(if search.installs() {
                Choice::Pick(p.uid)
            } else {
                Choice::Reveal(p.uid)
            })
        }));
        if search != Search::Take {
            out.push(Action::Runner(
                if search.installs()
                    || matches!(search, Search::RevealCopy(_) | Search::PlayMatching)
                {
                    Choice::Pass
                } else {
                    Choice::Decline
                },
            ));
        }
    }
}

pub(super) fn apply(
    g: &mut Game,
    source: Uid,
    search: Search,
    offer: bool,
    choice: &Choice,
) -> Result<()> {
    match *choice {
        Choice::Amount(n) if matches!(search, Search::MillCopies(_)) => {
            if n < 0 {
                return finish(g);
            }
            let ids: Vec<_> = targets(g, source, search)
                .take(n as usize)
                .map(|p| p.uid)
                .collect();
            if ids.len() != n as usize {
                return Err(INVALID);
            }
            for uid in ids {
                let mut p = g.take(uid)?;
                p.faceup = true;
                g.runner.discard.push(p);
            }
            g.shuffle(Runner);
            finish(g)?;
            // This move alone counts as a search only after shuffling.
            g.scored_reactions(trace7_cards::Event::SearchedStack, false)
        }
        Choice::Confirm(yes) if offer => {
            finish(g)?;
            if yes {
                search_stack(g, After::StackChoice { source, search })
            } else {
                Ok(())
            }
        }
        Choice::Pick(uid) | Choice::Reveal(uid)
            if !offer && targets(g, source, search).any(|p| p.uid == uid) =>
        {
            if search == Search::PlayMatching {
                finish(g)?;
                // Set aside this exact copy before shuffling, even if the
                // child's price requires a fresh, resumable decision.
                let mut card = g.take(uid)?;
                let id = card.id;
                card.faceup = true;
                g.runner.resolving.push(card);
                g.shuffle(Runner);
                g.start_granted_play(uid);
                if crate::definition(id).is_some_and(|d| d.variable_play_cost()) {
                    return crate::corp_extra::orders::choose_amount(g, uid);
                }
                let card = g.take(uid)?;
                crate::pay::event_pay(g, id, install::printed_cost(g, id))?;
                return g.play_with_costs(card, None, true, crate::Location::Other);
            }
            let mut card = g.take(uid)?;
            if search.installs() {
                card.faceup = true;
                if matches!(search, Search::InstallMatching { attach: true, .. }) {
                    g.queue
                        .push(crate::effects::Task::RunnerAfter(After::AttachInstalled {
                            source,
                            target: uid,
                        }));
                }
                if search == Search::RunProgram {
                    g.runner_state.return_programs.push((source, uid));
                }
                if matches!(search, Search::TemporaryProgram(_)) {
                    g.runner_state.expiring_installs.push(uid);
                }
                let from = if matches!(search, Search::InstallFromTop { .. }) {
                    crate::Location::Deck
                } else {
                    // Searches set the chosen card aside before shuffling.
                    g.shuffle(Runner);
                    crate::Location::Other
                };
                return install::begin(g, card, from);
            }
            if search != Search::Take {
                g.reveal_one(crate::Side::Runner, card.id, Some(crate::Location::Deck));
            }
            card.faceup = false;
            if matches!(search, Search::RevealCopy(_) | Search::Resource(_)) {
                g.shuffle(Runner);
                g.rotate(&mut card);
                g.runner.hand.push(card);
            } else {
                g.rotate(&mut card);
                g.runner.hand.push(card);
                g.shuffle(Runner);
            }
            finish(g)?;
            if search == Search::Connection {
                super::returns::offer_install(
                    g,
                    source,
                    0,
                    super::AfterInstall::Done,
                    Some(trace7_cards::selection::GripInstall::JustFound(uid)),
                    false,
                )?;
            }
            Ok(())
        }
        Choice::Pass | Choice::Decline if !offer && search != Search::Take => {
            if matches!(search, Search::InstallFromTop { .. }) {
                g.runner_state.install_discount = 0;
                return finish(g);
            }
            if search == Search::RunProgram {
                g.runner_state.free_install = false;
            }
            if matches!(
                search,
                Search::InstallMatching { .. }
                    | Search::Equipment(_)
                    | Search::TemporaryProgram(_)
                    | Search::AnyProgram(_)
                    | Search::Program { .. }
            ) {
                g.runner_state.install_discount = 0;
            }
            g.shuffle(Runner);
            finish(g)
        }
        _ => Err(INVALID),
    }
}

/// Unlike a search, this offer keeps its initial, revealed set even if a
/// payment reaction changes the top of the stack.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Offer {
    pub source: Uid,
    pub fee: i16,
    remaining: Vec<Uid>,
}

pub(crate) fn offer(
    g: &mut Game,
    source: Uid,
    count: u8,
    fee: i16,
    free: fn(crate::PrintId) -> bool,
) -> Result<()> {
    let sample: Vec<_> = g
        .runner
        .deck
        .iter()
        .take(count.into())
        .map(|p| (p.uid, p.id))
        .collect();
    let ids = sample.iter().map(|&(_, id)| id).collect();
    g.reveal_group(Runner, ids, Some(crate::Location::Deck), true);
    let mut remaining = Vec::new();
    for (uid, id) in sample {
        if free(id) {
            take_to_grip(g, uid)?;
        } else {
            remaining.push(uid);
        }
    }
    Offer {
        source,
        fee,
        remaining,
    }
    .next(g)
}

fn take_to_grip(g: &mut Game, uid: Uid) -> Result<()> {
    let card = g.take(uid)?;
    g.give_to_hand(card, crate::Location::Deck);
    Ok(())
}

impl Offer {
    fn next(mut self, g: &mut Game) -> Result<()> {
        self.remaining
            .retain(|uid| g.runner.deck.iter().any(|p| p.uid == *uid));
        if self.remaining.is_empty() || crate::pay::ability(g, self.source) < self.fee {
            g.shuffle(Runner);
            return Ok(());
        }
        interrupt(g, Pending::RevealedStack(self))
    }

    pub(super) fn options(&self, g: &Game, out: &mut Vec<Action>) {
        let mut cards: Vec<_> = self
            .remaining
            .iter()
            .filter_map(|uid| g.runner.deck.iter().find(|p| p.uid == *uid))
            .collect();
        cards.sort_by_key(|p| p.id.name());
        out.extend(
            cards
                .into_iter()
                .map(|p| Action::Runner(Choice::Reveal(p.uid))),
        );
        out.push(Action::Runner(Choice::Decline));
    }

    pub(super) fn apply(mut self, g: &mut Game, choice: &Choice) -> Result<()> {
        use crate::effects::Task;
        match *choice {
            Choice::Decline => {
                finish(g)?;
                g.shuffle(Runner);
                Ok(())
            }
            Choice::Reveal(target)
                if crate::pay::ability(g, self.source) >= self.fee
                    && g.runner.deck.iter().any(|p| p.uid == target) =>
            {
                let i = self
                    .remaining
                    .iter()
                    .position(|uid| *uid == target)
                    .ok_or(INVALID)?;
                self.remaining.remove(i);
                finish(g)?;
                // Finish both the credit assignment and any reactions to
                // spending them before checking this exact card again.
                let payment = Task::AbilityBalance {
                    source: self.source,
                    cost: self.fee,
                };
                g.queue.push(Task::RunnerAfter(After::StackPurchase {
                    offer: self,
                    target,
                }));
                g.queue.push(payment);
                Ok(())
            }
            _ => Err(INVALID),
        }
    }

    pub(super) fn paid(self, g: &mut Game, target: Uid) -> Result<()> {
        if g.runner.deck.iter().any(|p| p.uid == target) {
            take_to_grip(g, target)?;
        }
        self.next(g)
    }
}
