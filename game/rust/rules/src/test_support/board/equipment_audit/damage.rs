use super::*;
use Damage::{Core, Meat, Net};

fn grip(b: &mut Board, count: usize) {
    for _ in 0..count {
        hand(b, "sure_gamble");
    }
}

fn protect(b: &mut Board, source: Uid, amount: usize) {
    if b.game.actions().contains(&Action::Select(source)) {
        choose_action(b, Action::Select(source));
    }
    if b.game.actions().contains(&Action::Prevent(amount)) {
        choose_action(b, Action::Prevent(amount));
    } else {
        boolean(b, true);
    }
}

fn cleaners(b: &mut Board) {
    let mut card = identity::copy(b, "the_cleaners");
    card.faceup = true;
    b.game.corp.scored.push(card);
    grip(b, 3);
    let cause = hand(b, "scorched_earth");
    b.game.damage_from(cause, 2, Meat).unwrap();
    settle(b);
}

// Resources:140
#[test]
fn damage_protection_obeys_the_printed_cap_and_the_source_cost() {
    for (print, kind, hits, left, discarded, price) in [
        ("bio_modeled_network", Net, 3, 1, true, 0),
        ("biometric_spoofing", Core, 3, 1, true, 0),
        ("caldera", Core, 3, 1, false, 6),
        ("crash_space", Meat, 4, 1, true, 0),
        ("jarogniew_mercs", Meat, 5, 1, true, 0),
        ("paparazzi", Meat, 3, 0, false, 0),
        ("guru_davinder", Net, 3, 0, false, 4),
    ] {
        let mut b = board();
        let source = rig(&mut b, print);
        grip(&mut b, hits);
        b.game.runner.credits = 6;
        b.game.damage(hits, kind).unwrap();
        settle(&mut b);
        if b.game.prevention.is_some() {
            protect(&mut b, source, hits - left);
        }
        finish(&mut b);
        assert_eq!(b.game.runner.hand.len(), hits - left, "{print}");
        assert_eq!(
            b.game.runner.core,
            if kind == Core { left as u8 } else { 0 },
            "{print}"
        );
        assert_eq!(has(&b.game.runner.discard, source), discarded, "{print}");
        assert_eq!(installed(&b, source), !discarded, "{print}");
        assert_eq!(b.game.runner.credits, 6 - price, "{print}");
    }
}

// Resources:155
#[test]
fn citadel_and_clone_trash_the_grip_but_only_clone_resets_the_pool_tags_and_physical_rig() {
    for print in ["citadel_sanctuary", "sacrificial_clone"] {
        let mut b = board();
        let source = rig(&mut b, print);
        let physical = ["akamatsu_mem_chip", "scrubber"].map(|p| rig(&mut b, p));
        let retained = ["ice_carver", "corroder"].map(|p| rig(&mut b, p));
        b.game.runner.tags = 2;
        grip(&mut b, 4);
        b.game.damage(3, Meat).unwrap();
        settle(&mut b);
        protect(&mut b, source, 3);
        finish(&mut b);
        assert!(has(&b.game.runner.discard, source));
        assert!(b.game.runner.hand.is_empty() && b.game.winner.is_none());
        let clone = print == "sacrificial_clone";
        assert_eq!(b.game.runner.credits, if clone { 0 } else { 30 });
        assert_eq!(b.game.runner.tags, if clone { 0 } else { 2 });
        for uid in physical {
            assert_eq!(installed(&b, uid), !clone);
            assert_eq!(has(&b.game.runner.discard, uid), clone);
        }
        assert!(retained.iter().all(|&uid| installed(&b, uid)));
    }
}

// Resources:175
#[test]
fn tech_trader_makes_caldera_affordable_while_the_same_damage_is_pending() {
    let mut b = board();
    rig(&mut b, "tech_trader");
    let mask = rig(&mut b, "biometric_spoofing");
    let caldera = rig(&mut b, "caldera");
    b.game.runner.credits = 2;
    grip(&mut b, 1);
    b.game.damage(3, Net).unwrap();
    settle(&mut b);
    protect(&mut b, mask, 2);
    assert_eq!(b.game.runner.credits, 3);
    assert!(has(&b.game.runner.discard, mask));
    protect(&mut b, caldera, 1);
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.runner.hand.len(), 1);
}

// Resources:188
#[test]
fn mercs_can_spend_again_after_the_cleaners_increases_incoming_damage() {
    let mut b = board();
    let mercs = rig(&mut b, "jarogniew_mercs");
    cleaners(&mut b);
    for (amount, initial) in [(1, 2), (2, 3)] {
        let pending = b.game.prevention.as_ref().unwrap();
        assert_eq!((pending.initial, pending.remaining), (initial, 2));
        choose_action(&mut b, Action::Prevent(amount));
    }
    assert_eq!(piece(&b, mercs).power, 1);
    assert_eq!(b.game.runner.hand.len(), 3);
}

// Resources:304
#[test]
fn jesminder_and_thunder_can_install_prevention_while_heartbeat_and_muertos_resolve() {
    for (print, kind, hits, left) in [
        ("biometric_spoofing", Core, 3, 3),
        ("airbladex_jsrf_ed", Net, 4, 3),
        ("feedback_filter", Core, 3, 3),
        ("monolith", Core, 2, 3),
        ("ramujan_reliant_550_bmi", Core, 2, 3),
        ("plascrete_carapace", Meat, 4, 3),
        ("recon_drone", Net, 4, 3),
        ("bio_modeled_network", Net, 4, 2),
        ("sacrificial_clone", Meat, 4, 0),
        ("crash_space", Meat, 4, 3),
        ("citadel_sanctuary", Meat, 4, 0),
    ] {
        let mut b = board();
        set_identity(&mut b, "jesminder_sareen_girl_behind_the_curtain");
        let muertos = rig(&mut b, "muertos_gang_member");
        let heartbeat = rig(&mut b, "heartbeat");
        rig(&mut b, "thunder_art_gallery");
        let trap = print == "recon_drone";
        let server = if trap {
            let uid = install(&mut b, "project_junebug", "new");
            edit(&mut b, uid).advancement = 2;
            "remote1"
        } else {
            "rd"
        };
        let ping = install(&mut b, "ping", server);
        let program = (print == "monolith").then(|| hand(&mut b, "cloak"));
        let protector = hand(&mut b, print);
        grip(&mut b, 3);
        active(&mut b, Runner);
        run::begin(&mut b.game, server, 0, None, trace7_cards::Run::ANY).unwrap();
        if !trap {
            b.game.damage(hits, kind).unwrap();
        }
        settle(&mut b);
        if trap {
            // Pass the paid window. Voluntarily trashing Muertos here
            // would bypass Heartbeat and its suspended damage batch.
            through(&mut b, |b| {
                b.game.side == Corp && b.game.actions().contains(&Action::Answer(true))
            });
            boolean(&mut b, true);
        }
        assert_eq!(b.game.prevention.as_ref().unwrap().remaining, hits);
        for _ in 0..32 {
            let actions = b.game.actions();
            if !installed(&b, muertos)
                && b.game.prevention.is_none()
                && b.game.runner_pending.is_none()
                && b.game.queue.is_empty()
                && piece(&b, ping).rezzed
                && !has(&b.game.runner.hand, protector)
            {
                break;
            }
            // Decline the optional program install to keep Cloak in the
            // grip for Monolith's pending damage prevention payment.
            if program.is_some()
                && matches!(
                    b.game.runner_pending,
                    Some(runner::Pending::Discount { .. })
                )
                && installed(&b, protector)
            {
                identity::decline(&mut b);
                continue;
            }
            let options = b.offers();
            let index = [Some(muertos), Some(ping), Some(protector), program]
                .into_iter()
                .flatten()
                .find_map(|uid| options.iter().position(|o| o["card"] == b.game.uid(uid)))
                .or_else(|| actions.iter().position(|a| *a == Action::Prevent(hits - 1)))
                .or_else(|| actions.iter().position(|a| *a == Action::Answer(true)))
                .or_else(|| actions.iter().position(|a| *a == Action::Select(heartbeat)))
                .or_else(|| actions.iter().position(|a| *a == Action::Continue))
                .unwrap_or_else(|| panic!("{print} unexpected {actions:?}"));
            b.choose_index(index, None);
        }
        assert!(b.game.prevention.is_none(), "{print}");
        assert!(has(&b.game.runner.discard, muertos), "{print}");
        assert!(piece(&b, ping).rezzed, "{print}");
        assert_eq!(b.game.runner.tags, 0, "{print}");
        let stays = print == "plascrete_carapace" || program.is_some();
        assert_eq!(installed(&b, protector), stays, "{print}");
        assert_eq!(has(&b.game.runner.discard, protector), !stays, "{print}");
        if print == "plascrete_carapace" {
            assert_eq!(piece(&b, protector).power, 1);
        }
        if trap {
            assert_eq!(
                b.game.runner.credits,
                27 - (id(print).unwrap().card().cost.unwrap() - 1).max(0)
            );
        }
        assert_eq!(b.game.runner.hand.len(), left, "{print}");
        assert_eq!(b.game.runner.core, 0, "{print}");
    }
}

// Resources:335
#[test]
fn heartbeat_can_trash_again_after_the_cleaners_returns_priority() {
    let mut b = board();
    let beat = rig(&mut b, "heartbeat");
    let pair = ["daily_casts"; 2].map(|p| rig(&mut b, p));
    cleaners(&mut b);
    for target in pair {
        if !offered(&b, target) {
            boolean(&mut b, true);
        }
        choose(&mut b, target);
    }
    if b.game.prevention.is_some() {
        boolean(&mut b, false);
    }
    assert!(pair.iter().all(|&uid| has(&b.game.runner.discard, uid)));
    assert!(installed(&b, beat));
    assert_eq!(b.game.runner.hand.len(), 2);
}

#[test]
fn preventing_the_initial_hit_denies_a_later_increase_only_on_the_runners_turn() {
    for active_side in [Runner, Corp] {
        let mut b = board();
        let mercs = rig(&mut b, "jarogniew_mercs");
        active(&mut b, active_side);
        cleaners(&mut b);
        let incoming = if active_side == Runner { 2 } else { 3 };
        assert_eq!(b.game.prevention.as_ref().unwrap().remaining, incoming);
        choose_action(&mut b, Action::Prevent(incoming));
        assert!(b.game.prevention.is_none());
        assert_eq!(piece(&b, mercs).power, 4 - incoming as i16);
        assert_eq!(b.game.runner.hand.len(), 3);
    }
}

#[test]
fn an_automatic_interrupt_does_not_prevent_twice_when_priority_returns() {
    let mut b = board();
    rig(&mut b, "muresh_bodysuit");
    cleaners(&mut b);
    // Prevent one of the original two, then increase by one.
    assert_eq!(b.game.runner.hand.len(), 1);
    assert!(b.game.prevention.is_none());
}
