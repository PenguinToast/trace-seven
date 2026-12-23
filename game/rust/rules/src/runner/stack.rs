//! Private stack searches. Keep the physical source, search rule and phase
//! through search interrupts; identify selected cards by UID before shuffling.
use super::INVALID;
use super::{After, Choice, Pending, finish, install, interrupt, search_stack};
use crate::{Action, Game, Piece, Result, Side::Runner, Uid};
use trace7_cards::selection::StackChoice as Search;

pub(crate) fn targets(g: &Game, search: Search) -> impl Iterator<Item = &Piece> {
    g.runner.deck.iter().filter(move |p| match search {
        Search::Take => true,
        Search::Hardware => p.id.card().kind == crate::Kind::Hardware,
        Search::Connection => p.id.card().has_subtype("connection"),
        Search::RevealCopy(id) | Search::MillCopies(id) => id == p.id,
        Search::InstallCopy(id) => id == p.id && install::eligible(g, p),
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
        Search::Install => install::eligible(g, p),
    })
}

pub(super) fn start(g: &mut Game, source: Uid, search: Search) -> Result<()> {
    if matches!(
        search,
        Search::Install
            | Search::Hardware
            | Search::Connection
            | Search::TemporaryProgram(_)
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
    if let Search::TemporaryProgram(discount) | Search::Program { discount, .. } = search {
        g.runner_state.install_discount = discount;
    }
    if matches!(search, Search::Take | Search::RevealCopy(_)) && targets(g, search).next().is_none()
    {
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

pub(super) fn options(g: &Game, search: Search, offer: bool, out: &mut Vec<Action>) {
    if matches!(search, Search::MillCopies(_)) {
        out.extend(
            (-1..=targets(g, search).count() as i16).map(|n| Action::Runner(Choice::Amount(n))),
        );
    } else if offer {
        out.extend([true, false].map(|yes| Action::Runner(Choice::Confirm(yes))));
    } else {
        let mut cards: Vec<_> = targets(g, search).collect();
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
                if search.installs() || matches!(search, Search::RevealCopy(_)) {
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
            let ids: Vec<_> = targets(g, search).take(n as usize).map(|p| p.uid).collect();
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
            if !offer && targets(g, search).any(|p| p.uid == uid) =>
        {
            let mut card = g.take(uid)?;
            if search.installs() {
                card.faceup = true;
                if matches!(search, Search::TemporaryProgram(_)) {
                    g.runner_state.expiring_installs.push(uid);
                }
                g.shuffle(Runner);
                return install::begin(g, card);
            }
            if search != Search::Take {
                g.revealed.push(card.id);
            }
            card.faceup = false;
            if matches!(search, Search::RevealCopy(_)) {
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
            if matches!(search, Search::TemporaryProgram(_) | Search::Program { .. }) {
                g.runner_state.install_discount = 0;
            }
            g.shuffle(Runner);
            finish(g)
        }
        _ => Err(INVALID),
    }
}
