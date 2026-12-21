//! Corp trash instructions from HQ and R&D, including sabotage. A discard
//! or resolving operation going to Archives isn't a trash receipt.
use super::{Action, Finish, Game, Result, Side, Source, Trash, Window, resume, triggers};

/// Slots refer to the original hand, in receipt order. Move the whole batch
/// before matching, and suspend the caller's choice until the window drains.
pub(crate) fn trash(g: &mut Game, slots: &[usize], public: bool, finish: Finish) -> Result {
    batch(g, slots, public, 0, finish)
}

/// A sabotage instruction moves selected HQ cards first, then the unseen
/// top of R&D. Only the HQ receipts can match Âu Cơ.
pub(crate) fn sabotage_trash(
    g: &mut Game,
    slots: &[usize],
    amount: usize,
    finish: Finish,
) -> Result {
    let rest = amount.checked_sub(slots.len()).ok_or("Too many HQ cards")?;
    batch(g, slots, false, rest, finish)
}

fn batch(g: &mut Game, slots: &[usize], public: bool, from_rd: usize, finish: Finish) -> Result {
    let hand = &g.deal.corp.hand;
    for (i, &slot) in slots.iter().enumerate() {
        if slot >= hand.len() || slots[..i].contains(&slot) {
            return Err("Invalid HQ trash selection");
        }
    }
    let first = g.discard[0].len();
    for (i, &slot) in slots.iter().enumerate() {
        let current = slot - slots[..i].iter().filter(|&&s| s < slot).count();
        g.reactions.hq_removed(current);
        let id = g.deal.corp.hand.remove(current);
        g.archive(id, public);
    }
    let from_rd = from_rd.min(g.deal.corp.deck.len());
    for _ in 0..from_rd {
        let id = g.deal.corp.deck.remove(0);
        g.archive(id, false);
    }
    // Rebase the breach from the actual batch, before trash listeners can
    // move a card. This covers ordinary HQ trash as well as sabotage.
    if let Some(run) = &mut g.run {
        use crate::run::AccessLocation;
        if let Some(AccessLocation::Hq(i)) = run.moved_access
            && let Some(j) = slots.iter().position(|&s| s == i)
        {
            run.moved_access = Some(AccessLocation::Archives(first + j));
        }
        if let Some(AccessLocation::Rd(i)) = run.moved_access
            && i < from_rd
        {
            run.moved_access = Some(AccessLocation::Archives(first + slots.len() + i));
        }
        run.leave_hq(slots);
        run.add_archives(first..g.discard[0].len());
        // Set-aside slots are already outside R&D. Sabotage during an
        // access reaction cannot move or renumber the card in that pile.
        if from_rd > 0 && !g.effect.aside_access {
            run.leave_top_rd(from_rd);
        }
    }
    let window = Window::new("trash", g.phase, finish);
    resolve(g, first, slots.len(), window)
}

/// Match oncePerTrash on the first *eligible* receipt. HQ cards precede
/// R&D cards, and each intrinsic precedes listeners for that receipt.
pub(crate) fn resolve(g: &mut Game, first: usize, from_hq: usize, mut window: Window) -> Result {
    let identity = Source::active_identity(g, Side::Corp);
    for slot in first..g.discard[0].len() {
        // Printed Corp trash abilities only pay out on Runner trash. Even
        // an inert ability is a distinct choice in a manual reaction window.
        if triggers(g.discard[0][slot]).trash {
            window.push(Source::archive(g, slot)?, "trash", |g, _| resume(g));
        }
        let Some(source) = identity else { continue };
        match triggers(source.id).on_trash {
            Some(Trash::Clones) if slot == first && from_hq > 0 => {
                window.push(source, "trash", power);
            }
            Some(Trash::Nuvem)
                if slot == first + from_hq
                    && g.active.is_corp()
                    && g.identity.corp_used != Some(g.serial) =>
            {
                window.push(source, "trash", |g, _| {
                    g.identity.corp_used = Some(g.serial);
                    g.credits[0] += 2;
                    resume(g)
                });
            }
            _ => {}
        }
    }
    window.start(g)
}

fn power(g: &mut Game, _: Action) -> Result {
    g.servers.clone_power = g
        .servers
        .clone_power
        .checked_add(1)
        .ok_or("Too much clone power")?;
    resume(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, game::Phase, menu::test_game};

    const CLONES: &str = "au_co_the_gold_standard_in_clones";

    fn done(g: &mut Game) -> Result {
        g.phase = Phase::Response;
        Ok(())
    }

    fn choices(g: &Game) -> Vec<Action> {
        let mut out = vec![];
        g.actions(&mut out);
        out
    }

    fn pick(g: &mut Game, find: impl Fn(&Action) -> bool) {
        let a = choices(g).into_iter().find(find).unwrap();
        g.apply(a).unwrap();
    }

    #[test]
    fn marrow_sabotage_uses_the_corp_turn_and_actual_trash_origin_for_nuvem() {
        let mut g = test_game(Side::Corp, &["the_basalt_spire", "hedge_fund"], 3, 9);
        g.identities[0] = id("nuvem_sa_law_of_the_land").unwrap();
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        g.servers.sites[3].root[0].advancement = 5;
        crate::rig::place(&mut g, id("marrow").unwrap(), 0, None).unwrap();
        let top = id("tocsin").unwrap();
        g.deal.corp.deck = vec![top, top];
        let funds = g.credits[0];
        pick(&mut g, |a| a.kind == "score");
        let mut hq = g.clone();
        pick(&mut hq, |a| a.hand == Some(0));
        assert_eq!(hq.discard[0], [id("hedge_fund").unwrap()]);
        assert_eq!(hq.credits[0], funds);

        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.discard[0], [top]);
        assert_eq!(g.credits[0], funds + 2);
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
        pick(&mut g, |a| a.kind == "ability" && a.corp_score == Some(0));
        assert_eq!(g.discard[0], [top, top]);
        assert_eq!(g.credits[0], funds + 2);
    }

    #[test]
    fn sabotage_matches_nuvem_once_after_the_first_rd_intrinsic() {
        let mut g = test_game(Side::Corp, &["nanoetching_matrix"], 3, 8);
        g.identities[0] = id("nuvem_sa_law_of_the_land").unwrap();
        g.deal.corp.deck = vec![id("vaporframe_fabricator").unwrap(); 2];
        g.phase = Phase::Effect;
        sabotage_trash(&mut g, &[0], 3, done).unwrap();
        let menu = choices(&g);
        assert_eq!(
            menu.iter().map(|a| a.archives).collect::<Vec<_>>(),
            [Some(0), Some(1), None, Some(2)]
        );
        assert_eq!(menu[2].id, Some(g.identities[0]));
        assert_eq!(g.credits[0], 8);
        pick(&mut g, |a| a.archives == Some(2));
        pick(&mut g, |a| a.archives == Some(1));
        pick(&mut g, |a| a.archives == Some(0));
        assert_eq!((g.phase, g.credits[0]), (Phase::Response, 10));

        let mut other = test_game(Side::Runner, &[], 4, 5);
        other.identities[0] = g.identities[0];
        other.deal.corp.deck = vec![id("tocsin").unwrap()];
        let funds = other.credits[0];
        sabotage_trash(&mut other, &[], 1, done).unwrap();
        assert_eq!(other.credits[0], funds);
    }

    #[test]
    fn finality_waits_for_esas_trash_order_before_initiating_the_run() {
        let mut g = test_game(Side::Runner, &["finality", "sure_gamble"], 4, 10);
        g.identities[0] = id(CLONES).unwrap();
        g.identities[1] = id("esa_afontov_eco_insurrectionist").unwrap();
        let asset = id("vaporframe_fabricator").unwrap();
        g.deal.corp.hand = vec![asset, id("spin_doctor").unwrap()];
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.hand == Some(1));

        assert!(g.run.is_none() && g.damage.is_some());
        assert_eq!((g.side, g.servers.clone_power), (Side::Corp, 0));
        assert_eq!(g.archives_public, [false, false]);
        let menu = choices(&g);
        assert_eq!(menu.len(), 2);
        assert_eq!((menu[0].archives, menu[0].id), (Some(0), Some(asset)));
        assert_eq!(menu[1].id, Some(g.identities[0]));
        for a in menu {
            assert_eq!(a.trigger, Some("trash"));
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.servers.clone_power, 1);
            assert!(branch.damage.is_none());
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::Initiation, Side::Runner)
            );
            assert_eq!(branch.run.as_ref().unwrap().server, "rd");
        }
    }

    #[test]
    fn chastushka_matches_hq_then_rd_before_the_run_ends() {
        let mut g = test_game(Side::Runner, &["chastushka"], 4, 10);
        g.identities[0] = id(CLONES).unwrap();
        let hq = id("nanoetching_matrix").unwrap();
        let rd = id("vaporframe_fabricator").unwrap();
        let blank = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![hq, blank];
        g.deal.corp.deck = vec![rd, blank, blank, blank];
        pick(&mut g, |a| a.kind == "play");
        for _ in 0..7 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.discard[0], [hq, rd, blank, blank]);
        assert_eq!(g.archives_public, [false; 4]);
        assert_eq!(
            choices(&g).iter().map(|a| a.archives).collect::<Vec<_>>(),
            [Some(0), None, Some(1)]
        );
        pick(&mut g, |a| a.archives == Some(1));
        assert!(g.run.is_some());
        assert_eq!(g.servers.clone_power, 0);
        pick(&mut g, |a| a.archives == Some(0));
        assert_eq!(g.servers.clone_power, 1);
        assert!(g.run.is_none());
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Runner));
    }

    #[test]
    fn one_clone_per_batch_and_each_archives_copy_once() {
        let asset = id("vaporframe_fabricator").unwrap();
        let mut g = test_game(Side::Corp, &[], 3, 10);
        g.identities[0] = id(CLONES).unwrap();
        g.phase = Phase::Effect;
        g.archive(asset, false);
        g.deal.corp.hand = vec![asset, asset];
        let mut other = g.clone();
        trash(&mut g, &[0, 1], false, done).unwrap();
        let menu = choices(&g);
        assert_eq!(
            menu.iter().map(|a| a.archives).collect::<Vec<_>>(),
            [Some(1), None, Some(2)]
        );
        for (i, &first) in menu.iter().enumerate() {
            let mut b = g.clone();
            b.apply(first).unwrap();
            assert_eq!(b.servers.clone_power, u8::from(i == 1));
            assert_eq!(choices(&b).len(), 2);
            assert!(b.clone().apply(first).is_err());
            b.apply(menu[(i + 1) % 3]).unwrap();
            assert_eq!(b.servers.clone_power, 1);
            assert!(!crate::reactions::ordering(&b));
        }
        other.deal.corp.hand[0] = id("hedge_fund").unwrap();
        trash(&mut other, &[0, 1], false, done).unwrap();
        assert_eq!(
            choices(&other)
                .iter()
                .map(|a| a.archives)
                .collect::<Vec<_>>(),
            [None, Some(2)]
        );
    }

    #[test]
    fn recycle_waits_for_both_trash_receipts_in_operation_and_score_windows() {
        for source in ["simulation_reset", "longevity_serum"] {
            let mut g = test_game(
                Side::Corp,
                &[source, "vaporframe_fabricator", "hedge_fund"],
                3,
                10,
            );
            g.identities[0] = id(CLONES).unwrap();
            let agenda = source == "longevity_serum";
            let play = choices(&g)
                .into_iter()
                .find(|a| {
                    a.kind == "play" && a.hand == Some(0) && (!agenda || a.server == Some("new"))
                })
                .unwrap();
            g.apply(play).unwrap();
            if agenda {
                g.servers.sites[3].root[0].advancement = 3;
                g.apply(choices(&g).into_iter().find(|a| a.kind == "score").unwrap())
                    .unwrap();
            }
            let phase = g.phase;
            let hand = choices(&g);
            g.apply(hand[0]).unwrap();
            g.apply(hand[1]).unwrap();
            let menu = choices(&g);
            assert_eq!(menu.len(), 2);
            assert!(menu.iter().all(|a| a.trigger == Some("trash")));
            for choice in menu {
                let mut branch = g.clone();
                branch.apply(choice).unwrap();
                assert_eq!((branch.phase, branch.servers.clone_power), (phase, 1));
                let recycle = choices(&branch);
                assert_eq!(
                    (recycle[0].archives, recycle[1].archives),
                    (Some(0), Some(1))
                );
                branch.apply(recycle[1]).unwrap();
                branch.apply(recycle[0]).unwrap();
                assert_eq!(branch.phase, Phase::Response);
                assert_eq!(branch.servers.clone_power, 1);
                assert!(branch.discard[0].is_empty());
                assert_eq!(branch.deal.corp.hand.len(), if agenda { 0 } else { 2 });
            }
        }
    }

    #[test]
    fn ryo_waits_for_the_corp_order_before_breaching_hq() {
        let mut g = test_game(Side::Runner, &[], 4, 10);
        g.identities[0] = id(CLONES).unwrap();
        g.identities[1] = id("ryo_phoenix_ono_out_of_the_ashes").unwrap();
        let hedge = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![id("nanoetching_matrix").unwrap(), hedge];
        let run = choices(&g)
            .into_iter()
            .find(|a| a.kind == "run" && a.server == Some("hq"))
            .unwrap();
        g.apply(run).unwrap();
        g.run.as_mut().unwrap().fired_subroutine = true;
        for _ in 0..7 {
            if g.phase == Phase::RigChoice {
                break;
            }
            g.apply(
                choices(&g)
                    .into_iter()
                    .find(|a| a.kind == "continue")
                    .unwrap(),
            )
            .unwrap();
        }
        let selected = choices(&g).into_iter().find(|a| a.hand == Some(0)).unwrap();
        g.apply(selected).unwrap();
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::RigChoice));
        assert_eq!(g.servers.clone_power, 0);
        assert_eq!(g.credits[1], 11);
        let menu = choices(&g);
        assert_eq!(menu.len(), 2);
        for choice in menu {
            assert_eq!(choice.trigger, Some("trash"));
            let mut fork = g.clone();
            fork.apply(choice).unwrap();
            assert_eq!((fork.side, fork.phase), (Side::Runner, Phase::Access));
            assert_eq!(fork.servers.clone_power, 1);
            assert_eq!(fork.credits[1], 11);
            assert_eq!(fork.deal.corp.hand, [hedge]);
        }
    }

    #[test]
    fn simultaneous_hq_trash_preserves_receipt_order_and_grants_one_counter() {
        let mut g = test_game(
            Side::Corp,
            &["nanoetching_matrix", "hedge_fund", "vaporframe_fabricator"],
            3,
            5,
        );
        let au_co = id(CLONES).unwrap();
        g.identities[0] = au_co;
        g.phase = Phase::Effect;
        let old = g.deal.corp.hand.clone();
        assert!(trash(&mut g, &[1, 1], false, done).is_err());
        assert_eq!(g.deal.corp.hand, old);
        trash(&mut g, &[2, 0], false, done).unwrap();
        assert_eq!(g.deal.corp.hand, [old[1]]);
        assert_eq!(g.discard[0], [old[2], old[0]]);
        let mut choices = vec![];
        g.actions(&mut choices);
        assert_eq!(choices.len(), 3);
        assert_eq!(choices[0].archives, Some(0));
        assert_eq!(choices[1].id, Some(au_co));
        assert_eq!(choices[2].archives, Some(1));
        g.apply(choices[1]).unwrap();
        assert_eq!(g.servers.clone_power, 1);
        g.actions(&mut choices);
        assert_eq!(choices.len(), 2);
        g.apply(choices[1]).unwrap();
        assert_eq!((g.servers.clone_power, g.phase), (1, Phase::Response));
    }
}
