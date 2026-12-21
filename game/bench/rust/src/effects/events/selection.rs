//! Resolve the whole pick group before changing its source pile. Grip
//! selections distinguish physical copies, Harmony excludes a whole title.
use super::*;

pub(super) fn harmony_options(g: &Game, out: &mut Vec<Action>) {
    let heap = &g.discard[1];
    for (i, &id) in heap.iter().enumerate() {
        if !g.effect.selected.iter().any(|&slot| heap[slot] == id) {
            out.push(Action {
                kind: "select",
                id: Some(id),
                heap: Some(i),
                purpose: Some("recover"),
                ..Default::default()
            });
        }
    }
    if !out.is_empty() {
        out.push(choice("decline", Some("recover")));
    }
}

pub(super) fn harmony(g: &mut Game, selected: Option<usize>) {
    if let Some(i) = selected {
        g.effect.selected.push(i);
        if g.effect.selected.len() < 5
            && g.discard[1]
                .iter()
                .any(|id| !g.effect.selected.iter().any(|&k| g.discard[1][k] == *id))
        {
            return;
        }
    }
    // Move each card to the *top* in selection order before shuffling.
    let mut pending = std::mem::take(&mut g.effect.selected);
    while !pending.is_empty() {
        let slot = pending.remove(0);
        let id = rig::remove_heap(g, slot);
        g.deal.runner.deck.insert(0, id);
        for i in &mut pending {
            *i -= usize::from(*i > slot);
        }
    }
    shuffle_stack(g);
    finish(g);
}

fn eligible(g: &Game, id: CardId) -> bool {
    rig::programs::matches(id, g.effect.first_mode.unwrap())
}

pub(super) fn meeting_options(g: &Game, out: &mut Vec<Action>) {
    match g.effect.mode {
        None if g.effect.first_mode.is_none() => out.extend(text_pair()),
        None => out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            ..Default::default()
        })),
        Some("search") => {
            for (i, &id) in g.deal.runner.deck.iter().enumerate() {
                if card(id).kind == Kind::Resource && eligible(g, id) {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        stack_slot: Some(i),
                        purpose: Some("recover"),
                        ..Default::default()
                    });
                }
            }
            out.sort_by_key(crate::menu::search_key);
            out.push(choice("decline", Some("recover")));
        }
        _ => {
            for (i, &id) in g.deal.runner.hand.iter().enumerate() {
                if eligible(g, id) && !g.effect.selected.contains(&i) {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        hand: Some(i),
                        ..Default::default()
                    });
                }
            }
            out.push(choice("decline", None));
        }
    }
}

pub(super) fn meeting(g: &mut Game, a: Action) -> Result<(), &'static str> {
    match g.effect.mode {
        None if g.effect.first_mode.is_none() => {
            g.effect.first_mode = Some(if a.first_option.ok_or("Missing resource subtype")? {
                "connection"
            } else {
                "virtual"
            });
            return Ok(());
        }
        None => {
            if a.answer.ok_or("Missing optional resource search")? {
                if g.deal
                    .runner
                    .deck
                    .iter()
                    .any(|&id| card(id).kind == Kind::Resource && eligible(g, id))
                {
                    g.effect.mode = Some("search");
                    return Ok(());
                }
                shuffle_stack(g);
            }
        }
        Some("search") => {
            let pick = a.stack_slot.map(|i| g.deal.runner.deck.remove(i));
            shuffle_stack(g);
            if let Some(id) = pick {
                g.deal.runner.hand.push(id);
            }
        }
        _ => {
            if let Some(i) = a.hand {
                g.effect.selected.push(i);
            } else {
                reveal(g);
                return Ok(());
            }
        }
    }
    if g.deal
        .runner
        .hand
        .iter()
        .enumerate()
        .any(|(i, &id)| eligible(g, id) && !g.effect.selected.contains(&i))
    {
        g.effect.mode = Some("reveal");
    } else {
        reveal(g);
    }
    Ok(())
}

fn reveal(g: &mut Game) {
    g.credits[1] += g.effect.selected.len() as i16;
    finish(g);
}

// Sample without replacement in the oracle's order, even for a singleton.
// Publish only the revealed print and menu order, never its private HQ index.
pub(super) fn burner(g: &mut Game) {
    let mut slots: Vec<usize> = (0..g.deal.corp.hand.len()).collect();
    if slots.is_empty() {
        return crate::run::finish(g);
    }
    for _ in 0..slots.len().min(3) {
        if let Some(trace) = &mut g.samples {
            trace.push(slots.len());
        }
        g.effect
            .selected
            .push(slots.remove(g.deal.chance.random(slots.len())));
    }
    g.phase = Phase::Effect;
}

pub(super) fn burner_options(g: &Game, out: &mut Vec<Action>) {
    if g.effect.hand.is_some() {
        out.extend(text_pair());
    } else {
        for &slot in &g.effect.selected {
            out.push(Action {
                kind: "choice",
                id: Some(g.deal.corp.hand[slot]),
                stack_slot: Some(slot),
                ..Default::default()
            });
        }
    }
}

pub(super) fn place(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if let Some(slot) = g.effect.hand.take() {
        let id = g.deal.corp.hand.remove(slot);
        if a.first_option.ok_or("Missing R&D placement")? {
            g.deal.corp.deck.insert(0, id);
        } else {
            g.deal.corp.deck.push(id);
        }
        if g.effect.mode.is_some() || g.effect.selected.is_empty() {
            crate::run::finish(g);
        } else {
            g.effect.mode = Some("second");
            for k in &mut g.effect.selected {
                *k -= usize::from(*k > slot);
            }
        }
    } else {
        let slot = a.stack_slot.ok_or("Missing revealed HQ card")?;
        let i = g
            .effect
            .selected
            .iter()
            .position(|&n| n == slot)
            .ok_or("Card outside Burner sample")?;
        g.effect.hand = Some(g.effect.selected.remove(i));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game};

    fn menu(g: &Game) -> Vec<Action> {
        let mut out = vec![];
        g.actions(&mut out);
        out
    }
    fn play_first(g: &mut Game) {
        let play = menu(g)
            .into_iter()
            .find(|a| a.kind == "play" && a.hand == Some(0))
            .unwrap();
        g.apply(play).unwrap();
    }

    #[test]
    fn harmony_selects_distinct_titles_and_removes_the_event_even_on_decline() {
        let mut g = test_game(Side::Runner, &["harmony_ar_therapy"], 4, 10);
        let funds = id("sure_gamble").unwrap();
        let program = id("unity").unwrap();
        g.discard[1] = vec![funds, program, funds];
        let n = g.deal.runner.deck.len();
        play_first(&mut g);
        assert_eq!(menu(&g).len(), 4);
        g.apply(menu(&g)[2]).unwrap();
        assert_eq!(menu(&g).len(), 2);
        assert_eq!(menu(&g)[0].id, Some(program));
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(g.discard[1], [funds, program]);
        assert_eq!(g.deal.runner.deck.len(), n + 1);
        assert_eq!(g.servers.removed, [id("harmony_ar_therapy").unwrap()]);
    }

    #[test]
    fn meeting_can_reveal_both_physical_copies_after_searching_for_one() {
        let mut g = test_game(
            Side::Runner,
            &["meeting_of_minds", "dr_nuka_vrolyck"],
            4,
            10,
        );
        let dr = id("dr_nuka_vrolyck").unwrap();
        g.deal.runner.deck = vec![id("unity").unwrap(), dr, id("sure_gamble").unwrap()];
        play_first(&mut g);
        let credits = g.credits[1];
        for _ in 0..3 {
            g.apply(menu(&g)[0]).unwrap();
        }
        assert_eq!(g.deal.runner.hand, [dr, dr]);
        assert_eq!(menu(&g).len(), 3);
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(menu(&g)[0].hand, Some(0));
        assert_eq!(g.credits[1], credits);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!((g.phase, g.credits[1]), (Phase::Response, credits + 2));
        assert_eq!(g.deal.runner.hand, [dr, dr]);
    }

    #[test]
    fn burner_reveals_prints_only_and_places_two_distinct_cards_on_the_same_end() {
        let mut g = test_game(Side::Runner, &[], 4, 10);
        g.deal.corp.hand = ["hedge_fund", "palisade", "nico_campaign", "tithe"]
            .map(|s| id(s).unwrap())
            .to_vec();
        g.deal.runner.hand.push(id("burner").unwrap());
        play_first(&mut g);
        g.run.as_mut().unwrap().successful = true;
        g.samples = Some(vec![]);
        burner(&mut g);
        let choices = menu(&g);
        assert_eq!(choices.len(), 3);
        assert!(
            choices
                .iter()
                .all(|a| a.hand.is_none() && a.deck_position.is_none())
        );
        assert_eq!(g.samples.as_deref(), Some(&[4, 3, 2][..]));
        for prior in choices.iter().take(2) {
            let a = menu(&g)[0];
            assert_eq!(a.id, prior.id);
            g.apply(a).unwrap();
            g.apply(menu(&g)[0]).unwrap();
        }
        assert_eq!(
            &g.deal.corp.deck[..2],
            &[choices[1].id.unwrap(), choices[0].id.unwrap()]
        );
        assert_eq!(g.deal.corp.hand.len(), 2);
        assert!(g.deal.corp.hand.contains(&choices[2].id.unwrap()));
        assert!(g.run.is_none());
    }
}
