//! Grip trash payments and Buffer Drive's two independent abilities.
use super::{Action, Game, Phase, RUNNER, Side, card, credits};

/// The initial trash event consumes the limit even if no copy is installed.
pub(crate) fn first_trash(g: &mut Game) -> Option<usize> {
    if g.rig.first_grip.replace(g.serial) == Some(g.serial) {
        return None;
    }
    g.rig
        .pieces
        .iter()
        .position(|p| card(p.id).id == "buffer_drive")
}

pub(crate) fn start_payment(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    g.rig.pieces[slot].used = Some(g.serial);
    g.rig.carnivore = Some((slot, None));
    g.phase = Phase::AccessChoice;
    Ok(())
}

pub(crate) fn payment_options(g: &Game, out: &mut Vec<Action>) {
    let (_, first) = g.rig.carnivore.unwrap();
    for (i, &id) in g.hand(Side::Runner).iter().enumerate() {
        if Some(i) != first {
            out.push(Action {
                kind: "select",
                id: Some(id),
                hand: Some(i),
                purpose: Some("trash"),
                ..Action::default()
            });
        }
    }
}

pub(crate) fn payment(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut legal = Vec::new();
    payment_options(g, &mut legal);
    if !legal.contains(&a) {
        return Err("Invalid Carnivore grip payment");
    }
    let (slot, first) = g.rig.carnivore.unwrap();
    let i = a.hand.unwrap();
    let Some(j) = first else {
        g.rig.carnivore = Some((slot, Some(i)));
        return Ok(());
    };
    // The grip keeps its original indices until the simultaneous trash.
    // Heap order follows selection order rather than hand order.
    let paid = [g.hand(Side::Runner)[j], g.hand(Side::Runner)[i]];
    let start = g.discard[RUNNER].len();
    g.deal.runner.hand.remove(i.max(j));
    g.deal.runner.hand.remove(i.min(j));
    g.discard[RUNNER].extend(paid);
    g.rig.carnivore = None;
    // Access queues the hardware receipt until the grip cost is paid.
    // Settle it before any reaction to the simultaneous trash.
    credits::hardware_used(g)?;
    if crate::encounter::reactions::grip_trash(g, start, crate::encounter::Resume::Carnivore(slot))?
    {
        return Ok(());
    }
    crate::run::finish_carnivore(g, slot)
}

pub(super) fn activate(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    let id = super::remove_source(g, slot);
    g.servers.removed.push(id);
    g.rig.buffer = Some((id, g.phase));
    g.phase = Phase::RigChoice;
    Ok(())
}

pub(crate) fn options(g: &Game, start: Option<usize>, out: &mut Vec<Action>) {
    for (i, &id) in g.discard[RUNNER]
        .iter()
        .enumerate()
        .skip(start.unwrap_or(0))
    {
        out.push(Action {
            kind: "select",
            id: Some(id),
            heap: Some(i),
            purpose: Some("recover"),
            ..Action::default()
        });
    }
    if start.is_some() {
        out.push(Action {
            kind: "choice",
            mode: Some("decline"),
            purpose: Some("recover"),
            ..Action::default()
        });
    }
}

pub(crate) fn recover(g: &mut Game, start: Option<usize>, a: Action) -> Result<(), &'static str> {
    let mut legal = Vec::new();
    options(g, start, &mut legal);
    if !legal.contains(&a) {
        return Err("Invalid Buffer Drive selection");
    }
    if let Some(i) = a.heap {
        let id = super::remove_heap(g, i);
        if start.is_some() {
            g.deal.runner.deck.push(id);
        } else {
            g.deal.runner.deck.insert(0, id);
        }
        // Both uses of Buffer Drive finish on the selection. Declining
        // the optional bottom-of-stack effect spends no hardware use.
        credits::hardware_used(g)?;
    }
    if let Some((_, resume)) = g.rig.buffer.take() {
        g.phase = resume;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::encounter::{Resume, reactions};
    use crate::menu::test_game;

    fn menu(g: &Game) -> Vec<Action> {
        let mut out = Vec::new();
        g.actions(&mut out);
        out
    }

    fn play(g: &mut Game, select: impl Fn(&Action) -> bool) {
        let action = menu(g).into_iter().find(select).expect("missing action");
        g.apply(action).unwrap();
    }

    fn installed(hand: &[&str]) -> Game {
        let mut g = test_game(Side::Runner, hand, 4, 10);
        play(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        g
    }

    fn with_back(hand: &[&str]) -> Game {
        let mut g = installed(hand);
        crate::rig::place(&mut g, id("the_back").unwrap(), 0, None).unwrap();
        g.deal.corp.deck = vec![id("hedge_fund").unwrap()];
        for _ in 0..2 {
            play(&mut g, |a| a.kind == "continue");
        }
        g
    }

    #[test]
    fn hardware_use_settles_between_carnivore_payment_and_buffer_offer() {
        let mut g = with_back(&["carnivore", "sure_gamble", "buzzsaw"]);
        crate::rig::place(&mut g, id("buffer_drive").unwrap(), 0, None).unwrap();
        play(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        for _ in 0..7 {
            play(&mut g, |a| a.kind == "continue");
        }
        play(&mut g, |a| a.access_rig == Some(0));
        play(&mut g, |a| a.hand == Some(1));
        assert_eq!(g.rig.hardware_in_run, None);
        assert_eq!(g.rig.pieces[1].power, None);
        play(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.phase, Phase::Damage);
        assert!(g.discard[0].is_empty());
        assert_eq!(g.rig.pieces[1].power, Some(1));
        play(&mut g, |a| a.heap == Some(0));
        assert_eq!(g.discard[0], [id("hedge_fund").unwrap()]);
        assert_eq!(g.rig.pieces[1].power, Some(1));
    }

    #[test]
    fn carnivore_during_a_standalone_breach_does_not_consume_the_first_use() {
        let mut g = with_back(&["carnivore", "sure_gamble", "buzzsaw"]);
        crate::run::standalone_rd(&mut g).unwrap();
        play(&mut g, |a| a.access_rig == Some(0));
        play(&mut g, |a| a.hand == Some(1));
        play(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.discard[0], [id("hedge_fund").unwrap()]);
        assert_eq!(g.rig.hardware_in_run, None);
        assert_eq!(g.rig.pieces[1].power, None);
    }

    #[test]
    fn only_a_completed_buffer_recovery_during_a_run_uses_hardware() {
        let mut g = with_back(&["buffer_drive", "sure_gamble"]);
        play(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        assert!(reactions::take(&mut g, 1, false, Side::Runner, Resume::RunStart).unwrap());
        let mut accepted = g.clone();
        play(&mut accepted, |a| a.heap == Some(0));
        assert_eq!(accepted.rig.pieces[1].power, Some(1));
        play(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.rig.hardware_in_run, None);
        let phase = g.phase;
        play(&mut g, |a| a.kind == "ability" && a.rig == Some(0));
        assert_eq!(g.rig.pieces[0].id, id("the_back").unwrap());
        assert_eq!(g.rig.pieces[0].power, None);
        play(&mut g, |a| a.heap == Some(0));
        assert_eq!(g.rig.pieces[0].power, Some(1));
        assert_eq!(g.phase, phase);
    }

    #[test]
    fn flip_switch_counts_after_tag_reactions_or_just_before_run_end() {
        let mut g = with_back(&["flip_switch"]);
        crate::rig::place(&mut g, id("amanuensis").unwrap(), 0, None).unwrap();
        g.rig.pieces[2].power = Some(1);
        g.tags = 1;
        play(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        let mut jack = g.clone();
        play(&mut jack, |a| a.ability_mode == Some("jack-out"));
        assert!(jack.run.is_none());
        assert_eq!(jack.rig.pieces[0].power, Some(1));

        let phase = g.phase;
        play(&mut g, |a| a.ability_mode == Some("remove-tag"));
        assert_eq!(g.tags, 0);
        assert_eq!(g.rig.pieces[0].power, None);
        play(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.rig.pieces[0].power, Some(1));
        assert_eq!(g.phase, phase);
    }

    #[test]
    fn carnivore_can_replace_a_free_steal_and_pays_in_selected_order() {
        let mut g = installed(&["carnivore", "sure_gamble", "buzzsaw"]);
        let agenda = id("offworld_office").unwrap();
        g.deal.corp.deck = vec![agenda];
        for _ in 0..2 {
            play(&mut g, |a| a.kind == "continue");
        }
        play(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        for _ in 0..7 {
            play(&mut g, |a| a.kind == "continue");
        }
        assert!(menu(&g).iter().any(|a| a.access == Some("steal")));
        play(&mut g, |a| a.access_rig == Some(0));
        assert!(g.rig.limit_used(&g.rig.pieces[0], g.serial));
        let grip = g.deal.runner.hand.clone();
        play(&mut g, |a| a.hand == Some(1));
        assert_eq!(g.deal.runner.hand, grip);
        assert_eq!(menu(&g).len(), 1);
        assert_eq!(menu(&g)[0].hand, Some(0));
        play(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.discard[1], [grip[1], grip[0]]);
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(g.discard[0], [agenda]);
        assert_eq!(g.points[1], 0);
        assert_eq!(g.rig.pieces.len(), 1);
    }

    #[test]
    fn paid_buffer_removes_itself_and_returns_exact_heap_copy_to_top() {
        let mut g = installed(&["buffer_drive"]);
        let old = id("sure_gamble").unwrap();
        let chosen = id("buzzsaw").unwrap();
        g.discard[1] = vec![old, chosen, old];
        play(&mut g, |a| a.kind == "ability" && a.rig == Some(0));
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.servers.removed, [id("buffer_drive").unwrap()]);
        assert_eq!(
            crate::rig::focus_source(&g),
            Some(crate::tensor::focus::Source::RunnerRemoved)
        );
        assert_eq!(menu(&g).len(), 3);
        play(&mut g, |a| a.heap == Some(1));
        assert_eq!(g.deal.runner.deck[0], chosen);
        assert_eq!(g.discard[1], [old, old]);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn carnivore_waits_for_buffer_before_trashing_the_accessed_card() {
        let mut g = installed(&["carnivore", "buffer_drive", "strike_fund", "sure_gamble"]);
        let target = id("hedge_fund").unwrap();
        g.deal.corp.deck = vec![target];
        for _ in 0..2 {
            play(&mut g, |a| a.kind == "continue");
        }
        play(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        for _ in 0..2 {
            play(&mut g, |a| a.kind == "continue");
        }
        let credits = g.credits[RUNNER];
        play(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        for _ in 0..7 {
            play(&mut g, |a| a.kind == "continue");
        }
        play(&mut g, |a| a.access_rig == Some(0));
        play(&mut g, |a| a.hand == Some(0));
        play(&mut g, |a| a.hand == Some(1));
        assert_eq!(g.phase, Phase::Damage);
        assert!(g.discard[0].is_empty());
        assert_eq!(g.run.as_ref().unwrap().focused(&g), Some(target));
        play(&mut g, |a| a.rig == Some(1) && a.purpose == Some("order"));
        play(&mut g, |a| a.heap == Some(0));
        assert_eq!(g.discard[0], [target]);
        assert_eq!(g.discard[1], [id("sure_gamble").unwrap()]);
        assert_eq!(g.credits[RUNNER], credits);
        assert_eq!(g.deal.runner.deck.last(), Some(&id("strike_fund").unwrap()));
    }

    #[test]
    fn passive_buffer_only_recovers_cards_from_the_first_trash_batch() {
        let mut g = installed(&["buffer_drive", "sure_gamble", "buzzsaw", "cleaver"]);
        let older = id("overclock").unwrap();
        g.discard[1].push(older);
        assert!(reactions::take(&mut g, 2, false, Side::Runner, Resume::Install).unwrap());
        assert_eq!(menu(&g).len(), 3);
        assert!(!menu(&g).iter().any(|a| a.heap == Some(0)));
        let mut declined = g.clone();
        play(&mut declined, |a| a.mode == Some("decline"));
        assert_eq!(declined.discard[1].len(), 3);
        let bottom = g.discard[1][2];
        play(&mut g, |a| a.heap == Some(2));
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.deal.runner.deck.last(), Some(&bottom));
        for game in [&mut g, &mut declined] {
            assert!(!reactions::take(game, 1, false, Side::Runner, Resume::Install).unwrap());
            assert!(game.rig.limit_used(&game.rig.pieces[0], game.serial));
        }
    }

    #[test]
    fn buffer_can_cancel_exactly_one_of_two_identical_payouts() {
        let mut g = installed(&["buffer_drive", "strike_fund", "strike_fund"]);
        let credits = g.credits[RUNNER];
        assert!(reactions::take(&mut g, 2, false, Side::Runner, Resume::Install).unwrap());
        let order = menu(&g);
        // First card intrinsic, first-trash hardware, second card intrinsic.
        assert_eq!(
            (order[0].heap, order[1].rig, order[2].heap),
            (Some(0), Some(0), Some(1))
        );
        let mut paid = g.clone();
        paid.apply(order[0]).unwrap();
        play(&mut paid, |a| a.answer == Some(true));
        for game in [&mut g, &mut paid] {
            play(game, |a| a.rig == Some(0));
            play(game, |a| a.heap == Some(0));
            // The second copy now occupies heap slot 0 and still has a payout.
            play(game, |a| a.answer == Some(true));
            assert_eq!(game.phase, Phase::Response);
            assert_eq!(game.discard[1], [id("strike_fund").unwrap()]);
        }
        assert_eq!(g.credits[RUNNER], credits + 2);
        assert_eq!(paid.credits[RUNNER], credits + 4);
    }

    #[test]
    fn the_price_omits_recovered_card_and_older_heap_copies_from_install() {
        let mut g = installed(&["buffer_drive", "the_price"]);
        for _ in 0..2 {
            play(&mut g, |a| a.kind == "continue");
        }
        g.discard[1].push(id("gourmand").unwrap());
        g.deal.runner.deck = ["strike_fund", "gourmand", "leech", "sure_gamble"]
            .map(|name| id(name).unwrap())
            .into();
        play(&mut g, |a| a.kind == "play");
        play(&mut g, |a| a.rig == Some(0) && a.purpose == Some("order"));
        play(&mut g, |a| a.heap == Some(2));
        play(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.deal.runner.deck, [id("gourmand").unwrap()]);
        let installs: Vec<usize> = menu(&g).iter().filter_map(|a| a.heap).collect();
        assert_eq!(installs, [2]);
        play(&mut g, |a| a.heap == Some(2));
        assert_eq!(g.rig.pieces[1].id, id("leech").unwrap());
        assert_eq!(g.phase, Phase::Response);
    }
}
