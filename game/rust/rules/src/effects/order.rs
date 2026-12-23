//! Reorder a private prefix. In-place selections fix one position at a time.
//! A deferred order returns the whole prefix only when every position is fixed.
use super::*;

pub(super) fn begin(
    g: &mut Game,
    source: Uid,
    side: Side,
    count: u8,
    public_count: bool,
) -> Result<()> {
    let count = count.min(u8::try_from(g.corp.deck.len()).unwrap_or(u8::MAX));
    g.look_at_top(side, Corp, count.into(), public_count);
    next(g, source, side, count)
}

pub(crate) fn look(g: &mut Game, side: Side, count: u8) {
    g.look_at_top(side, Corp, count.into(), true);
}

pub(crate) fn next(g: &mut Game, source: Uid, side: Side, count: u8) -> Result<()> {
    let n = usize::from(count);
    let complete = g.selected.len() + 1 >= n;
    let deferred = matches!(
        g.piece(source)
            .and_then(|p| definition(p.id))
            .and_then(|d| d.order_rule),
        Some(trace7_cards::orders::Rule::DeferredOrder)
    );
    if !deferred || complete {
        // A grouped answer supplies its earlier selections in g.selected.
        // Prefixes already fixed by individual choices have zero displacement.
        let cards = g.corp.deck.get_mut(..n).ok_or("Missing cards in R&D")?;
        arrange(cards, &g.selected)?;
    }
    if complete {
        if deferred {
            // Returning cards to the deck issues new private handles, even
            // for an unchanged order or a single remaining card. Putting
            // the last card back first preserves the selected orientation.
            let ordered: Vec<_> = g.corp.deck.drain(..n).collect();
            for card in ordered.into_iter().rev() {
                g.place_in_deck(card, false);
            }
        }
        g.selected.clear();
        Ok(())
    } else {
        let owner = g
            .piece(source)
            .ok_or("Missing ordering source")?
            .id
            .card()
            .side;
        g.ask(side, owner, source, Effect::OrderRd { side, count })
    }
}

pub(crate) fn options(g: &Game, count: u8, out: &mut Vec<Action>) {
    let remaining = g
        .corp
        .deck
        .iter()
        .take(usize::from(count))
        .filter(|p| !g.selected.contains(&p.uid));
    if g.side == Corp {
        // Corp pick menus sort by print ID and quote positions separately.
        let mut copies: Vec<_> = remaining.collect();
        copies.sort_by_key(|p| p.id.name());
        out.extend(copies.into_iter().map(|p| Action::Select(p.uid)));
    } else {
        out.extend(remaining.map(|p| Action::Select(p.uid)));
    }
}

pub(super) fn select(g: &mut Game, source: Uid, side: Side, count: u8, uid: Uid) -> Result<()> {
    g.selected.push(uid);
    next(g, source, side, count)
}

pub(crate) fn arrange(cards: &mut [Piece], selected: &[Uid]) -> Result<()> {
    if selected.len() > cards.len() {
        return Err("Too many cards in order");
    }
    for (i, uid) in selected.iter().enumerate() {
        let rest = &mut cards[i..];
        let n = rest
            .iter()
            .position(|p| p.uid == *uid)
            .ok_or("Not in the remaining cards")?;
        rest[..=n].rotate_right(1);
    }
    Ok(())
}

pub(super) fn inspect_stack(g: &mut Game, source: Uid, n: u16) -> Result<()> {
    let count = usize::from(n).min(g.runner.deck.len());
    if count == 0 {
        return Ok(());
    }
    g.note_prefix(Corp, Runner, count);
    g.ask(
        Corp,
        Corp,
        source,
        Effect::TrashThenOrderStack(count as u16),
    )
}

pub(super) fn trash_stack(g: &mut Game, source: Uid, n: u16, uid: Uid) -> Result<()> {
    let remaining = g
        .runner
        .deck
        .iter()
        .take(usize::from(n))
        .filter(|p| p.uid != uid)
        .map(|p| p.uid)
        .collect();
    g.queue.push(Task::OrderAfterTrash {
        source,
        remaining,
        runner: false,
    });
    g.trash_by(Corp, uid)
}

pub(super) fn resume_stack(
    g: &mut Game,
    source: Uid,
    remaining: &[Uid],
    runner: bool,
) -> Result<()> {
    // A trash reaction can draw or shuffle. Never let a stale order reveal
    // cards outside the prefix the player inspected before that reaction.
    if remaining.len() <= 1
        || !g
            .runner
            .deck
            .iter()
            .take(remaining.len())
            .map(|p| p.uid)
            .eq(remaining.iter().copied())
    {
        return Ok(());
    }
    let count = u16::try_from(remaining.len()).map_err(|_| "Invalid stack order")?;
    if runner {
        super::pile::begin(
            g,
            source,
            cards::selection::RunnerPile::OrderPrefix {
                count: u8::try_from(count).map_err(|_| "Invalid stack order")?,
                bottom: false,
            },
        )
    } else {
        g.ask(Corp, Corp, source, Effect::OrderStack(count))
    }
}

impl Game {
    /// The Runner orders the remaining stack. A Corp inspection instead
    /// shows the fixed prefix as progress and numbers the entire inspected set.
    pub fn stack_pick_position(&self, uid: Uid) -> Option<usize> {
        let prompt = self.prompt?;
        let count = match prompt.effect {
            Effect::OrderStack(count) | Effect::TrashThenOrderStack(count) => usize::from(count),
            _ => return None,
        };
        let picked = self.selected.len();
        let offset = if prompt.owner == Corp { picked } else { 0 };
        let remaining = self.runner.deck.get(picked..count)?;
        let i = remaining.iter().position(|p| p.uid == uid)?;
        Some(offset + i + 1)
    }
}

pub(super) fn order_stack(
    g: &mut Game,
    source: Uid,
    owner: Side,
    count: u16,
    uid: Uid,
) -> Result<()> {
    g.selected.push(uid);
    let cards = g
        .runner
        .deck
        .get_mut(..usize::from(count))
        .ok_or("Missing stack cards")?;
    arrange(cards, &g.selected)?;
    g.runner_state.stack.changed();
    if g.selected.len() + 1 < cards.len() {
        g.ask(owner, owner, source, Effect::OrderStack(count))
    } else {
        g.selected.clear();
        Ok(())
    }
}

use trace7_cards::selection::Sift;

pub(super) fn sift(g: &mut Game, source: Uid, count: u8, step: Sift) -> Result<()> {
    let count = count.min(u8::try_from(g.corp.deck.len()).unwrap_or(u8::MAX));
    if count == 0 {
        return Ok(());
    }
    if step == Sift::Trash {
        look(g, Corp, count);
    }
    g.ask(Corp, Corp, source, Effect::SiftRd { count, step })
}

pub(super) fn sift_select(
    g: &mut Game,
    source: Uid,
    count: u8,
    step: Sift,
    uid: Uid,
) -> Result<()> {
    let top = g
        .corp
        .deck
        .get(..usize::from(count))
        .ok_or("Missing cards in R&D")?;
    let index = top
        .iter()
        .position(|p| p.uid == uid)
        .ok_or("Missing R&D target")?;
    let print = top[index].id;
    match step {
        Sift::Trash => {
            g.effects(
                Corp,
                source,
                &[Effect::SiftRd {
                    count: count - 1,
                    step: Sift::Recover(print),
                }],
            )?;
            g.trash_installed(Some(Corp), uid)
        }
        Sift::Recover(trashed) => {
            let card = g.corp.deck.remove(index);
            g.give_to_hand(card, crate::Location::Deck);
            sift(
                g,
                source,
                count - 1,
                Sift::Arrange {
                    trashed,
                    added: print,
                },
            )
        }
        Sift::Arrange { .. } => {
            // Preserve the original positions while the player orders the
            // remaining cards. Manual timing also confirms the last card.
            g.selected.push(uid);
            if g.selected.len() < top.len() {
                return sift(g, source, count, step);
            }
            arrange(&mut g.corp.deck[..usize::from(count)], &g.selected)?;
            g.selected.clear();
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, restore, table};

    #[test]
    fn returning_an_order_renews_only_the_committed_prefix_in_reverse() {
        for (print, side, returns) in [
            ("cataloguer", Runner, true),
            ("knowledge_seeker", Corp, true),
            ("shiro", Corp, false),
        ] {
            let mut g = table();
            let source = install(&mut g, print);
            let top = g.corp.deck[..4].to_vec();
            let handles = g.next_handle();
            let order = [top[2].uid, top[0].uid, top[1].uid];
            begin(&mut g, source, side, 3, true).unwrap();
            let mut batch = g.clone();
            batch.apply_picks(order.to_vec()).unwrap();
            g.apply(Action::Select(order[0])).unwrap();
            assert_eq!(
                g.corp.deck[0].uid,
                if returns { top[0].uid } else { order[0] }
            );
            assert_eq!(g.next_handle(), handles);
            let mut resumed = restore(&g);
            resumed.apply(Action::Select(order[1])).unwrap();
            for final_game in [batch, resumed] {
                assert_eq!(
                    final_game.next_handle(),
                    handles + if returns { 3 } else { 0 }
                );
                for (i, uid) in order.into_iter().enumerate() {
                    let p = &final_game.corp.deck[i];
                    assert_eq!(p.uid, uid);
                    let expected = if returns {
                        handles + 2 - i as u64
                    } else {
                        top.iter().find(|old| old.uid == uid).unwrap().handle
                    };
                    assert_eq!(p.handle, expected);
                }
                assert_eq!(final_game.corp.deck[3].handle, top[3].handle);
            }
        }
    }
}
