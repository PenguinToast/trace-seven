use super::*;
use crate::{
    Side::Runner,
    id,
    test_support::{install, restore, table},
};
use trace7_cards::orders::modes::ModeId;

#[test]
fn split_rez_discount_cannot_pay_the_per_subroutine_fee() {
    for (allowance, paid) in [(3, 1), (2, 1), (1, 1), (0, 2)] {
        let mut g = table();
        install(&mut g, "hernando_cortez");
        let ice = install(&mut g, "ice_wall");
        g.piece_mut(ice).unwrap().rezzed = false;
        g.corp.credits = 10;
        install::rez(&mut g, ice, allowance, None).unwrap();
        let mut decline = restore(&g);
        decline.apply(Action::Answer(false)).unwrap();
        assert_eq!(decline.corp.credits, 10);
        assert!(!decline.piece(ice).unwrap().rezzed);
        assert!(decline.piece(ice).unwrap().runner_seen);
        let mut g = restore(&g);
        g.apply(Action::Answer(true)).unwrap();
        assert!(g.piece(ice).unwrap().rezzed);
        assert_eq!(g.corp.credits, 10 - paid);
    }
}

#[test]
fn split_uses_the_same_affordability_boundary_before_and_after_an_answer() {
    // Eleven printed credits, less two from the install allowance, plus
    // three additional credits. Cortez is active on both sides of twelve.
    for pool in [11, 12, 13] {
        let mut g = table();
        g.side = Corp;
        g.active = Corp;
        install(&mut g, "hernando_cortez");
        let uid = install(&mut g, "heimdall_2_0");
        g.piece_mut(uid).unwrap().rezzed = false;
        g.corp.credits = pool;
        assert_eq!(
            g.discounted_rez_cost(g.piece(uid).unwrap(), 2),
            (pool >= 12).then_some(12)
        );
        install::rez(&mut g, uid, 2, None).unwrap();
        if pool < 12 {
            assert!(g.prompt.is_none());
            assert!(g.piece(uid).unwrap().runner_seen);
            assert_eq!(g.corp.credits, pool);
            continue;
        }
        for accept in [false, true] {
            for mut branch in [g.clone(), restore(&g)] {
                branch.apply(Action::Answer(accept)).unwrap();
                assert_eq!(branch.piece(uid).unwrap().rezzed, accept);
                assert_eq!(branch.corp.credits, pool - if accept { 12 } else { 0 });
            }
        }
    }
}

fn scored(g: &mut Game, print: &str) -> Uid {
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id(print).unwrap();
    agenda.faceup = true;
    let chosen = agenda.uid;
    g.corp.scored.push(agenda);
    g.corp.points = 2;
    chosen
}

#[test]
fn forfeit_applies_only_to_the_remaining_rez_cost_after_a_split() {
    // Biawak reduces the ordinary cost by up to 10. Tithonium replaces
    // it entirely. Neither can pay Cortez's three additional credits.
    for (print, allowance, reduction) in [("biawak", 5, 9), ("tithonium", 1, 8)] {
        let mut g = table();
        g.side = Corp;
        g.active = Corp;
        install(&mut g, "hernando_cortez");
        let ice = install(&mut g, print);
        g.piece_mut(ice).unwrap().rezzed = false;
        let chosen = scored(&mut g, "offworld_office");
        g.corp.credits = 10;
        install::rez(&mut g, ice, allowance, None).unwrap();
        g.apply(Action::Answer(true)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.actions(), [Action::Select(chosen)]);
        g.begin_recording();
        g.apply(Action::Select(chosen)).unwrap();
        assert!(g.piece(ice).unwrap().rezzed);
        assert_eq!((g.corp.credits, g.corp.points), (7, 0));
        assert!(g.activity().modifiers.iter().any(|m| matches!(
            *m, crate::ModifierChange::AdditionalRez {
                paid: 3, cost: crate::AdditionalRez::ForfeitDiscount { amount, .. }, ..
            } if amount == -reduction
        )));
    }
}

#[test]
fn ignoring_the_rez_cost_still_offers_the_additional_fee_but_ignoring_credits_does_not() {
    let mut g = table();
    g.side = Corp;
    g.active = Corp;
    install(&mut g, "xanadu");
    install(&mut g, "hernando_cortez");
    let ice = install(&mut g, "ice_wall");
    g.piece_mut(ice).unwrap().rezzed = false;
    g.corp.credits = 10;

    let mut remote = restore(&g);
    let source = scored(&mut remote, "remote_enforcement");
    install::after(&mut remote, source, ice).unwrap();
    let Some(Effect::Corp(CorpEffect::SelectCards(cards::Selection::OptionalRez {
        uid,
        discount,
    }))) = remote.prompt.map(|p| p.effect)
    else {
        panic!("Missing priced rez offer");
    };
    assert_eq!((uid, discount), (ice, 2));
    assert_eq!(
        remote.discounted_rez_cost(remote.piece(ice).unwrap(), discount),
        Some(1)
    );
    let mut declined = restore(&remote);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.corp.credits, 10);
    assert!(!declined.piece(ice).unwrap().rezzed);

    let mut paid = restore(&remote);
    paid.begin_recording();
    paid.apply(Action::Answer(true)).unwrap();
    assert_eq!(paid.corp.credits, 9);
    assert!(paid.piece(ice).unwrap().rezzed);
    assert!(paid.activity().modifiers.iter().any(|m| matches!(
        m,
        crate::ModifierChange::Price {
            base: 1,
            paid: 1,
            amount: -2,
            ..
        }
    )));

    g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    let ob = g.corp.identity.uid;
    g.begin_recording();
    install::after(&mut g, ob, ice).unwrap();
    assert_eq!(g.corp.credits, 10);
    assert!(g.piece(ice).unwrap().rezzed);
    assert!(g.activity().events.iter().any(|e| matches!(
        e.fact, crate::Occurrence::Rezzed { card, paid: 0 } if card.uid == ice
    )));
}

#[test]
fn uninstall_rez_checks_the_target_and_collects_both_the_fee_and_the_forfeit() {
    for can_forfeit in [false, true] {
        let mut g = table();
        let member = install(&mut g, "muertos_gang_member");
        install(&mut g, "hernando_cortez");
        let wall = install(&mut g, "ice_wall");
        let archer = install(&mut g, "archer");
        for uid in [wall, archer] {
            g.piece_mut(uid).unwrap().rezzed = false;
        }
        let agenda = can_forfeit.then(|| scored(&mut g, "offworld_office"));
        g.corp.credits = 10;
        g.trash(member).unwrap();
        g.settle().unwrap();
        assert!(g.actions().contains(&Action::Select(wall)));
        assert_eq!(g.actions().contains(&Action::Select(archer)), can_forfeit);
        if let Some(agenda) = agenda {
            g.apply(Action::Select(archer)).unwrap();
            let mut g = restore(&g);
            assert_eq!(g.actions(), [Action::Select(agenda)]);
            g.begin_recording();
            g.apply(Action::Select(agenda)).unwrap();
            assert!(g.piece(archer).unwrap().rezzed);
            assert_eq!((g.corp.credits, g.corp.points), (6, 0));
            assert!(g.activity().modifiers.iter().any(|m| matches!(
                m,
                crate::ModifierChange::AdditionalRez {
                    paid: 4,
                    cost: crate::AdditionalRez::Forfeit(_),
                    ..
                }
            )));
        }
    }
}

#[test]
fn waiving_credit_costs_does_not_force_a_random_hq_trash() {
    let mut g = table();
    let mut current = g.runner.hand.pop().unwrap();
    current.id = id("hacktivist_meeting").unwrap();
    g.play_card(current).unwrap();
    g.settle().unwrap();
    g.corp.identity.id = id("ob_superheavy_logistics_extract_export_excel").unwrap();
    let ob = g.corp.identity.uid;
    let pad = install(&mut g, "pad_campaign");
    g.piece_mut(pad).unwrap().rezzed = false;
    let hand = g.corp.hand.len();
    install::after(&mut g, ob, pad).unwrap();
    for accept in [true, false] {
        let mut next = restore(&g);
        next.apply(Action::Answer(accept)).unwrap();
        assert_eq!(next.piece(pad).unwrap().rezzed, accept);
        assert_eq!(next.corp.credits, g.corp.credits);
        assert_eq!(next.corp.hand.len(), hand - usize::from(accept));
    }
}

fn play(g: &mut Game, name: &str) -> Uid {
    g.side = Corp;
    g.active = Corp;
    let mut card = g.corp.hand.pop().unwrap();
    card.id = id(name).unwrap();
    let uid = card.uid;
    g.play_card(card).unwrap();
    g.settle().unwrap();
    uid
}

fn taxed_remote() -> Game {
    let mut g = table();
    let tax = install(&mut g, "diwan");
    g.runner_state.designated.push((tax, "remote1".into()));
    install(&mut g, "palisade");
    let mut site = crate::Server::new("remote1".into());
    site.ice
        .push(g.server_mut("hq").unwrap().ice.pop().unwrap());
    g.servers.push(site);
    g.next_remote = 2;
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g
}

fn install_debit(g: &Game, uid: Uid) -> i16 {
    g.activity()
        .transactions()
        .filter(|t| t.purpose == Some(crate::PaymentReason::Install(uid)))
        .map(|t| -t.delta)
        .sum()
}

#[test]
fn the_signed_destination_preserves_the_waiver_through_replacement() {
    // One credit for position and one for Diwan. Priority Construction
    // chooses the ordinary site even when the Corp has no credits.
    for (operation, quoted, paid) in [
        ("lateral_growth", 2, 2),
        ("interns", 1, 1),
        ("priority_construction", 2, 0),
    ] {
        let mut g = taxed_remote();
        g.corp.hand[0].id = id("ice_wall").unwrap();
        let uid = g.corp.hand[0].uid;
        play(&mut g, operation);
        g.corp.credits = paid;
        g.apply(Action::Select(uid)).unwrap();
        let action = Action::Install {
            uid,
            server: Some("remote1".into()),
            cost: quoted,
        };
        assert!(g.actions().contains(&action), "{operation}");
        let guard = g.server("remote1").unwrap().ice[0].uid;
        let signed = serde_json::to_value(g.click_terms(&action)).unwrap();
        assert_eq!(signed["install"]["server"]["price"], quoted);
        assert_eq!(signed["install"]["server"]["minimum"], quoted - paid);
        for parent in [g.clone(), restore(&g)] {
            let offer = crate::view::action(&parent, &action);
            assert_eq!(offer["installCost"], paid);
            assert_eq!(offer["serverInstall"]["cost"], paid);
            assert_eq!(offer["serverInstall"]["minimum"], 0);
            for remove in [false, true] {
                let mut branch = parent.clone();
                let order = if remove { vec![guard] } else { vec![] };
                branch.check_install_plan(&action, &order).unwrap();
                branch.begin_recording();
                branch.apply_install_plan(action.clone(), order).unwrap();
                let row = &branch.server("remote1").unwrap().ice;
                assert_eq!(row.last().unwrap().uid, uid);
                assert_eq!(row.len(), if remove { 1 } else { 2 });
                assert_eq!(branch.corp.discard.iter().any(|p| p.uid == guard), remove);
                // Removing the last layer saves position, never Diwan.
                let charge = if remove { paid.min(1) } else { paid };
                assert_eq!(
                    offer["serverInstall"]["costsByRemoval"][usize::from(remove)],
                    charge
                );
                assert_eq!(install_debit(&branch, uid), charge);
                assert_eq!(branch.corp.credits, paid - charge);
            }
        }
        g.apply(action).unwrap();
        for mut branch in [g.clone(), restore(&g)] {
            branch.begin_recording();
            branch.apply(Action::Answer(false)).unwrap();
            assert_eq!(branch.server("remote1").unwrap().ice[1].uid, uid);
            assert_eq!(branch.corp.credits, 0);
            assert_eq!(install_debit(&branch, uid), paid);
        }
    }
}

#[test]
fn a_split_reserves_the_full_install_before_spending_the_allowance() {
    let mut g = taxed_remote();
    let grid = install(&mut g, "tucana");
    g.corp.deck[0].id = id("enigma").unwrap();
    let uid = g.corp.deck[0].uid;
    g.manual_funding[Corp as usize] = true;
    g.corp.credits = 4;
    install::choose(&mut g, grid, uid, Deck).unwrap();
    // The destination offers the lowest install price. Keeping every
    // credit of the allowance for rez still costs two to install.
    let action = Action::Install {
        uid,
        server: Some("remote1".into()),
        cost: 1,
    };
    let offer = crate::view::action(&g, &action);
    assert!(offer.get("installCost").is_none());
    assert!(offer["serverInstall"].get("cost").is_none());
    assert!(offer["serverInstall"].get("costsByRemoval").is_none());
    assert_eq!(offer["serverInstall"]["minimum"], 0);
    let mut grouped = restore(&g);
    grouped.apply_install_plan(action.clone(), vec![]).unwrap();
    g.apply(action).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(grouped.actions(), g.actions());
    for (allocation, install, rez) in [(0, 2, 0), (1, 1, 1), (3, 1, 3)] {
        for mut branch in [g.clone(), restore(&g), grouped.clone(), restore(&grouped)] {
            branch.begin_recording();
            branch
                .apply(Action::CorpChoice(Choice::Amount(allocation)))
                .unwrap();
            assert_eq!(install_debit(&branch, uid), install);
            assert_eq!(branch.corp.credits, 4 - install - rez);
            assert!(branch.activity().events.iter().any(|e| matches!(
                e.fact, crate::Occurrence::Rezzed { card, paid } if card.uid == uid && paid == rez
            )));
        }
    }
}

#[test]
fn price_is_set_by_runner_and_can_be_declined_or_pay_for_a_private_search() {
    let mut g = table();
    g.corp.credits = 2;
    g.runner.credits = 1;
    play(&mut g, "reboot_rate_hike");
    assert_eq!(g.side, Runner);
    let price = |n| Action::CorpChoice(Choice::Amount(n));
    assert_eq!(g.actions(), (0..=3).map(price).collect::<Vec<_>>());
    let mut denied = restore(&g);
    denied.apply(price(3)).unwrap();
    assert_eq!((denied.corp.credits, denied.runner.credits), (2, 0));
    assert!(denied.prompt.is_none());

    for n in [0, 2] {
        let mut offer = restore(&g);
        offer.apply(price(n)).unwrap();
        assert_eq!(offer.side, Corp);
        let mut decline = restore(&offer);
        decline.apply(Action::Answer(false)).unwrap();
        assert_eq!(decline.corp.credits, 2);
        assert_eq!(decline.runner.credits, (1 - n).max(0));
        assert!(decline.prompt.is_none());
        let mut paid = restore(&offer);
        paid.apply(Action::Answer(true)).unwrap();
        assert_eq!(paid.corp.credits, 2 - n);
        assert_eq!(paid.runner.credits, 1);
        let target = paid.corp.deck[0].uid;
        let mut search = restore(&paid);
        assert!(!search.actions().contains(&Action::Answer(false)));
        search.apply(Action::Select(target)).unwrap();
        assert!(search.corp.hand.iter().any(|p| p.uid == target));
        assert!(search.revealed.is_empty());
    }
}

#[test]
fn scoring_uses_all_placements_even_if_the_runner_cannot_cover_the_loss() {
    let mut g = table();
    let agenda = install(&mut g, "false_lead");
    g.piece_mut(agenda).unwrap().advancement = 5;
    g.runner.credits = 2;
    let current = play(&mut g, "reboot_double_down");
    let before = g.corp.credits;
    g.award(agenda, Corp).unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.credits, before + 5);
    assert_eq!(g.runner.credits, 0);
    assert!(g.corp.discard.iter().any(|p| p.uid == current));
    assert!(g.current(Corp).is_none());
}

#[test]
fn random_trash_requires_an_actual_card_and_is_the_runners_decision() {
    let mut g = table();
    let before = g.corp.clicks;
    let cards = g.runner.hand.len();
    play(&mut g, "o_shortage");
    assert_eq!(g.side, Runner);
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.corp.clicks, before + 2);
    assert_eq!(decline.runner.hand.len(), cards);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.clicks, before);
    assert_eq!(g.runner.hand.len(), cards - 1);

    let mut empty = table();
    empty.runner.deck.append(&mut empty.runner.hand);
    play(&mut empty, "reboot_o_shortage");
    assert!(empty.prompt.is_none());
    assert_eq!(empty.corp.clicks, before + 2);
}

#[test]
fn memory_loss_follows_restricted_capacity_then_expires_at_turn_change() {
    let mut g = table();
    let virus = install(&mut g, "memstrips");
    install(&mut g, "deep_red");
    g.runner.tags = 1;
    play(&mut g, "bad_times");
    assert_eq!(g.side, Runner);
    assert_eq!(g.actions().len(), 6);
    let mut g = restore(&g);
    g.apply(Action::CorpChoice(Choice::Memory {
        virus: 1,
        chess: 1,
        utility: 0,
    }))
    .unwrap();
    assert_eq!(crate::runner::max_memory(&g), 4);
    assert_eq!(crate::runner::unused_memory(&g), 8);
    g.trash(virus).unwrap();
    assert_eq!(crate::runner::max_memory(&g), 3);
    assert_eq!(crate::runner::unused_memory(&g), 5);
    g.begin_turn(Runner).unwrap();
    assert_eq!(crate::runner::max_memory(&g), 4);
    assert_eq!(crate::runner::unused_memory(&g), 7);
}

#[test]
fn scoring_older_requires_an_earlier_install_but_can_be_advanced_this_turn() {
    let mut g = table();
    let rule = definition(id("myoshu").unwrap()).unwrap();
    for age in [0, 1] {
        let agenda = install(&mut g, "false_lead");
        let serial = g.serial;
        let p = g.piece_mut(agenda).unwrap();
        p.installed = serial - age;
        p.advanced = serial;
        g.award(agenda, Corp).unwrap();
        g.settle().unwrap();
        assert_eq!(g.unmet_requirement(rule).is_none(), age == 1);
    }
    let before = g.corp.points;
    let source = play(&mut g, "myoshu");
    assert!(g.corp.scored.iter().any(|p| p.uid == source));
    assert_eq!(g.corp.points, before + 2);
}

#[test]
fn reinstall_uses_the_same_copy_then_offers_a_different_mode() {
    let mut g = table();
    g.corp.credits = 1;
    let ice = install(&mut g, "ice_wall");
    let virus = install(&mut g, "leech");
    g.piece_mut(virus).unwrap().virus = 2;
    play(&mut g, "reboot_mise_en_place");
    let mode = |i| Action::CorpChoice(Choice::Mode(i));
    g.apply(mode(ModeId::Reinstall)).unwrap();
    g.apply(Action::Select(ice)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Install {
        uid: ice,
        server: Some("rd".into()),
        cost: 0,
    })
    .unwrap();
    assert!(
        g.server("rd")
            .unwrap()
            .ice
            .iter()
            .any(|p| p.uid == ice && p.rezzed)
    );
    assert!(!g.actions().contains(&mode(ModeId::Reinstall)));
    g.apply(mode(ModeId::Purge)).unwrap();
    assert_eq!(g.piece(virus).unwrap().virus, 0);
    assert_eq!(g.corp.credits, 0);
}
