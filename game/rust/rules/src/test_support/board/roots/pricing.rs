//! Price a root's offer in its actual server, then pay through the live
//! action and its restored copy. See tests/matches/rootsPricing.test.ts.
use super::*;

fn rez(b: &mut Board, uid: Uid) {
    let target = b.game.uid(uid);
    during(b, |a| a["kind"] == "rez" && a["card"] == target);
}

#[test]
fn a_just_rezzed_bank_can_pay_the_whole_ice_rez() {
    for (print, amount) in [
        ("dedicated_server", 2),
        ("mumba_temple", 2),
        ("the_root", 3),
    ] {
        let mut b = table();
        let root = install(&mut b, print, "new");
        let server = site(&b, root);
        let ice = install(&mut b, "ice_wall", &server);
        b.game.corp.credits = id(print).unwrap().card().cost.unwrap();
        b.hold(Corp, "approach-ice");
        attack(&mut b, root);
        rez(&mut b, root);
        assert_eq!(b.game.corp.credits, 0, "{print}");
        assert_eq!(piece(&b, root).credits, amount, "{print}");
        assert_eq!(b.game.rez_funds(ice), amount, "{print}");
        rez(&mut b, ice);
        finish(&mut b);
        assert_eq!(
            (
                b.game.corp.credits,
                piece(&b, root).credits,
                piece(&b, ice).rezzed
            ),
            (0, amount - 1, true),
            "{print}"
        );
    }
}

#[test]
fn the_last_recurring_credit_turns_a_tied_access_trace_into_a_win() {
    for (print, amount) in [("net_police", 1), ("primary_transmission_dish", 3)] {
        let mut b = table();
        let source = install(&mut b, print, "new");
        install(&mut b, "access_to_globalsec", "");
        let trap = install(&mut b, "forced_connection", "new");
        let server = site(&b, trap);
        install(&mut b, "tithe", &server);
        b.hold(Corp, "approach-ice");
        b.game.corp.credits = id(print).unwrap().card().cost.unwrap();
        attack(&mut b, trap);
        rez(&mut b, source);
        assert_eq!(piece(&b, source).credits, amount);
        assert_eq!(crate::pay::corp::trace_funds(&b.game), amount);
        through(&mut b, |b| b.game.actions().contains(&Action::Bid(1)));
        assert_eq!(b.game.side, Corp);
        b.choose(|a| a["mode"] == 1 || a["bid"] == 1);
        assert_eq!(b.game.side, Runner);
        b.choose(|a| a["mode"] == 2 || a["bid"] == 2);
        finish(&mut b);
        assert_eq!(
            (
                b.game.runner.tags,
                b.game.corp.credits,
                piece(&b, source).credits
            ),
            (2, 0, amount - 1),
            "{print}"
        );
    }
}

#[test]
fn tags_or_unspent_clicks_discount_the_approached_bioroid() {
    for (print, credits) in [("watchdog", 4), ("brain_taping_warehouse", 5)] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let server = site(&b, root);
        let ice = install(&mut b, "eli_1_0", &server);
        b.game.runner.tags = 2;
        attack(&mut b, root);
        rez(&mut b, ice);
        finish(&mut b);
        assert_eq!(b.game.corp.credits, credits, "{print}");
        assert!(piece(&b, ice).rezzed);
    }
}

#[test]
fn recstudio_counts_both_hosted_cards_on_top_of_encryption_protocol() {
    let mut b = table();
    let host = live(&mut b, "full_immersion_recstudio", "new");
    live(&mut b, "encryption_protocol", "new");
    let server = site(&b, host);
    b.game.runner.credits = 20;
    let discard = b.game.corp.hand.remove(0);
    b.game.corp.discard.push(discard);
    let pad = hand(&mut b, "pad_campaign");
    let agenda = hand(&mut b, "project_atlas");
    start(&mut b);
    let destination = format!("host/{}", b.game.uid(host));
    for uid in [pad, agenda] {
        let target = b.game.uid(uid);
        b.choose(|a| a["card"] == target && a["server"] == destination);
    }
    assert_eq!(piece(&b, pad).host, Some(host));
    assert_eq!(piece(&b, agenda).host, Some(host));
    let opponent = crate::view::view(&b.game, Runner, &b.game.actions());
    let hidden = opponent.to_string();
    for print in ["project_atlas", "pad_campaign"] {
        assert!(!hidden.contains(print));
        assert!(!hidden.contains(id(print).unwrap().card().title.as_str()));
    }
    b.kind("credit");
    b.kind("end-turn");
    finish(&mut b);
    let price = piece(&b, host).id.card().trash.unwrap() + 7;
    b.run(&server);
    let pick = |uid| Action::Encounter(crate::run::Choice::Root(uid));
    through(&mut b, |b| b.game.actions().contains(&pick(host)));
    let actions = b.game.actions();
    for uid in [host, pad, agenda] {
        assert_eq!(actions.iter().filter(|a| **a == pick(uid)).count(), 1);
    }
    choose_action(&mut b, pick(host));
    assert_eq!(b.game.accessed_card(), Some(host));
    b.choose(|a| a["access"] == "trash");
    // Unlike a root-wide trash, only the accessed card was trashed by
    // the Runner. Its children leave by game rule and cannot be accessed.
    let trashes: Vec<_> = b
        .game
        .activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            crate::Occurrence::Trash { card, by, .. } => Some((card.uid, *by)),
            _ => None,
        })
        .collect();
    assert_eq!(trashes.len(), 3);
    assert!(trashes.contains(&(host, Some(Runner))));
    for child in [pad, agenda] {
        assert!(trashes.contains(&(child, None)));
    }
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 20 - price);
    assert_eq!(b.accesses, [server]);
    for uid in [host, pad, agenda] {
        assert!(has(&b.game.corp.discard, uid));
    }
}

#[test]
fn a_hosted_agenda_is_still_installed_for_an_explicit_non_ice_access() {
    let mut b = table();
    let host = live(&mut b, "full_immersion_recstudio", "new");
    let destination = format!("host/{}", b.game.uid(host));
    let agenda = install(&mut b, "project_atlas", &destination);
    let other = install(&mut b, "pad_campaign", "new");
    let quest = hand(&mut b, "quest_completed");
    let pinhole = hand(&mut b, "pinhole_threading");
    let gambit = hand(&mut b, "queens_gambit");
    runner(&mut b);
    b.game.runner.credits = 15;
    for server in ["hq", "rd", "archives"] {
        b.game.this_turn.successful.push(server.into());
    }
    let play = |b: &mut Board, source| {
        let handle = b.game.uid(source);
        b.choose(|a| a["kind"] == "play" && a["card"] == handle);
    };
    let mut direct = b.reopen();
    play(&mut direct, quest);
    let selected = direct.game.uid(agenda);
    direct.choose(|a| a["card"] == selected);
    during(&mut direct, |a| a["access"] == "steal");
    finish(&mut direct);
    assert!(has(&direct.game.runner.scored, agenda));
    assert!(installed(&direct, host));

    let mut run = b.reopen();
    play(&mut run, pinhole);
    run.choose(|a| a["pickPurpose"] == "run" && a["mode"] == "hq");
    through(&mut run, |b| {
        b.game.actions().contains(&Action::Select(host))
    });
    assert!(run.game.actions().contains(&Action::Select(other)));
    assert!(run.game.actions().contains(&Action::Select(agenda)));
    choose_action(&mut run, Action::Select(agenda));
    finish(&mut run);
    assert_eq!(run.accesses, [site(&run, host)]);
    assert!(installed(&run, agenda) && run.game.runner.scored.is_empty());

    play(&mut b, gambit);
    assert!(b.game.actions().contains(&Action::Select(agenda)));
    assert!(b.game.actions().contains(&Action::Select(other)));
}

#[test]
fn shuffling_the_root_into_rd_moves_the_host_and_its_guest_once_each() {
    let mut b = table();
    let host = live(&mut b, "full_immersion_recstudio", "new");
    let destination = format!("host/{}", b.game.uid(host));
    let agenda = install(&mut b, "project_atlas", &destination);
    let other = install(&mut b, "pad_campaign", "new");
    let source = hand(&mut b, "because_i_can");
    runner(&mut b);
    let handle = b.game.uid(source);
    b.choose(|a| a["kind"] == "play" && a["card"] == handle);
    b.choose(|a| a["mode"] == "remote1");
    through(&mut b, |b| b.game.actions().contains(&Action::Answer(true)));
    choose_action(&mut b, Action::Answer(true));
    finish(&mut b);
    for uid in [host, agenda] {
        assert_eq!(b.game.corp.deck.iter().filter(|p| p.uid == uid).count(), 1);
        assert!(!has(&b.game.corp.discard, uid));
        assert!(piece(&b, uid).host.is_none());
    }
    assert!(installed(&b, other));
    assert!(b.accesses.is_empty());
}

#[test]
fn docklands_only_taxes_the_first_install() {
    let mut b = table();
    let root = live(&mut b, "docklands_crackdown", "new");
    edit(&mut b, root).power = 2;
    let first = hand(&mut b, "leech");
    let second = hand(&mut b, "mimic");
    b.game.runner.credits = 12;
    runner(&mut b);
    let mut balance = 10;
    for uid in [first, second] {
        let target = b.game.uid(uid);
        balance -= piece(&b, uid).id.card().cost.unwrap();
        b.choose(|a| a["card"] == target);
        if uid == second {
            finish(&mut b);
        }
        assert_eq!(b.game.runner.credits, balance);
        assert!(installed(&b, uid));
    }
}

#[test]
fn sandburg_quotes_and_charges_two_boosts_before_the_selected_break() {
    let mut b = table();
    let root = live(&mut b, "sandburg", "new");
    let server = site(&b, root);
    let ice = live(&mut b, "ice_wall", &server);
    let breaker = install(&mut b, "corroder", "");
    b.game.corp.credits = 15;
    attack(&mut b, root);
    through(&mut b, |b| {
        b.offers().iter().any(|a| a["breakQuote"].is_object())
    });
    let offers = b.offers();
    let i = offers
        .iter()
        .position(|a| a["card"] == b.game.uid(breaker) && a["breakQuote"].is_object())
        .unwrap();
    assert_eq!(offers[i]["breakQuote"]["boost"], 2);
    assert_eq!(offers[i]["breakQuote"]["ice"], b.game.uid(ice));
    b.choose_index(i, Some(&[0]));
    finish(&mut b);
    assert_eq!(crate::run::strength(&b.game, ice), Some(4));
    assert_eq!(b.game.runner.credits, 2);
}

#[test]
fn cybersand_funds_the_second_ice_when_the_existing_defender_stays() {
    let mut b = table();
    let root = live(&mut b, "cybersand_harvester", "new");
    let first = live(&mut b, "ice_wall", "hq");
    let second = hand(&mut b, "palisade");
    b.game.corp.credits = 0;
    start(&mut b);
    assert_eq!(piece(&b, root).credits, 2);
    assert_eq!(b.game.installation_funds(piece(&b, second).id, "hq"), 2);
    assert_eq!(b.game.rez_funds(first), 0);
    assert_eq!(b.game.advance_funds(first), 0);
    assert_eq!(crate::pay::corp::trace_funds(&b.game), 0);
    let target = b.game.uid(second);
    b.choose(|a| a["card"] == target && a["server"] == "hq");
    assert_eq!(b.game.phase, Phase::Replace);
    b.choose(|a| a["answer"] == false || a["mode"] == "decline");
    finish(&mut b);
    assert_eq!(site(&b, first), "hq");
    assert_eq!(site(&b, second), "hq");
    assert_eq!((piece(&b, root).credits, b.game.corp.credits), (1, 0));
}

#[test]
fn replacement_must_preserve_a_hosted_bank_if_the_install_depends_on_it() {
    let mut b = table();
    let host = live(&mut b, "full_immersion_recstudio", "new");
    let destination = format!("host/{}", b.game.uid(host));
    let bank = live(&mut b, "cybersand_harvester", &destination);
    let server = site(&b, host);
    let existing = install(&mut b, "red_herrings", &server);
    live(&mut b, "ice_wall", "hq");
    assert_eq!(piece(&b, bank).credits, 2);
    let incoming = hand(&mut b, "manegarm_skunkworks");
    let agenda = hand(&mut b, "project_atlas");
    let mut diwan = copy(&mut b, "diwan");
    diwan.faceup = true;
    b.game
        .runner_state
        .designated
        .push((diwan.uid, server.clone()));
    b.game.rig.push(diwan);
    b.game.corp.credits = 0;
    start(&mut b);
    let blocked = b.game.uid(agenda);
    assert!(
        !b.offers()
            .iter()
            .any(|a| a["card"] == blocked && a["server"] == server)
    );
    let upgrade = b.game.uid(incoming);
    b.choose(|a| a["card"] == upgrade && a["server"] == server);
    assert!(b.game.actions().contains(&Action::Select(existing)));
    assert!(!b.game.actions().contains(&Action::Select(host)));
    assert!(!b.game.actions().contains(&Action::Select(bank)));
    let old = b.game.uid(existing);
    b.choose(|a| a["card"] == old);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, existing));
    assert_eq!(site(&b, incoming), server);
    assert_eq!(piece(&b, bank).host, Some(host));
    assert_eq!(piece(&b, bank).credits, 1);
}

#[test]
fn a_stored_install_reserve_is_private_during_the_split_and_does_not_refill() {
    let mut b = table();
    let reserve = live(&mut b, "cybersand_harvester", "new");
    live(&mut b, "ice_wall", "hq");
    let ice = hand(&mut b, "palisade");
    b.game.manual_funding[Corp as usize] = true;
    b.game.corp.credits = 1;
    start(&mut b);
    let target = b.game.uid(ice);
    b.choose(|a| a["card"] == target && a["server"] == "hq");
    b.choose(|a| a["mode"] == "decline");
    let menu = b.game.actions();
    let quote = crate::view::view(&b.game, Corp, &menu);
    let account = &quote["funding"]["sources"][0];
    assert_eq!(account["uid"], b.game.uid(reserve));
    assert_eq!(account["total"], 2);
    assert_eq!(account["recurring"], false);
    let hidden = |b: &Board| {
        let opponent = crate::view::view(&b.game, Runner, &b.game.actions());
        assert!(opponent.get("funding").is_none());
        let rendered = opponent.to_string();
        assert!(!rendered.contains("palisade") && !rendered.contains("Palisade"));
        assert!(!rendered.contains(&target));
    };
    hidden(&b);
    for from_bank in [0, 1] {
        let mut branch = b.reopen();
        let i = menu
            .iter()
            .position(|a| *a == Action::Funding(from_bank))
            .unwrap();
        branch.choose_index(i, None);
        finish(&mut branch);
        assert_eq!(site(&branch, ice), "hq");
        assert_eq!(branch.game.corp.credits, from_bank);
        assert_eq!(piece(&branch, reserve).credits, 2 - from_bank);
        hidden(&branch);
        crate::pay::corp::start(&mut branch.game);
        assert_eq!(piece(&branch, reserve).credits, 2 - from_bank);
    }
}

#[test]
fn lady_liberty_replaces_only_the_existing_region() {
    let mut b = table();
    let grid = live(&mut b, "hokusai_grid", "new");
    let server = site(&b, grid);
    let other = live(&mut b, "perfect_recall", &server);
    let liberty = hand(&mut b, "lady_liberty");
    start(&mut b);
    let target = b.game.uid(liberty);
    b.choose(|a| a["card"] == target && a["server"] == server);
    if b.game.phase == Phase::Replace {
        b.choose(|a| a["answer"] == false || a["mode"] == "decline");
    }
    finish(&mut b);
    assert_eq!(site(&b, liberty), server);
    assert_eq!(site(&b, other), server);
    assert!(has(&b.game.corp.discard, grid));
}

#[test]
fn a_third_card_in_hq_only_unlocks_the_rez_that_it_can_pay_for() {
    for print in ["plutus", "corporate_town", "ibrahim_salem"] {
        let mut b = table();
        let root = install(&mut b, print, "new");
        b.game.corp.credits = 20;
        while b.game.corp.hand.len() > 1 {
            let discard = b.game.corp.hand.remove(0);
            b.game.corp.discard.push(discard);
        }
        start(&mut b);
        let target = b.game.uid(root);
        let offered = |b: &Board| b.offers().iter().any(|a| a["card"] == target);
        assert!(!offered(&b), "{print}");
        assert_eq!(b.game.corp.hand.len(), 2);
        b.kind("draw");
        finish(&mut b);
        assert_eq!(offered(&b), print == "plutus", "{print}");
    }
}
