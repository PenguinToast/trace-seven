use super::*;

#[test]
fn the_host_and_its_root_are_distinct_destinations_for_each_recstudio() {
    let mut b = board(Corp);
    let first = live(&mut b, "full_immersion_recstudio", "new");
    let second = live(&mut b, "full_immersion_recstudio", "new");
    let card = hand(&mut b, "pad_campaign");
    act(&mut b, Corp);
    let menu = offers(&b, card);
    for host in [first, second] {
        let server = site(&b, host);
        let destination = format!("host/{}", b.game.uid(host));
        assert!(menu.iter().any(|a| a["server"] == destination), "{menu:?}");
        let root = menu.iter().find(|a| a["server"] == server).unwrap();
        assert_eq!(root["serverInstall"]["required"], json!([b.game.uid(host)]));
    }
    let target = format!("host/{}", b.game.uid(second));
    b.choose(|a| a["server"] == target);
    assert_eq!(piece(&b, card).host, Some(second));
    assert!(installed(&b, first));
    assert!(
        !frame(&b, Runner)["servers"]
            .to_string()
            .contains("pad_campaign")
    );
}

#[test]
fn infiltration_labels_each_child_separately_from_the_next_root_upgrade() {
    let mut b = board(Runner);
    let studio = live(&mut b, "full_immersion_recstudio", "new");
    let remote = site(&b, studio);
    let host = format!("host/{}", b.game.uid(studio));
    let agenda = install(&mut b, "hostile_takeover", &host);
    let asset = install(&mut b, "pad_campaign", &host);
    let upgrade = install(&mut b, "caprice_nisei", &remote);
    act(&mut b, Runner);
    play(&mut b, "infiltration");
    boolean(&mut b, false);
    for (card, label, number) in [
        (agenda, "#{0}", 1),
        (asset, "#{0}", 2),
        (upgrade, "root {0}", 2),
    ] {
        let rows = offers(&b, card);
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert!(row["id"].is_null());
        let args = &row["labelMessage"]["args"];
        assert_eq!(args["1"]["key"], label);
        assert_eq!(args["1"]["args"]["0"], number);
        assert_eq!(args["0"]["key"] == "Hosted on {0}", card != upgrade);
    }
}

#[test]
fn hosted_children_have_independent_actions_and_can_each_be_targeted_by_launch() {
    let mut b = board(Corp);
    let studio = live(&mut b, "full_immersion_recstudio", "new");
    let site = format!("host/{}", b.game.uid(studio));
    let project = install(&mut b, "hostile_takeover", &site);
    let asset = install(&mut b, "pad_campaign", &site);
    // Seamless Launch requires cards installed on an earlier turn.
    b.game.serial += 1;
    act(&mut b, Corp);
    for child in [project, asset] {
        assert_eq!(face(&b, Corp, child)["uid"], b.game.uid(child));
        assert!(!offers(&b, child).is_empty());
    }
    play(&mut b, "seamless_launch");
    for child in [project, asset] {
        assert!(b.game.actions().contains(&Action::Select(child)));
    }
    select(&mut b, project);
    assert_eq!(piece(&b, project).advancement, 2);
}

#[test]
fn gorman_cashout_uses_only_the_selected_hosted_copy() {
    let mut b = board(Runner);
    let host = place(&mut b, "djinn", "");
    let [first, second] = [1, 3].map(|count| {
        let child = attach(&mut b, host, "gorman_drip_v1");
        edit(&mut b, child).virus = count;
        assert_eq!(face(&b, Runner, child)["counters"]["virus"], count);
        assert!(!offers(&b, child).is_empty());
        child
    });
    let before = b.game.runner.credits;
    ability(&mut b, second, 0);
    assert_eq!(piece(&b, first).host, Some(host));
    assert_eq!(b.game.runner.credits, before + 3);
}

#[test]
fn tags_survive_an_unaffordable_remove_and_charging_the_last_two_clears_them() {
    let mut b = board(Runner);
    b.game.runner.tags = 1;
    b.game.runner.credits = 1;
    b.game.runner.deck.clear();
    assert_eq!(frame(&b, Runner)["runner"]["tags"], 1);
    assert!(
        !b.offers()
            .iter()
            .any(|a| matches!(a["kind"].as_str(), Some("draw" | "remove-tag")))
    );
    exact(&mut b, Action::Credit);
    b.choose(|a| a["kind"] == "remove-tag" && a["creditCost"] == 2);
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.runner.tags, 0);
    assert!(!b.game.actions().contains(&Action::RemoveTag));
}

#[test]
fn purge_counts_and_clears_installed_viruses_but_preserves_held_cards() {
    let mut b = board(Corp);
    let ice = install(&mut b, "palisade", "hq");
    let bot = attach(&mut b, ice, "botulus");
    edit(&mut b, ice).virus = 2;
    edit(&mut b, bot).virus = 3;
    let madani = place(&mut b, "madani", "");
    let mut card = copy(&mut b, "leech");
    card.host = Some(madani);
    card.virus = 4;
    b.game.hosted.push(card);
    let installed = [ice, bot]
        .iter()
        .map(|&u| face(&b, Corp, u)["counters"]["virus"].as_i64().unwrap())
        .sum::<i64>();
    assert_eq!(installed, 5);
    act(&mut b, Corp);
    b.choose(|a| a["kind"] == "purge");
    assert_eq!(piece(&b, ice).virus + piece(&b, bot).virus, 0);
    assert_eq!(b.game.hosted[0].virus, 4);
}

#[test]
fn a_purge_with_no_viruses_still_costs_three_clicks_and_can_trigger_the_scored_ability() {
    for trigger in [false, true] {
        let mut b = board(Corp);
        b.game.corp.clicks = 3;
        if trigger {
            scored(&mut b, Corp, "cyberdex_sandbox");
        }
        let before = b.game.corp.credits;
        exact(&mut b, Action::Purge);
        assert_eq!(b.game.corp.clicks, 0);
        assert_eq!(b.game.corp.credits, before + if trigger { 4 } else { 0 });
    }
}

#[test]
fn a_zero_damage_operation_remains_a_paid_play_with_a_structured_warning() {
    let mut b = board(Corp);
    b.game.corp.clicks = 3;
    let op = hand(&mut b, "neurospike");
    let menu = offers(&b, op);
    let a = menu.iter().find(|a| a["kind"] == "play").unwrap();
    assert_eq!(a["secondary"], true);
    assert_eq!(
        a["playWarningMessage"],
        json!({"key":"{0} damage","args":{"0":0}})
    );
    assert!(a["labelMessage"].to_string().contains("{0} damage"));
    play_copy(&mut b, op);
    assert!(has(&b.game.corp.discard, op));
    assert_eq!(b.game.corp.clicks, 2);
}

#[test]
fn repeated_advancements_keep_the_trap_hidden_and_do_not_rez_it_at_zero_clicks() {
    let mut b = board(Corp);
    b.game.corp.clicks = 3;
    let trap = install(&mut b, "urtica_cipher", "new");
    let asset = install(&mut b, "spin_doctor", "new");
    act(&mut b, Corp);
    let before = b.game.corp.credits;
    for n in 1..=3 {
        let menu = offers(&b, trap);
        assert!(menu.iter().any(|a| a["kind"] == "advance"));
        assert!(menu.iter().any(|a| a["kind"] == "rez"));
        exact(&mut b, Action::Advance(trap));
        assert_eq!(b.game.corp.credits, before - n);
        assert_eq!(b.game.corp.clicks, 3 - n as u8);
        assert!(face(&b, Runner, trap).get("id").is_none());
    }
    for uid in [trap, asset] {
        let menu = offers(&b, uid);
        assert_eq!(menu.len(), 1);
        assert_eq!(menu[0]["kind"], "rez");
    }
    let target = b.game.uid(trap);
    b.choose(|a| a["kind"] == "rez" && a["card"] == target);
    assert!(piece(&b, trap).rezzed);
}

#[test]
fn conduit_run_source_and_other_program_prices_survive_a_shared_action_window() {
    let mut b = board(Runner);
    let conduit = install(&mut b, "conduit", "");
    let fermenter = install(&mut b, "fermenter", "");
    let artist = install(&mut b, "the_artist", "");
    hand(&mut b, "unity");
    let runs = offers(&b, conduit);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0]["pickVerbMessage"]["key"], "Run R&D");
    assert!(
        b.offers()
            .iter()
            .any(|a| a["kind"] == "run" && a["server"] == "rd" && a != &runs[0])
    );
    assert_eq!(
        offers(&b, fermenter)[0]["terms"]["boardPrice"],
        json!({"clicks":1,"trash":true})
    );
    assert_eq!(offers(&b, artist).len(), 2);
    ability(&mut b, conduit, 0);
    let run = b.game.run.as_ref().unwrap();
    assert_eq!(run.server, "rd");
    assert_eq!(run.source, Some(conduit));
}

#[test]
fn two_grip_copies_can_start_distinct_runs_and_the_trojan_has_two_physical_hosts() {
    let mut b = board(Runner);
    let first = hand(&mut b, "jailbreak");
    let source = hand(&mut b, "jailbreak");
    let bot = hand(&mut b, "botulus");
    let ice = [0, 1].map(|_| install(&mut b, "palisade", "rd"));
    act(&mut b, Runner);
    assert_eq!(
        offers(&b, bot)[0]["iceHosts"],
        json!(ice.map(|u| b.game.uid(u)))
    );
    for uid in [first, source] {
        assert!(!offers(&b, uid).is_empty());
    }
    play_copy(&mut b, source);
    b.choose(|a| a["server"] == "hq" || a["mode"] == "hq");
    let run = b.game.run.as_ref().unwrap();
    assert_eq!(run.server, "hq");
    assert_eq!(run.source, Some(source));
    assert!(has(&b.game.runner.hand, first));
}

#[test]
fn petty_cash_in_hq_cannot_displace_the_archived_copy() {
    let mut b = board(Corp);
    let hq = hand(&mut b, "petty_cash");
    let archived = discard(&mut b, "petty_cash");
    for uid in [hq, archived] {
        assert!(offers(&b, uid).iter().any(|a| a["kind"] == "play"));
    }
    let before = b.game.corp.credits;
    select(&mut b, archived);
    assert_eq!(b.game.corp.credits, before + 2);
    assert!(has(&b.game.corp.hand, hq));
    assert!(!has(&b.game.corp.discard, archived));
}

#[test]
fn an_expendable_agenda_also_has_distinct_new_and_existing_server_destinations() {
    let mut b = board(Corp);
    let op = hand(&mut b, "slash_and_burn_agriculture");
    let other = hand(&mut b, "slash_and_burn_agriculture");
    install(&mut b, "urtica_cipher", "new");
    act(&mut b, Corp);
    let menu = offers(&b, op);
    assert_eq!(menu.iter().filter(|a| a["server"].is_string()).count(), 2);
    assert!(menu.iter().any(|a| a["server"] == "new"));
    assert!(offers(&b, other).iter().any(|a| a["kind"] == "expend"));
    let selected = b.game.uid(op);
    b.choose(|a| a["kind"] == "expend" && a["card"] == selected);
    assert!(has(&b.game.corp.discard, op));
    assert!(has(&b.game.corp.hand, other));
}

#[test]
fn two_payouts_remain_orderable_before_a_fatal_final_draw() {
    let mut b = table();
    let first = live(&mut b, "nico_campaign", "new");
    edit(&mut b, first).credits = 3;
    let second = live(&mut b, "nico_campaign", "new");
    b.kind("keep");
    b.game.corp.deck.clear();
    b.kind("keep");
    assert_eq!(frame(&b, Corp)["phase"], "choice");
    assert_eq!(b.offers().len(), 2);
    for uid in [first, second] {
        assert_eq!(offers(&b, uid).len(), 1);
    }
}

#[test]
fn archives_search_has_its_own_mode_and_reveals_only_the_selected_agenda() {
    let mut b = board(Corp);
    let score = agenda(&mut b, "let_them_dream", "new");
    let target = roots::archived(&mut b, "offworld_office");
    let other = roots::archived(&mut b, "hostile_takeover");
    super::super::super::operation_modes::score(&mut b, score);
    for mode in ["hq", "archives", "decline"] {
        assert!(b.offers().iter().any(|a| a["mode"] == mode));
    }
    b.choose(|a| a["mode"] == "archives");
    for uid in [target, other] {
        assert_eq!(offers(&b, uid).len(), 1);
    }
    assert!(!frame(&b, Runner).to_string().contains("offworld_office"));
    select(&mut b, target);
    assert!(
        b.game
            .revealed
            .iter()
            .any(|r| r.name() == "offworld_office")
    );
    b.choose(|a| a["mode"] == "hq" || a["answer"] == true);
    assert!(has(&b.game.corp.hand, target));
    assert!(has(&b.game.corp.discard, other));
}
