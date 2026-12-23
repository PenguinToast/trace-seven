//! Choices on approach, during a breach and between runs.
use super::super::roots::site;
use super::*;

#[test]
fn declining_optional_ice_and_install_effects_still_reaches_the_agenda() {
    for print in [
        "kompromat",
        "window_of_opportunity",
        "prey",
        "recon",
        "dianas_hunt",
    ] {
        let mut b = opening();
        let ice = live(&mut b, "pop_up_window", "hq");
        let agenda = hand(&mut b, "project_atlas");
        let breaker = hand(&mut b, "corroder");
        start(&mut b, Runner);
        let card = launch(&mut b, print);
        let picks = match print {
            "window_of_opportunity" => vec![Mode("decline"), Site("hq"), Answer(false)],
            "kompromat" => vec![Mode("pay"), Mode("decline")],
            "prey" => vec![Site("hq"), Mode("pay"), Answer(false)],
            "recon" => vec![Site("hq"), Answer(false), Mode("pay")],
            _ => vec![Site("hq"), Mode("decline"), Mode("pay")],
        };
        b.finish_script(print, &picks, &[]);
        assert!(installed(&b, ice));
        assert_eq!(piece(&b, ice).rezzed, print != "window_of_opportunity");
        assert!(has(&b.game.runner.hand, breaker));
        assert!(has(&b.game.runner.scored, agenda));
        assert_eq!(b.game.bad_pub, u8::from(print == "kompromat"));
        if print == "kompromat" {
            assert!(removed(&b, card));
        }
    }
}

#[test]
fn declining_an_archived_copy_replacement_keeps_the_rezzed_ice_and_steals_the_agenda() {
    for print in ["immolation_script", "charm_offensive"] {
        let mut b = opening();
        let ice = live(&mut b, "ice_wall", "hq");
        let copy = discard(&mut b, "ice_wall");
        let agenda = discard(&mut b, "project_atlas");
        start(&mut b, Runner);
        launch(&mut b, print);
        b.finish_script(print, &[], &[Card(copy), Mode("decline"), Card(agenda)]);
        assert!(has(&b.game.runner.scored, agenda));
        assert!(installed(&b, ice));
        assert!(piece(&b, ice).rezzed);
    }
}

#[test]
fn push_your_luck_can_wager_the_whole_available_pool_or_zero() {
    for wager in [0, 4] {
        let mut b = runner();
        b.game.runner.credits = cost("push_your_luck") + 4;
        launch(&mut b, "push_your_luck");
        exact(&mut b, Action::Bid(wager));
        exact(&mut b, Action::Answer(true));
        assert_eq!(b.game.runner.credits, 4 + wager);
    }
}

fn centrals(b: &mut Board) {
    for site in ["rd", "hq", "archives"] {
        run(b, site);
    }
}

#[test]
fn deep_dive_can_stop_after_one_of_two_identical_agendas() {
    let mut b = runner();
    b.game.runner.clicks += 3;
    centrals(&mut b);
    let a = top(&mut b, "project_atlas");
    let other = top(&mut b, "project_atlas");
    resolve(&mut b, "deep_dive", &[Card(a), Mode("decline")]);
    assert_eq!(b.game.runner.points, 2);
    assert!(has(&b.game.runner.scored, a));
    assert!(has(&b.game.corp.deck, other));
    assert_eq!(b.game.runner.clicks, 3);
}

#[test]
fn unmatched_khusyuk_cost_replaces_the_breach_without_touching_the_agenda() {
    let mut b = opening();
    let a = top(&mut b, "project_atlas");
    install(&mut b, "corroder", "");
    start(&mut b, Runner);
    resolve(&mut b, "khusyuk", &[Mode("unmatched")]);
    assert_eq!(b.game.successful.servers(), ["rd"]);
    assert!(has(&b.game.corp.deck, a));
    assert_eq!(b.game.runner.points, 0);
}

#[test]
fn white_hat_can_reveal_a_whole_hand_without_shuffling_any_cards_back() {
    let mut b = runner();
    let a = hand(&mut b, "project_atlas");
    let other = hand(&mut b, "pad_campaign");
    run(&mut b, "archives");
    launch(&mut b, "white_hat");
    exact(&mut b, Action::Bid(0));
    exact(&mut b, Action::Bid(3));
    assert_eq!(reveals(&b).len(), 2);
    answer(&mut b, Mode("decline"));
    assert_eq!(hand_ids(&b.game.corp.hand), [other, a]);
}

#[test]
fn optional_expose_and_derez_effects_can_skip_every_candidate() {
    let mut b = opening();
    let a = install(&mut b, "project_atlas", "new");
    start(&mut b, Runner);
    b.game.runner.clicks += 3;
    centrals(&mut b);
    let ice = live(&mut b, "ice_wall", "hq");
    ready(&mut b, Runner);
    resolve(&mut b, "satellite_uplink", &[Mode("decline")]);
    assert!(!reveals(&b).contains(&piece(&b, a).id));
    assert!(!piece(&b, a).runner_seen);
    resolve(&mut b, "exploit", &[Mode("decline")]);
    assert!(piece(&b, ice).rezzed);
}

#[test]
fn cancelling_an_escher_swap_keeps_both_ice_and_still_replaces_hq() {
    let mut b = opening();
    let agenda = hand(&mut b, "project_atlas");
    let a = install(&mut b, "ice_wall", "rd");
    let other = live(&mut b, "ice_wall", "archives");
    start(&mut b, Runner);
    launch(&mut b, "escher");
    b.finish_script("escher", &[Card(a), Mode("decline")], &[Mode("decline")]);
    assert_eq!(site(&b, a), "rd");
    assert_eq!(site(&b, other), "archives");
    assert!(!piece(&b, a).rezzed && piece(&b, other).rezzed);
    assert!(has(&b.game.corp.hand, agenda));
}

#[test]
fn exploratory_romp_replaces_hq_when_removing_some_or_no_counters() {
    for amount in [None, Some(0), Some(2)] {
        let mut b = opening();
        let wall = install(&mut b, "ice_wall", "hq");
        b.game.piece_mut(wall).unwrap().advancement = 5;
        let agenda = hand(&mut b, "project_atlas");
        start(&mut b, Runner);
        launch(&mut b, "exploratory_romp");
        b.finish_script(
            "exploratory_romp",
            &[
                Site("hq"),
                if amount.is_some() {
                    Card(wall)
                } else {
                    Mode("decline")
                },
            ],
            &[Number(amount.unwrap_or_default())],
        );
        assert_eq!(piece(&b, wall).advancement, 5 - amount.unwrap_or_default());
        assert!(has(&b.game.corp.hand, agenda));
        assert_eq!(b.game.successful.servers(), ["hq"]);
    }
}

#[test]
fn queens_gambit_forbids_access_with_zero_or_one_advancement() {
    for n in [0, 1] {
        let mut b = opening();
        let t = install(&mut b, "project_atlas", "new");
        start(&mut b, Runner);
        launch(&mut b, "queens_gambit");
        if b.game.actions().contains(&Action::Select(t)) {
            choose(&mut b, t);
        }
        b.finish_script("queens_gambit", &[Number(n)], &[]);
        assert_eq!(piece(&b, t).advancement, n);
        assert_eq!(b.game.runner.credits, 30 - cost("queens_gambit") + 2 * n);
        run(&mut b, "remote1");
        assert!(installed(&b, t));
        assert_eq!(b.game.runner.points, 0);
    }
}

#[test]
fn on_the_lam_can_wait_for_another_tag_attempt_and_prevent_only_one() {
    let mut b = opening();
    let host = install(&mut b, "daily_casts", "");
    start(&mut b, Runner);
    let lam = resolve(&mut b, "on_the_lam", &[]);
    b.game.tag(1).unwrap();
    b.game.resolve_forced().unwrap();
    answer(&mut b, Number(0));
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(piece(&b, lam).host, Some(host));
    b.game.tag(3).unwrap();
    b.game.resolve_forced().unwrap();
    answer(&mut b, Number(1));
    assert_eq!(b.game.runner.tags, 3);
    assert!(has(&b.game.runner.discard, lam));
}

#[test]
fn information_sifting_accesses_only_the_chosen_pile_in_order_or_shuffled() {
    for option in 0..4 {
        let mut b = runner();
        let a = hand(&mut b, "project_atlas");
        let z = hand(&mut b, "hostile_takeover");
        let c = hand(&mut b, "project_atlas");
        let d = hand(&mut b, "hostile_takeover");
        resolve(
            &mut b,
            "information_sifting",
            &[Card(a), Card(z), Mode("decline"), Number(option)],
        );
        let (got, left) = if option % 2 == 0 {
            ([a, z], [c, d])
        } else {
            ([d, c], [a, z])
        };
        assert!(got.iter().all(|&uid| has(&b.game.runner.scored, uid)));
        assert!(left.iter().all(|&uid| has(&b.game.corp.hand, uid)));
        assert_eq!(b.game.runner.points, 3);
        if option < 2 {
            assert_eq!(hand_ids(&b.game.runner.scored), got);
        }
    }
}

#[test]
fn falsified_credentials_reveals_the_unrezzed_card_and_rewards_only_the_matching_guess() {
    use crate::Kind::*;
    for kind in [Agenda, Ice, Operation, Upgrade] {
        let mut b = opening();
        let card = install(
            &mut b,
            if kind == Upgrade {
                "crisium_grid"
            } else {
                "project_atlas"
            },
            "new",
        );
        start(&mut b, Runner);
        let n = crate::effects::pile::PREDICTIONS
            .iter()
            .position(|&k| k == kind)
            .unwrap();
        launch(&mut b, "falsified_credentials");
        b.finish_script("falsified_credentials", &[Number(n as i16)], &[Card(card)]);
        let p = piece(&b, card);
        assert_eq!(
            b.game.runner.credits,
            30 - cost("falsified_credentials") + 5 * i16::from(p.id.card().kind == kind)
        );
        assert!(!p.rezzed);
        assert!(reveals(&b).contains(&p.id));
    }
}
