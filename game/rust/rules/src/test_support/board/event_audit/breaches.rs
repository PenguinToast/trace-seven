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
fn deep_dive_ends_the_encounter_when_faceup_ice_moves_with_the_same_handle() {
    let mut b = opening();
    let crew = install(&mut b, "arruaceiras_crew", "");
    start(&mut b, Runner);
    b.game.runner.clicks += 3;
    centrals(&mut b);
    hand(&mut b, "diesel");
    hand(&mut b, "sure_gamble");
    let agenda = top(&mut b, "project_atlas");
    let ice = top(&mut b, "chrysalis");
    launch(&mut b, "deep_dive");
    b.hold(Runner, "encounter-ice");
    exact(&mut b, Action::Select(ice));
    assert!(b.game.is_set_aside_from_rd(ice) && piece(&b, ice).faceup);
    let original = b.game.uid(ice);
    let credits = b.game.runner.credits;
    let grip = hand_ids(&b.game.runner.hand);
    for index in [0, 1] {
        exact(&mut b, Action::Ability { uid: crew, index });
    }
    assert!(has(&b.game.corp.discard, ice));
    assert_eq!(b.game.uid(ice), original);
    assert!(b.game.accessed_card().is_none());
    assert!(
        b.game
            .run
            .as_ref()
            .is_none_or(|r| r.temporary_ice().is_none())
    );
    until(&mut b, |b| b.game.run.is_none());
    assert_eq!(hand_ids(&b.game.runner.hand), grip);
    assert_eq!(b.game.runner.credits, credits - 2);
    assert!(b.game.actions().contains(&Action::Answer(false)));
    let clicks = b.game.runner.clicks;
    exact(&mut b, Action::Select(agenda));
    exact(&mut b, Action::Encounter(crate::run::Choice::Steal));
    assert_eq!(b.game.runner.clicks, clicks - 1);
    assert!(has(&b.game.runner.scored, agenda));
    assert!(has(&b.game.corp.discard, ice));
}

fn dive(print: &str) -> (Board, Uid, Uid) {
    let mut b = runner();
    b.game.runner.clicks += 3;
    centrals(&mut b);
    let a = top(&mut b, print);
    let other = top(&mut b, print);
    launch(&mut b, "deep_dive");
    exact(&mut b, Action::Select(a));
    (b, a, other)
}

#[test]
fn deep_dive_protects_only_the_psi_access_that_lost_and_keeps_the_bid_secret() {
    use crate::run::Choice::{Leave, Steal};
    use crate::view::view;

    let print = "the_future_perfect";
    let (mut b, a, other) = dive(print);
    assert_eq!(b.game.side, Corp);
    assert!(b.game.run.is_none());
    for seat in [Corp, Runner] {
        let v = view(&b.game, seat, &b.game.actions());
        assert_eq!(v["accessing"]["id"], print);
        assert_eq!(v["accessing"]["from"], "rd");
    }
    let mut alternate = b.reopen();
    exact(&mut alternate, Action::Bid(0));
    exact(&mut b, Action::Bid(1));
    assert_eq!(b.game.side, Runner);
    assert_eq!(
        view(&b.game, Runner, &b.game.actions()),
        view(&alternate.game, Runner, &alternate.game.actions())
    );
    exact(&mut b, Action::Bid(0));
    assert_eq!(b.reopen().game.actions(), [Action::Encounter(Leave)]);
    exact(&mut b, Action::Encounter(Leave));
    exact(&mut b, Action::Select(other));
    assert_eq!(b.game.side, Corp);
    exact(&mut b, Action::Bid(1));
    exact(&mut b, Action::Bid(1));
    exact(&mut b, Action::Encounter(Steal));
    assert!(has(&b.game.runner.scored, other));
    assert!(has(&b.game.corp.deck, a));
    assert_eq!(b.game.corp.credits, 28);
}

#[test]
fn deep_dive_title_protection_pays_once_and_covers_both_set_aside_copies() {
    use crate::run::Choice::{Leave, Steal};

    for protect in [false, true] {
        let (mut b, a, other) = dive("reboot_plausible_deniability");
        assert_eq!(b.game.side, Corp);
        exact(&mut b, Action::Answer(protect));
        if protect {
            assert_eq!(b.reopen().game.actions(), [Action::Encounter(Leave)]);
            exact(&mut b, Action::Encounter(Leave));
            exact(&mut b, Action::Select(other));
            assert_eq!(b.game.side, Runner);
            assert_eq!(b.game.actions(), [Action::Encounter(Leave)]);
            exact(&mut b, Action::Encounter(Leave));
            assert!(has(&b.game.corp.deck, a) && has(&b.game.corp.deck, other));
        } else {
            exact(&mut b, Action::Encounter(Steal));
            exact(&mut b, Action::Answer(false));
            assert!(has(&b.game.runner.scored, a));
        }
        assert_eq!(b.game.corp.credits, if protect { 28 } else { 30 });
    }
}

#[test]
fn deep_dive_trashes_only_the_first_operation_with_edward_kim() {
    let mut b = opening();
    identity(&mut b, "edward_kim_humanitys_hammer");
    top(&mut b, "ice_wall");
    start(&mut b, Runner);
    b.game.runner.clicks += 3;
    centrals(&mut b);
    let a = top(&mut b, "hedge_fund");
    let other = top(&mut b, "hedge_fund");
    launch(&mut b, "deep_dive");
    exact(&mut b, Action::Select(a));
    assert!(has(&b.game.corp.discard, a));
    assert_eq!(b.game.runner.identity.used, Some(b.game.serial));
    exact(&mut b, Action::Select(other));
    assert_eq!(b.game.accessed_card(), Some(other));
    exact(&mut b, Action::Encounter(crate::run::Choice::Leave));
    assert!(has(&b.game.corp.deck, other));
    assert_eq!(b.game.accessed_card(), None);
}

#[test]
fn deep_dive_binds_the_steal_offer_to_the_accessed_copy_and_charges_only_on_acceptance() {
    use crate::run::Choice::{Leave, Steal};

    let (mut b, a, other) = dive("bellona");
    let steal = Action::Encounter(Steal);
    let terms = |b: &Board| serde_json::to_vec(&b.game.offer_terms(&steal)).unwrap();
    let balance = b.game.runner.credits;
    let quote = terms(&b);
    assert_eq!(terms(&b.reopen()), quote);
    exact(&mut b, Action::Encounter(Leave));
    exact(&mut b, Action::Select(other));
    assert_ne!(terms(&b), quote);
    assert_eq!(b.game.runner.credits, balance);
    exact(&mut b, steal);
    assert_eq!(b.game.runner.credits, balance - 5);
    assert!(has(&b.game.runner.scored, other));
    assert!(has(&b.game.corp.deck, a));
}

#[test]
fn deep_dive_keeps_rd_as_the_origin_for_damage_and_local_steal_costs() {
    use crate::run::Choice::{Leave, Steal};

    for (site, cost) in [("hq", 0), ("rd", 5)] {
        let mut b = runner();
        b.game.runner.clicks += 3;
        centrals(&mut b);
        live(&mut b, "red_herrings", site);
        ready(&mut b, Runner);
        let loss = hand(&mut b, "diesel");
        let agenda = top(&mut b, "project_atlas");
        let asset = top(&mut b, "reboot_kaede_ueno");
        launch(&mut b, "deep_dive");
        exact(&mut b, Action::Select(asset));
        assert!(has(&b.game.runner.discard, loss));
        exact(&mut b, Action::Encounter(Leave));
        exact(&mut b, Action::Select(agenda));
        let balance = b.game.runner.credits;
        assert_eq!(b.game.steal_quote(piece(&b, agenda)).due.fee(), cost);
        exact(&mut b, Action::Encounter(Steal));
        assert_eq!(b.game.runner.credits, balance - cost);
        assert!(has(&b.game.runner.scored, agenda));
    }
}

fn khusyuk_picker(b: &mut Board) {
    // Two matching costs leave the initial selection open.
    install(b, "cleaver", "");
    install(b, "unity", "");
    start(b, Runner);
    b.game.runner.credits = cost("khusyuk");
    launch(b, "khusyuk");
    until(b, |b| {
        b.offers()
            .iter()
            .enumerate()
            .any(|(i, a)| Number(3).offered(b, a, i))
    });
    answer(b, Number(3));
}

#[test]
fn khusyuk_never_offers_or_names_a_private_copy_deferred_by_another_effect() {
    use crate::view::view;

    let mut b = opening();
    let chip = install(&mut b, "reboot_refragmenter", "");
    let second = top(&mut b, "bellona");
    let first = top(&mut b, "ice_wall");
    khusyuk_picker(&mut b);

    // Another effect shares the same holding zone until the run ends.
    // The picker must follow its own saved R&D order even if the backing
    // inventory changes order when the unrelated copy enters it.
    let deferred = b.game.create_copy(id("pad_campaign").unwrap()).unwrap();
    let hidden = deferred.uid;
    b.game
        .run
        .as_mut()
        .unwrap()
        .run_effects_mut()
        .deferred_rd
        .push((chip, hidden));
    b.game.corp.resolving.push(deferred);
    b.game.corp.resolving.reverse();
    let mut b = b.reopen();
    let menu = b.game.actions();
    assert_eq!(menu, [Action::Select(first), Action::Select(second)]);
    let seen = b.game.observe(Runner, &menu).unwrap();
    assert_eq!(
        seen.offers.iter().map(|o| o.id).collect::<Vec<_>>(),
        ["ice_wall", "bellona"].map(|name| Some(id(name).unwrap()))
    );
    let runner = view(&b.game, Runner, &menu);
    let corp = view(&b.game, Corp, &menu);
    assert_eq!(corp["corp"]["other"][0]["id"], "pad_campaign");
    assert_eq!(runner["corp"]["other"][0]["otherZone"], "aside");
    assert!(runner["corp"]["other"][0]["id"].is_null());
    assert!(runner["corp"]["other"][0]["seenId"].is_null());
    assert_eq!(runner["actions"][0]["card"], b.game.uid(first));
    assert_eq!(runner["actions"][1]["card"], b.game.uid(second));
    assert!(b.game.apply(Action::Select(hidden)).is_err());
    assert_eq!(b.game.actions(), menu);
    exact(&mut b, Action::Select(first));
    assert_eq!(b.game.accessed_card(), Some(first));
    exact(&mut b, Action::Encounter(crate::run::Choice::Leave));
    ready(&mut b, Runner);
    assert_eq!(b.game.corp.deck.last().unwrap().uid, hidden);
}

#[test]
fn an_access_trigger_keeps_the_handle_of_the_revealed_set_aside_copy() {
    let mut b = opening();
    let other = top(&mut b, "behold");
    let trap = top(&mut b, "behold");
    khusyuk_picker(&mut b);
    assert!(b.game.actions().contains(&Action::Select(other)));
    exact(&mut b, Action::Select(trap));

    let mut b = b.reopen();
    let menu = b.game.actions();
    let actor = b.game.observe(Corp, &menu).unwrap();
    let focus = actor.focus.unwrap();
    assert_eq!(focus.uid, b.game.uid(trap));
    assert_eq!(focus.id, Some(id("behold").unwrap()));
    assert!(
        actor
            .corp
            .other
            .iter()
            .any(|p| p.uid == focus.uid && p.id == focus.id)
    );
    assert!(actor.corp.other.iter().any(|p| p.uid == b.game.uid(other)));
    assert_eq!(
        crate::view::view(&b.game, Corp, &menu)["focus"]["uid"],
        focus.uid
    );
    let credits = b.game.corp.credits;
    exact(&mut b, Action::Answer(true));
    assert_eq!(b.game.corp.credits, credits - 4);
    assert_eq!(b.game.runner.tags, 2);
}

#[test]
fn khusyuk_quotes_unaffordable_cards_only_to_the_runner_during_the_access() {
    use crate::run::Choice::Leave;
    use crate::view::{trash_shortfall, view};

    for print in ["bellona", "nico_campaign"] {
        let mut b = opening();
        let target = top(&mut b, print);
        khusyuk_picker(&mut b);
        let name = id(print).unwrap();
        assert!(b.game.steal_shortfall(name).is_none());
        assert!(trash_shortfall(&b.game, name).is_none());
        exact(&mut b, Action::Select(target));
        let restored = b.reopen();
        let g = &restored.game;
        assert!(g.run.is_some());
        assert_eq!(g.runner.credits, 0);
        assert_eq!(g.actions(), [Action::Encounter(Leave)]);
        let menu = view(g, Runner, &g.actions());
        let hint = &menu["pickHintMessage"];
        assert!(view(g, Corp, &[])["pickHintMessage"].is_null());
        if print == "bellona" {
            let quote = g.steal_shortfall(name).unwrap();
            assert_eq!((quote.due.fee(), quote.available), (5, 0));
            assert_eq!(hint["args"]["0"], quote.due.fee());
        } else {
            let (_, reason) = trash_shortfall(g, name).unwrap();
            assert_eq!(hint, &reason);
        }
        assert_eq!(hint["args"]["1"], 0);
        exact(&mut b, Action::Encounter(Leave));
        assert!(has(&b.game.corp.deck, target));
        assert!(b.game.steal_shortfall(name).is_none());
        assert!(trash_shortfall(&b.game, name).is_none());
    }
}

#[test]
fn unmatched_khusyuk_cost_replaces_the_breach_without_touching_the_agenda() {
    let mut b = opening();
    let a = top(&mut b, "project_atlas");
    install(&mut b, "corroder", "");
    start(&mut b, Runner);
    resolve(&mut b, "khusyuk", &[Mode("unmatched")]);
    assert_eq!(b.game.this_turn.successful.servers(), ["rd"]);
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
        assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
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
        launch(&mut b, "falsified_credentials");
        b.finish_script("falsified_credentials", &[CardType(kind)], &[Card(card)]);
        let p = piece(&b, card);
        assert_eq!(
            b.game.runner.credits,
            30 - cost("falsified_credentials") + 5 * i16::from(p.id.card().kind == kind)
        );
        assert!(!p.rezzed);
        assert!(reveals(&b).contains(&p.id));
    }
}
