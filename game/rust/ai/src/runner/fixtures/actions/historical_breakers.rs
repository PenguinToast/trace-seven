use super::allocation::{attack, inspect};
use super::*;
use trace7_rules::{Occurrence, Side::Corp};

fn totals((pool, spent): (i64, crate::accounts::InstallSpend)) -> (i64, i64) {
    (pool, spent.total())
}

// tests/ai/historicalBreakers.test.ts
#[test]
fn the_last_credit_is_worth_spending_on_the_access_encounter() {
    let mut p = access_position(json!({
        "corp":{"deck":["chrysalis"]},
        "runner":{"credits":1,"hand":[]},"rig":["mimic"]
    }));
    let mut broken = false;
    p.apply(Action::Run("rd".into()));
    for _ in 0..80 {
        broken |=
            p.game.activity().events.iter().any(
                |e| matches!(&e.fact,Occurrence::Broken{ice,..} if ice.print.name()=="chrysalis"),
            );
        if p.game.winner.is_some() || p.game.phase == Phase::Action {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            p.pass();
        }
    }
    assert_eq!(p.game.winner, None);
    assert_eq!(p.game.runner.credits, 0);
    assert!(broken);
}

#[test]
fn installation_and_combined_pumps_share_the_same_bank() {
    for (program, ice, price) in [
        ("paperclip", "curtain_wall", 13),
        ("mkultra", "archer", 14),
        ("black_orchestra", "enigma", 6),
    ] {
        let mut p = access_position(json!({
            "corp":{"hand":["offworld_office"]},
            "runner":{"discard":[program],"credits":price},
            "servers":[{"id":"hq","ice":[{"id":ice,"rezzed":true}]}]
        }));
        let prize = p.game.corp.hand[0].uid;
        let copy = p.game.runner.discard[0].uid;
        assert!(
            !inspect(&mut p, Corp, |s| s.defense_at("hq", 0).1),
            "{program}"
        );
        assert_eq!(
            inspect(&mut p, Runner, |s| s
                .encounter_install(&s.server("hq").ice[0], &Default::default())
                .map(|(id, q)| (id, q.total()))),
            Some((id(program).unwrap(), price)),
            "{program}"
        );
        attack(&mut p, "hq");
        assert!(p.game.rig.iter().any(|q| q.uid == copy), "{program}");
        assert!(
            p.game.runner.scored.iter().any(|q| q.uid == prize),
            "{program}"
        );
        assert_eq!(p.game.runner.credits, 0, "{program}");
    }
}

#[test]
fn declarations_are_public_and_restrict_the_actual_installed_breaker() {
    for name in ["atman", "chameleon", "cyber_cypher"] {
        let mut p = access_position(json!({
            "runner":{"hand":[name]},
            "servers":[{"id":"rd","ice":[{"id":"enigma","rezzed":true}]},
                {"id":"hq","ice":[{"id":if name=="cyber_cypher"{"enigma"}else{"ice_wall"},"rezzed":true}]}]
        }));
        let other = p.game.server_mut("hq").unwrap().ice.pop().unwrap();
        // Play the actual install action and let the policy answer its
        // declaration menu while Enigma is still the only visible ice.
        let menu = p.game.actions();
        let view = p.observe();
        let i = view
            .offers
            .iter()
            .position(|a| a.kind == "play" && a.id == id(name).ok())
            .unwrap();
        p.memory = crate::memory_after(&view, &p.memory, p.context(), i).unwrap();
        p.apply(menu[i].clone());
        settle(&mut p);
        p.game.server_mut("hq").unwrap().ice.push(other);
        for side in [Corp, Runner] {
            inspect(&mut p, side, |seat| {
                assert_eq!(
                    seat.row_price(&seat.server("rd").ice[0]),
                    Some(2),
                    "{side:?} {name} {:?}",
                    seat.view.rig
                );
                assert_eq!(
                    seat.row_price(&seat.server("hq").ice[0]),
                    None,
                    "{side:?} {name}"
                );
            });
        }
    }
}

#[test]
fn bind_a_decoder_to_the_threatened_unrevealed_remote_then_take_its_prize() {
    let mut p = access_position(json!({
        "clicks":2,"runner":{"credits":7,"hand":["cyber_cypher"]},
        "corp":{"identity":"weyland_consortium_building_a_better_world","credits":7},
        "servers":[{"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":1}}],
            "ice":[{"id":"enigma","rezzed":false},{"id":"quandary","rezzed":false}]}]
    }));
    p.game.corp.points = p.game.goal - 2;
    p.opponent = List::from(["enigma", "quandary", "project_atlas"].map(|n| (id(n).unwrap(), 3)));
    let decoder = p.game.runner.hand[0].uid;
    let prize = p.game.server("remote1").unwrap().root[0].uid;
    for first in [true, false] {
        let choice = p.step();
        for _ in 0..80 {
            if p.game.winner.is_some() || p.game.phase == Phase::Action {
                break;
            }
            if p.game.side == Runner {
                p.step();
            } else if p.observe().offers.iter().any(|a| a.kind == "rez") {
                p.choose(|a| a.kind == "rez");
            } else {
                p.pass();
            }
        }
        if first {
            assert!(p.game.rig.iter().any(|q| q.uid == decoder), "{choice:?}");
        } else {
            assert!(
                p.game.runner.scored.iter().any(|q| q.uid == prize),
                "{choice:?}"
            );
        }
    }
}

#[test]
fn neither_a_discard_nor_a_final_power_use_can_be_budgeted_twice() {
    for name in ["faust", "cerberus_lady_h1"] {
        let mut p = access_position(json!({
            "runner":{"hand":if name=="faust"{vec!["sure_gamble";2]}else{vec![]}},
            "rig":[{"id":name,"counters":{"power":if name=="faust"{0}else{1}}}],
            "servers":[{"id":"hq","ice":vec![json!({"id":"wall_of_static","rezzed":true});2]}]
        }));
        inspect(&mut p, Runner, |seat| {
            let layers = &seat.server("hq").ice;
            let plan = seat
                .allocation(layers.iter().rev(), seat.hand.len() as i64, None)
                .unwrap();
            assert_eq!(plan.layer(&layers[1]).unwrap().unwrap().price.credits, 0);
            assert_eq!(plan.layer(&layers[0]), Some(None), "{name}");
        });
        assert!(inspect(&mut p, Corp, |s| s.defense_at("hq", 0).1), "{name}");
    }
}

#[test]
fn untrashable_zero_strength_ice_stays_installed_after_the_breach() {
    let mut p = access_position(json!({
        "corp":{"hand":["offworld_office"]},
        "rig":[{"id":"parasite","counters":{"virus":4}},"mimic"],
        "servers":[{"id":"hq","ice":[{"id":"architect","rezzed":true}]}]
    }));
    let ice = p.game.server("hq").unwrap().ice[0].uid;
    p.game.rig[0].host = Some(ice);
    let prize = p.game.corp.hand[0].uid;
    let mimic = p.game.rig.pop().unwrap();
    inspect(&mut p, Runner, |s| {
        let target = &s.server("hq").ice[0];
        assert!(target.strength.is_some_and(|n| n <= 0));
        assert_eq!(s.row_price(target), None);
    });
    p.game.rig.push(mimic);
    attack(&mut p, "hq");
    assert!(p.game.runner.scored.iter().any(|q| q.uid == prize));
    assert!(p.game.piece(ice).unwrap().rezzed);
    assert_eq!(p.game.rig[0].host, Some(ice));
}

#[test]
fn heap_installation_uses_the_pool_before_restricted_breaker_accounts() {
    // Same five-credit total. A discounted install needs two ordinary
    // credits. The combined pump and break can use all three recurring.
    for cash in [1, 2] {
        let mut p = access_position(json!({
            "corp":{"hand":["offworld_office"]},
            "runner":{"discard":["black_orchestra"],"credits":cash},
            "rig":["dzmz_optimizer","cleaver",
                {"id":"spinal_modem","counters":{"credit":2}},
                {"id":"lockpick","counters":{"credit":1}},
                {"id":"mantle","counters":{"credit":2-cash}}],
            "servers":[{"id":"hq","ice":[{"id":"enigma","rezzed":true}]}]
        }));
        let prize = p.game.corp.hand[0].uid;
        let copy = p.game.runner.discard[0].uid;
        for side in [Corp, Runner] {
            inspect(&mut p, side, |s| {
                let site = s.server("hq");
                let accounts = s.runner_accounts(site);
                assert_eq!((accounts.ordinary, accounts.program.total()), (0, 5 - cash));
                let (_, fee) = s
                    .encounter_install(&site.ice[0], &accounts.program)
                    .unwrap();
                assert_eq!(fee.ordinary(&accounts.program), 2);
            });
        }
        assert_eq!(inspect(&mut p, Corp, |s| s.run_defense("hq", 0, None).0), 2);
        attack(&mut p, "hq");
        assert_eq!(p.game.rig.iter().any(|q| q.uid == copy), cash == 2);
        assert_eq!(
            p.game.runner.scored.iter().any(|q| q.uid == prize),
            cash == 2
        );
    }
}

#[test]
fn duplicate_heap_triggers_preserve_the_single_copy_passage_quote() {
    for cash in [4, 5, 6, 17] {
        let mut p = access_position(json!({
            "corp":{"hand":["offworld_office"]},
            "runner":{"discard":["paperclip","paperclip"],"credits":cash},
            "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
        }));
        let prize = p.game.corp.hand[0].uid;
        let fee = inspect(&mut p, Runner, |s| {
            s.encounter_install(&s.server("hq").ice[0], &Default::default())
                .unwrap()
                .1
                .total()
        });
        attack(&mut p, "hq");
        let installed = p
            .game
            .rig
            .iter()
            .filter(|q| q.id == id("paperclip").unwrap())
            .count();
        assert_eq!(installed, usize::from(cash >= fee));
        assert_eq!(
            p.game.runner.scored.iter().any(|q| q.uid == prize),
            cash >= fee
        );
    }
}

#[test]
fn reserve_the_click_that_keeps_access_even_when_a_breaker_can_pay() {
    let position = |clicks| {
        access_position(json!({
            "clicks":clicks,
            "corp":{"hand":["offworld_office"]},
            "runner":{"credits":12}, "rig":["gordian_blade"],
            "servers":[{"id":"hq","ice":[{"id":"vertigo","rezzed":true}]}]
        }))
    };
    let mut p = position(1);
    assert!(inspect(&mut p, Runner, |s| s.run("hq", 0)) <= 0);
    let mut p = position(2);
    let prize = p.game.corp.hand[0].uid;
    assert!(inspect(&mut p, Runner, |s| s.run("hq", 0)) > 0);
    attack(&mut p, "hq");
    assert!(p.game.runner.scored.iter().any(|q| q.uid == prize));
}

#[test]
fn conditional_stop_accounts_for_unbroken_predecessors_before_declining_an_expensive_break() {
    let mut p = access_position(json!({
        "corp":{"hand":["offworld_office"], "deck":["hedge_fund"]},
        "runner":{"credits":19,"hand":["unity","unity"]}, "rig":["buzzsaw"],
        "servers":[{"id":"hq","ice":[{"id":"piranhas","rezzed":true}]}]
    }));
    let prize = p.game.corp.hand[0].uid;
    for side in [Corp, Runner] {
        inspect(&mut p, side, |s| {
            let ice = &s.server("hq").ice[0];
            let stop = s.conditional_stop(ice, 2, None).unwrap();
            assert_eq!(stop.subs[2].effect.end, Some("run"));
            assert!(s.conditional_stop(ice, 3, None).is_none());
        });
    }
    attack(&mut p, "hq");
    assert!(p.game.runner.scored.iter().any(|q| q.uid == prize));
}

#[test]
fn break_a_copy_when_another_rezzed_guard_supplies_a_stop() {
    for rezzed in [false, true] {
        let mut p = access_position(json!({
            "clicks":1,
            "runner":{"credits":12},
            "rig":["gordian_blade"],
            "servers":[{"id":"remote1","ice":["ravana_1_0"],"root":["project_beale"]},
                       {"id":"hq","ice":[{"id":"eli_1_0","rezzed":rezzed}]}]
        }));
        let v = p.observe();
        let site = v.servers.iter().find(|s| s.id == "remote1").unwrap();
        assert_eq!(site.ice[0].subs[0].effect.end == Some("run"), rezzed);
        let prize = p.game.server("remote1").unwrap().root[0].uid;
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert!(p.game.runner.scored.iter().any(|p| p.uid == prize));
    }
}

#[test]
fn hosted_run_money_in_a_trash_quote_is_still_available_on_access() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "runner":{"credits":3},
            "rig":[{"id":"ghost_runner","counters":{"credit":3}}],
            "servers":[{"id":"remote1","root":[{"id":"reboot_jackson_howard","rezzed":true}]}]
        }),
        &[("reboot_jackson_howard", 1), ("hedge_fund", 8)],
    );
    let copy = p.game.server("remote1").unwrap().root[0].uid;
    assert!(inspect(&mut p, Runner, |s| s.run("remote1", 0)) > 0);
    attack(&mut p, "remote1");
    assert!(p.game.corp.discard.iter().any(|q| q.uid == copy));
}

#[test]
fn an_incomplete_encounter_hit_requires_cover_or_an_entire_break() {
    for solvent in [false, true] {
        let mut p = access_position(json!({
            "corp":{"hand":["offworld_office"]},
            "runner":{"credits":if solvent {20}else{1},"hand":["unity","unity"]},"rig":["ninja"],
            "servers":[{"id":"hq","ice":[{"id":"anansi","rezzed":true}]}]
        }));
        let prize = p.game.corp.hand[0].uid;
        for side in [Corp, Runner] {
            inspect(&mut p, side, |s| {
                let ice = &s.server("hq").ice[0];
                assert_eq!(s.unbroken_damage(ice), 4);
                assert_eq!(s.breaks_needed(ice), 3);
            });
        }
        if solvent {
            attack(&mut p, "hq");
            assert!(p.game.runner.scored.iter().any(|q| q.uid == prize));
        } else {
            assert!(inspect(&mut p, Runner, |s| s.run("hq", 0)) <= 0);
        }
    }
}

#[test]
fn pay_for_a_draw_during_resolution_to_survive_the_remaining_hits() {
    let mut p = access_position(json!({
        "corp":{"hand":["offworld_office"]},
        "runner":{"credits":5,"hand":["unity","unity","unity"],"deck":["unity"]},
        "servers":[{"id":"hq","ice":[{"id":"anansi","rezzed":true}]}]
    }));
    // Force the encounter to model a previously hidden guard.
    attack(&mut p, "hq");
    assert!(p.game.runner.hand.is_empty());
    assert_eq!(p.game.runner.credits, 3);
    assert_ne!(p.game.winner, Some(Corp));
}

#[test]
fn buy_a_manual_stealth_pump_and_break_after_a_toll_empties_the_pool() {
    let mut p = access_position(json!({
        "clicks":1,
        "runner":{"credits":3},"rig":["refractor","reboot_blackat",{"id":"ghost_runner","counters":{"credit":2}}],
        "servers":[{"id":"remote1","ice":["tollbooth"],"root":["project_beale"]}]
    }));
    let prize = p.game.server("remote1").unwrap().root[0].uid;
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|p| p.uid == prize));
}

#[test]
fn a_subtype_change_covers_one_wrong_class_layer_this_turn() {
    let mut p = access_position(json!({
        "runner":{"credits":3}, "rig":["engolo"],
        "servers":[{"id":"remote1","root":["project_beale"],"ice":[{"id":"ice_wall","rezzed":true}]},{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    let rate = |seat: &Seat<'_>| seat.row_price(&seat.server("hq").ice[0]);
    assert_eq!(inspect(&mut p, Runner, rate), Some(3));
    attack(&mut p, "remote1");
    assert_eq!(p.game.runner.points, 2);
    assert_eq!(inspect(&mut p, Runner, rate), None);
}

#[test]
fn buy_a_subtype_grant_only_with_a_funded_matching_break() {
    for (tool, bank, win) in [("unity", 1, false), ("unity", 2, true), ("mimic", 2, true)] {
        let mut p = access_position(json!({
            "clicks":2, "runner":{"credits":bank,"hand":["pelangi"]}, "rig":[tool],
            "servers":[{"id":"remote1","root":["offworld_office"],
                "ice":[{"id":"ice_wall","rezzed":true}]}]
        }));
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.game.runner.points = 4;
        let install = p.step();
        assert_eq!(install.id == id("pelangi").ok(), win);
        if win {
            settle(&mut p);
            assert_eq!(p.step().server.as_deref(), Some("remote1"));
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
            assert_eq!(p.game.runner.credits, 0);
        }
    }
}

#[test]
fn two_walls_need_two_distinct_subtype_grants_even_with_two_counters() {
    for copies in [1, 2] {
        let mut rig = vec![json!("unity")];
        for _ in 0..copies {
            rig.push(json!({"id":"pelangi","counters":{"virus":2/copies}}));
        }
        let mut p = access_position(json!({
            "clicks":1,"runner":{"credits":2},"rig":rig,
            "servers":[{"id":"remote1","root":["offworld_office"],
                "ice":vec![json!({"id":"ice_wall","rezzed":true});2]}]
        }));
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.game.runner.points = 4;
        assert_eq!(
            inspect(&mut p, Corp, |s| s.defense_at("remote1", 0).1),
            copies == 1
        );
        assert_eq!(p.step().server.as_deref() == Some("remote1"), copies == 2);
        if copies == 2 {
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
            assert_eq!(p.game.runner.credits, 0);
        }
    }
}

#[test]
fn a_subtype_grant_saves_cash_but_is_not_spent_on_an_equal_native_break() {
    for (paid, keep) in [("engolo", 0), ("corroder", 1)] {
        let mut p = access_position(json!({
            "runner":{"credits":4},
            "rig":["unity",paid,{"id":"pelangi","counters":{"virus":1}}],
            "servers":[{"id":"remote1","root":["offworld_office"],
                "ice":[{"id":"ice_wall","rezzed":true}]}]
        }));
        attack(&mut p, "remote1");
        assert_eq!(p.game.runner.points, 2);
        assert_eq!(p.game.runner.credits, 3);
        let grant = p
            .game
            .rig
            .iter()
            .find(|p| p.id.name() == "pelangi")
            .unwrap();
        assert_eq!(grant.virus, keep);
    }
}

#[test]
fn a_last_click_grant_and_counter_pump_need_only_the_stopping_row() {
    for (power, bank, won, kept) in [(0, 2, false, 2), (1, 2, true, 0), (1, 3, true, 1)] {
        let mut p = access_position(json!({
            "clicks":2, "runner":{"credits":bank,"hand":["pelangi"]},
            "rig":[{"id":"propeller","counters":{"power":power}}],
            "servers":[{"id":"remote1","root":["offworld_office"],
                "ice":[{"id":"enigma","rezzed":true}]}]
        }));
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.game.runner.points = 4;
        assert_eq!(p.step().id == id("pelangi").ok(), won);
        if won {
            settle(&mut p);
            assert_eq!(p.step().server.as_deref(), Some("remote1"));
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
            assert_eq!(p.game.runner.credits, kept);
            assert_eq!(
                p.game
                    .rig
                    .iter()
                    .find(|r| r.id.name() == "propeller")
                    .unwrap()
                    .power,
                0
            );
        }
    }
}

#[test]
fn projected_prices_keep_named_fees_after_an_ordinary_discount() {
    let mut p = access_position(json!({
        "corp":{"scored":["reboot_oddly_specific_horoscope"]},
        "runner":{"hand":["mimic"]},
        "rig":["dzmz_optimizer"]
    }));
    let named = id("mimic").unwrap();
    p.game.named_cards.push((p.game.corp.scored[0].uid, named));
    assert_eq!(p.game.runner_hand_cost(&p.game.runner.hand[0]), 5);
    for side in [Runner, Corp] {
        p.game.side = side;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(
            s.install_price(named, InstallFrom::Standard(0), None, None)
                .map(totals),
            Some((5, 0))
        );
        assert_eq!(
            s.install_price(named, InstallFrom::Standard(4), None, None)
                .map(totals),
            Some((3, 0))
        );
        assert_eq!(
            s.install_price(
                named,
                InstallFrom::Standard(0),
                None,
                Some(&Default::default())
            )
            .map(totals),
            Some((6, 0))
        );
        // A proposed resource leaves the first program rebate available.
        // A prior program consumes it through this turn only.
        for (prior, now) in [("daily_casts", 5), ("unity", 6)] {
            let tool = s.grip_install(id(prior).unwrap()).program(s.server("rd"));
            s.with_rig(s.balances(), &[], Some(&tool), |next| {
                assert_eq!(
                    next.uncommitted_install(named, InstallWindow::Current, None),
                    Some(now)
                );
                assert_eq!(
                    next.uncommitted_install(named, InstallWindow::NextTurn, None),
                    Some(5)
                );
            });
        }
    }
}

#[test]
fn projected_prices_reserve_tags_and_reward_only_the_saving_from_a_stack_grant() {
    use trace7_rules::cards::selection::breach::Outcome;

    let mut p = access_position(json!({
        "clicks":1,
        "corp":{"scored":["reboot_oddly_specific_horoscope"]},
        "runner":{"deck":["gordian_blade"]},
        "rig":["dzmz_optimizer"],
        "servers":[{"id":"rd","ice":[{"id":"enigma","rezzed":true}]}]
    }));
    let target = id("gordian_blade").unwrap();
    p.own = [(target, 1)].into();
    p.game.named_cards.push((p.game.corp.scored[0].uid, target));
    let mut value = |cash, discount| {
        p.game.runner.credits = cash;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        s.program_replacement(Outcome::InstallProgram { discount, tags: 1 })
            .unwrap()
    };
    // Reserve two for the tag and three for the named fee. The optimizer
    // leaves just three ordinary credits for the breach grant to save.
    assert_eq!(value(4, 4), 0);
    assert_eq!(value(5, 2), 0);
    let exact = value(5, 3);
    assert!(exact > 0);
    assert_eq!(value(5, 4), exact);
    assert_eq!(value(8, 0) + 30, exact);
}

#[test]
fn projected_prices_keep_spent_first_uses_but_count_only_surviving_faceup_breakers() {
    let mut p = access_position(json!({
        "runner":{"hand":["principia"]},
        "rig":["dzmz_optimizer", "mimic", "gordian_blade"]
    }));
    p.game.runner.identity.id = id("kate_mac_mccaffrey_digital_tinker").unwrap();
    p.game.rig[2].faceup = false;
    // A different program was installed and then trashed this turn.
    p.game.runner_state.this_turn.installed_program = Some(p.game.serial);
    let target = id("principia").unwrap();
    let printed = target.card().cost.unwrap();
    assert_eq!(p.game.runner_hand_cost(&p.game.runner.hand[0]), printed - 1);
    for side in [Runner, Corp] {
        p.game.side = side;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let quote =
            |window, retired| s.install_cost(target, InstallFrom::Standard(0), retired, window);
        let breaker = s.rig().find(|p| p.id == id("mimic").ok()).unwrap();
        assert_eq!(
            quote(InstallWindow::Current, None),
            Some(i64::from(printed - 1))
        );
        assert_eq!(
            quote(InstallWindow::Current, Some(breaker)),
            Some(i64::from(printed))
        );
        assert_eq!(
            quote(InstallWindow::NextTurn, None),
            Some(i64::from(printed - 3))
        );
    }
}

#[test]
fn projected_prices_follow_the_heap_source_and_its_surviving_counters() {
    let mut p = access_position(json!({
        "runner":{"deck":["diesel"],"discard":["unity"]},
        "rig":["dj_fenris","reboot_chronicle"]
    }));
    let mut guest = p.game.runner.deck.pop().unwrap();
    guest.id = id("reboot_sonia_nahar_steadfast_salvager").unwrap();
    guest.faceup = true;
    guest.host = Some(p.game.rig[0].uid);
    p.game.hosted.push(guest);
    p.game.rig[0].power = 2;
    let target = id("unity").unwrap();
    assert_eq!(p.game.runner_hand_cost(&p.game.runner.discard[0]), 4);
    for side in [Runner, Corp] {
        p.game.side = side;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let quote = |from, retired| s.install_price(target, from, retired, None).map(totals);
        assert_eq!(quote(InstallFrom::Heap(0), None), Some((4, 0)));
        assert_eq!(quote(InstallFrom::Heap(4), None), Some((1, 0)));
        assert_eq!(quote(InstallFrom::Standard(0), None), Some((3, 0)));
        let retired = s.rig().find(|p| p.id == id("dj_fenris").ok()).unwrap();
        assert_eq!(quote(InstallFrom::Heap(0), Some(retired)), Some((2, 0)));
    }
}

#[test]
fn projected_prices_count_shared_viruses_at_the_refill_only() {
    let mut p = access_position(json!({
        "rig":[{"id":"pheromones","counters":{"virus":1,"credit":1}},{"id":"hivemind","counters":{"virus":2}}]
    }));
    for side in [Runner, Corp] {
        p.game.side = side;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let hq = s.server("hq");
        assert_eq!(s.runner_accounts(hq).ordinary, 1);
        assert_eq!(s.accounts_after(hq, None, None, true).ordinary, 3);
        let donor = s.rig().find(|p| p.id == id("hivemind").ok()).unwrap();
        assert_eq!(s.accounts_after(hq, None, Some(donor), true).ordinary, 1);
        let incoming = id("pheromones").unwrap();
        assert_eq!(s.grip_install(incoming).program(hq).counters.credit, 2);
        assert_eq!(
            s.grip_install(incoming)
                .retiring(Some(donor))
                .program(hq)
                .counters
                .credit,
            0
        );
        let mut now = s.run_funds();
        assert_eq!(now.pay("hq", 4), 3);
        let mut next = now.refreshed();
        assert_eq!(next.pay("hq", 4), 1);
        assert_eq!(
            s.accounts_after(s.server("rd"), None, None, true).ordinary,
            0
        );
    }
}

#[test]
fn projected_prices_carry_spending_and_refill_each_physical_run_account() {
    // After a purge Pheromones still holds three credits. Maui has
    // spent its own two. A single pooled top-up would miss both.
    let mut p = access_position(json!({
        "rig":[{"id":"pheromones","counters":{"credit":3}}, "maui"],
        "servers":[{"id":"hq","ice":["ice_wall","enigma"]}]
    }));
    for side in [Runner, Corp] {
        p.game.side = side;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let hq = s.server("hq");
        assert_eq!(s.accounts_after(hq, None, None, true).ordinary, 5);
        let mut funds = s.run_funds();
        assert_eq!(funds.pay("rd", 1), 1);
        assert_eq!(funds.pay("hq", 1), 0);
        let mut next = funds.clone().refreshed();
        assert_eq!(next.pay("hq", 5), 1);
        assert_eq!(next.refreshed().pay("hq", 5), 3);

        // A new installation adds only its own credits. The earlier
        // payment stays spent and HQ-only credits pay before Cezve.
        let tool = s.grip_install(id("cezve").unwrap()).program(hq);
        s.with_rig(s.balances(), &[], Some(&tool), |proposed| {
            let mut bought = funds.after_install(&proposed.run_funds());
            assert_eq!(bought.pay("hq", 2), 0);
            assert_eq!(bought.pay("rd", 3), 1);
            assert_eq!(bought.refreshed().pay("hq", 5), 1);
        });
    }
}

#[test]
fn projected_prices_do_not_match_anonymous_installs_or_reload_finite_credits() {
    let p = access_position(json!({"rig":[{"id":"ghost_runner","counters":{"credit":1}}]}));
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let rig = |name| {
        let tool = s.grip_install(id(name).unwrap()).program(s.server("hq"));
        s.with_rig(s.balances(), &[], Some(&tool), |next| next.run_funds())
    };
    let mut funds = s.run_funds();
    assert_eq!(funds.pay("remote1", 1), 0);
    let mut first = funds.after_install(&rig("ghost_runner"));
    assert_eq!(first.pay("remote1", 2), 0);
    let mut second = first.after_install(&rig("cezve"));
    // One hosted credit remains, and a fresh Cezve adds two for centrals.
    assert_eq!(second.pay("remote1", 2), 1);
    assert_eq!(second.pay("rd", 3), 1);
    let mut later = second.refreshed();
    assert_eq!(later.pay("remote1", 1), 1);
    assert_eq!(later.pay("hq", 3), 1);
}

#[test]
fn projected_prices_renew_install_sponsors_once_and_only_when_recurring() {
    let mut p = access_position(json!({
        "rig":["sahasrara", {"id":"ice_analyzer","counters":{"credit":1}}]
    }));
    let target = id("corroder").unwrap();
    for side in [Runner, Corp] {
        p.game.side = side;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let (recurring, finite) = (
            s.rig().find(|p| p.id == id("sahasrara").ok()).unwrap(),
            s.rig().find(|p| p.id == id("ice_analyzer").ok()).unwrap(),
        );
        assert_eq!(
            s.install_price(target, InstallFrom::Standard(0), Some(finite), None)
                .map(totals),
            Some((2, 0))
        );
        assert_eq!(
            s.opening_install_price(target, Some(finite), None)
                .map(totals),
            Some((0, 2))
        );
        assert_eq!(
            s.opening_install_price(target, Some(recurring), None)
                .map(totals),
            Some((1, 1))
        );
        assert_eq!(
            s.uncommitted_install(target, InstallWindow::Current, None),
            Some(1)
        );
        assert_eq!(
            s.uncommitted_install(target, InstallWindow::NextTurn, None),
            Some(0)
        );
        let (due, used) = s.opening_install_price(target, None, None).unwrap();
        assert_eq!((due, used.total()), (0, 2));
        assert_eq!(
            s.opening_install_price(target, None, Some(&used))
                .map(totals),
            Some((1, 3))
        );
        let tool = s.grip_install(target).program(s.server("rd"));
        s.with_rig(s.balances(), &[], Some(&tool), |next| {
            assert_eq!(
                next.uncommitted_install(target, InstallWindow::Current, None),
                Some(2)
            );
            assert_eq!(
                next.uncommitted_install(target, InstallWindow::NextTurn, None),
                Some(0)
            );
        });
    }
}

fn install_from_grip(p: &mut Pilot, name: &str) {
    p.game.side = Runner;
    let target = p
        .game
        .runner
        .hand
        .iter()
        .find(|q| q.id == id(name).unwrap())
        .unwrap()
        .uid;
    let play = p
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Install {uid,..} | Action::Play {uid,..} if *uid == target))
        .unwrap();
    p.apply(play);
    settle(p);
    assert!(p.game.rig.iter().any(|q| q.uid == target));
}

#[test]
fn one_sponsor_pays_for_the_installation_and_only_the_remaining_activations() {
    for n in [2, 3, 7] {
        let mut p = access_position(json!({
            "clicks":2, "runner":{"credits":0,"hand":["corroder"]},
            "rig":[{"id":"reboot_epiph4ny","counters":{"credit":n}}],
            "servers":[{"id":"remote1","ice":[{"id":"ice_wall","rezzed":true}],"root":["offworld_office"]}]
        }));
        let breaker = id("corroder").unwrap();
        let site = "remote1";
        p.game.runner.points = p.game.goal - 2;
        p.game.server_mut(site).unwrap().root[0].runner_seen = true;
        p.opponent =
            List::from(["offworld_office", "ice_wall", "hedge_fund"].map(|n| (id(n).unwrap(), 3)));
        for side in [Runner, Corp] {
            p.game.side = side;
            let v = p.observe();
            let s = Seat::new(&v, &p.memory, p.context());
            let change = s.grip_install(breaker);
            let (cash, paid) = change.price(0, None).unwrap();
            assert_eq!((cash, paid.total()), (0, 2));
            let room = s.server(site);
            let ice = &room.ice[0];
            let reaches_now = |seat: &Seat<'_>| {
                seat.contest_timing(
                    seat.server(site),
                    &seat.server(site).root[0],
                    seat.balances(),
                )
                .unwrap()
                .contest
                    == Some(0)
            };
            if side == Runner {
                assert_eq!(reaches_now(&s), n >= 3);
            } else {
                assert!(!reaches_now(&s));
                let mut public = Memory::default();
                public.knowledge.remember_public(&[], &["corroder"]);
                assert_eq!(reaches_now(&Seat::new(&v, &public, p.context())), n >= 3);
            }
            assert_eq!(
                s.installed_passage(change, ice, room, &paid),
                Some(i64::from(n == 2))
            );
            let tool = change.program(room);
            let bill = s
                .tool_bill(ice, &tool)
                .unwrap()
                .with_install(change.charge(0, false).unwrap());
            let mut held = s.runner_accounts(room).program;
            let mut bank = 0;
            assert_eq!(bill.pay(&mut bank, &mut held), (n >= 3).then_some(0));
            assert_eq!(held.total(), if n == 2 { 2 } else { n - 3 });
            s.with_payment(&paid, |next| {
                assert_eq!(
                    next.accounts_after(room, Some(&tool), None, true)
                        .program
                        .total(),
                    n - 2
                );
            });
        }
        install_from_grip(&mut p, "corroder");
        assert_eq!(
            (p.game.runner.credits, i64::from(p.game.rig[0].credits)),
            (0, n - 2)
        );
        if n >= 3 {
            p.choose(|a| a.kind == "run" && a.server.as_deref() == Some(site));
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
            assert_eq!(i64::from(p.game.rig[0].credits), n - 3);
        }
    }
}

#[test]
fn flexible_installation_credits_cannot_reappear_in_a_run_or_an_event() {
    for n in [2, 3] {
        let mut p = access_position(json!({
            "clicks":2, "runner":{"credits":0,"hand":["corroder"]},
            "rig":[{"id":"net_mercur","counters":{"credit":n}}],
            "servers":[{"id":"remote1","ice":[{"id":"ice_wall","rezzed":true}],"root":["offworld_office"]}]
        }));
        let breaker = id("corroder").unwrap();
        let site = "remote1";
        p.game.runner.points = p.game.goal - 2;
        p.game.server_mut(site).unwrap().root[0].runner_seen = true;
        p.opponent =
            List::from(["offworld_office", "ice_wall", "hedge_fund"].map(|n| (id(n).unwrap(), 3)));
        for side in [Runner, Corp] {
            p.game.side = side;
            let v = p.observe();
            let s = Seat::new(&v, &p.memory, p.context());
            let change = s.grip_install(breaker);
            let (pool, paid) = change.price(0, None).unwrap();
            assert_eq!((pool, paid.total()), (0, 2));
            let room = s.server(site);
            let event = s.event_payment(id("inside_job").unwrap(), 2);
            let prior = s.event_sponsors(event.shared);
            s.with_payment(&prior, |after| {
                assert_eq!(
                    after.grip_install(breaker).price(0, None).map(totals),
                    Some((4 - n, n - 2))
                );
            });
            let mut funds = s.run_funds();
            assert_eq!(funds.stealth(site), n);
            assert_eq!(funds.purchase(&paid), 0);
            assert_eq!(funds.available(site), n - 2);
            // A previous visit may have already consumed this same account.
            let mut earlier = s.run_funds();
            assert_eq!(earlier.pay(site, n - 1), 0);
            assert_eq!(earlier.purchase(&paid), 1);
            assert_eq!(earlier.stealth(site), 0);
            let tool = change.program(room);
            s.with_payment(&paid, |after| {
                let balances = after.runner_accounts(room);
                assert_eq!(balances.ordinary, n - 2);
                assert_eq!(balances.program.ordinary_stealth(), n - 2);
                let event = after.event_payment(id("inside_job").unwrap(), 2);
                assert_eq!((event.pool, event.shared), (4 - n, n - 2));
                let proposed = after.run_funds();
                assert_eq!(proposed.stealth(site), n - 2);
                assert_eq!(
                    s.run_funds().after_install(&proposed).available(site),
                    n - 2
                );
            });
            if side == Runner {
                let offer = v.offers.iter().find(|a| a.id == Some(breaker)).unwrap();
                let mut step = s.step(offer).unwrap();
                assert_eq!(step.income, 0);
                step.install = Some(&tool);
                let score = s.route_cents(site, None, 0, 2, None, Launch::Prepared(step));
                assert_eq!(score > 0, n == 3, "score {score} for {n}");
            }
        }
        install_from_grip(&mut p, "corroder");
        assert_eq!(i64::from(p.game.rig[0].credits), n - 2);
        if n == 3 {
            p.choose(|a| a.kind == "run" && a.server.as_deref() == Some(site));
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
        }
    }
}

#[test]
fn a_retired_host_takes_its_install_sponsor_with_it() {
    let mut p = access_position(json!({
        "rig":["scheherazade",{"id":"sahasrara","counters":{"credit":2}}]
    }));
    p.game.rig[1].host = Some(p.game.rig[0].uid);
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            let breaker = id("corroder").unwrap();
            let host = s.rig().find(|p| p.id == id("scheherazade").ok()).unwrap();
            let change = s.grip_install(breaker);
            assert_eq!(change.price(0, None).map(totals), Some((0, 2)));
            assert_eq!(
                change.retiring(Some(host)).price(0, None).map(totals),
                Some((2, 0))
            );
            assert_eq!(
                s.opening_install_price(breaker, Some(host), None)
                    .map(totals),
                Some((2, 0))
            );
        });
    }
}

#[test]
fn a_live_heap_quote_can_be_paid_entirely_from_a_sponsor() {
    let mut p = access_position(json!({
        "runner":{"credits":0, "discard":["corroder"]},
        "rig":["clone_chip", {"id":"sahasrara","counters":{"credit":2}}]
    }));
    p.game.phase = Phase::Start;
    let breaker = id("corroder").unwrap();
    let menu = p.game.actions();
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let recovery = s
        .heap_installs()
        .into_iter()
        .find(|b| b.target.id == Some(breaker))
        .unwrap_or_else(|| panic!("expected a live recovery, got {menu:?}"));
    assert_eq!(recovery.credits, 0);
    p.apply(menu[recovery.action].clone());
    if !p.game.rig.iter().any(|p| p.id == breaker) {
        p.choose(|a| a.id == Some(breaker));
    }
    assert!(p.game.rig.iter().any(|p| p.id == breaker));
    assert_eq!(p.game.runner.credits, 0);
    let balance = |p: &Pilot| {
        p.game
            .rig
            .iter()
            .find(|p| p.id == id("sahasrara").unwrap())
            .unwrap()
            .credits
    };
    assert_eq!(balance(&p), 0);
    // The start window precedes the recurring-credit refill.
    settle(&mut p);
    assert_eq!(balance(&p), 2);
}

#[test]
fn spending_on_a_program_cannot_reduce_the_hardware_sponsor() {
    let mut p = access_position(json!({
        "clicks":3, "runner":{"credits":0,"hand":["corroder","akamatsu_mem_chip"]},
        "rig":[{"id":"sahasrara","counters":{"credit":2}},{"id":"inside_man","counters":{"credit":1}}]
    }));
    for side in [Runner, Corp] {
        p.game.side = side;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let (price, paid) = s
            .grip_install(id("corroder").unwrap())
            .price(0, None)
            .unwrap();
        assert_eq!((price, paid.total()), (0, 2));
        let old = s.rig().find(|p| p.id == id("sahasrara").ok()).unwrap();
        let hardware = s.grip_install(id("akamatsu_mem_chip").unwrap());
        assert_eq!(hardware.price(0, Some(&paid)).map(totals), Some((0, 3)));
        assert_eq!(
            hardware
                .retiring(Some(old))
                .price(0, Some(&paid))
                .map(totals),
            Some((0, 3))
        );
        s.with_payment(&paid, |next| {
            assert_eq!(
                next.uncommitted_install(hardware.id, InstallWindow::Current, None),
                Some(0)
            );
        });
    }
    install_from_grip(&mut p, "corroder");
    assert_eq!((p.game.rig[0].credits, p.game.rig[1].credits), (0, 1));
    install_from_grip(&mut p, "akamatsu_mem_chip");
    assert_eq!((p.game.rig[1].credits, p.game.runner.credits), (0, 0));
}

#[test]
fn a_virus_purchase_consumes_the_breaker_credit_on_its_own_turn() {
    let mut p = access_position(json!({
        "runner":{"credits":0, "hand":["datasucker"]},
        "rig":["corroder", {"id":"cyberfeeder","counters":{"credit":1}}]
    }));
    for side in [Runner, Corp] {
        p.game.side = side;
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let virus = id("datasucker").unwrap();
        let user = crate::accounts::Payer {
            print: id("corroder").unwrap(),
            uid: None,
            ice: "",
        };
        let room = s.server("hq");
        let (pool, now) = s.grip_install(virus).price(0, None).unwrap();
        assert_eq!((pool, now.total()), (0, 1));
        s.with_payment(&now, |next| {
            assert_eq!(next.runner_accounts(room).program.available(user), 0);
            assert_eq!(
                next.accounts_after(room, None, None, true)
                    .program
                    .available(user),
                1
            );
        });
        s.with_payment(&now, |next| {
            let (pool, later) = next.opening_install_price(virus, None, None).unwrap();
            assert_eq!((pool, later.total()), (0, 1));
            next.with_payment(&later, |after| {
                assert_eq!(
                    after
                        .accounts_after(room, None, None, true)
                        .program
                        .available(user),
                    0
                )
            });
        });
        let (pool, later) = s.opening_install_price(virus, None, None).unwrap();
        assert_eq!((pool, later.total()), (0, 1));
        s.with_payment(&later, |next| {
            assert_eq!(
                next.accounts_after(room, None, None, true)
                    .program
                    .available(user),
                0
            );
        });
    }
    install_from_grip(&mut p, "datasucker");
    assert_eq!((p.game.rig[1].credits, p.game.runner.credits), (0, 0));
}

#[test]
fn consecutive_purchases_share_install_credits_and_the_first_program_rebate() {
    let p = access_position(json!({
        "rig":["dzmz_optimizer", "reboot_subsidized_processor", {"id":"reboot_sahasrara", "counters":{"credit":2}}]
    }));
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let first = id("mimic").unwrap();
    let second = id("gordian_blade").unwrap();
    let (cash, used) = seat
        .install_price(first, InstallFrom::Standard(0), None, None)
        .unwrap();
    assert_eq!((cash, used.total()), (0, 1));
    assert_eq!(
        seat.install_price(second, InstallFrom::Standard(0), None, Some(&used))
            .map(totals),
        Some((2, 2))
    );
    let retired = v
        .rig
        .iter()
        .find(|p| p.id == id("reboot_sahasrara").ok())
        .unwrap();
    assert_eq!(
        seat.install_price(first, InstallFrom::Standard(0), Some(retired), None)
            .map(totals),
        Some((1, 0))
    );
}

#[test]
fn recover_a_tutor_to_buy_and_use_a_decoder_before_lethal_damage() {
    let mut p = access_position(json!({
        "runner":{"credits":6,"hand":["diesel"],"deck":["reboot_gs_striker_m1","reboot_nerve_agent"],"discard":["self_modifying_code"]},
        "rig":["reboot_clone_chip","reboot_subsidized_processor",{"id":"reboot_sahasrara","counters":{"credit":2}}],
        "servers":[{"id":"remote1","ice":[{"id":"merlin","rezzed":true}],"root":["project_beale"]}]
    }));
    for q in p
        .game
        .runner
        .deck
        .iter()
        .chain(&p.game.runner.hand)
        .chain(&p.game.runner.discard)
        .chain(&p.game.rig)
    {
        *p.own.entry(q.id).or_default() += 1;
    }
    attack(&mut p, "remote1");
    assert_eq!(p.game.runner.points, 2);
    assert!(
        p.game
            .rig
            .iter()
            .any(|q| q.id == id("reboot_gs_striker_m1").unwrap())
    );
}

#[test]
fn a_retention_counter_pays_for_an_encounter_then_the_last_use_is_disposable() {
    for layers in [1, 2] {
        let mut p = access_position(json!({
            "clicks":2,
            "runner":{"credits":8,"hand":["sure_gamble","sure_gamble"]},
            "rig":["crypsis"],
            "servers":[{"id":"remote1","root":["project_atlas"],"ice":vec![json!({"id":"wall_of_static","rezzed":true});layers]}]
        }));
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.game.runner.points = p.game.goal - 2;
        p.opponent = List::from(
            ["wall_of_static", "project_atlas", "hedge_fund"].map(|n| (id(n).unwrap(), 3)),
        );
        assert_eq!(
            inspect(&mut p, Corp, |s| s.defense_at("remote1", 0).1),
            layers > 1
        );
        if layers == 2 {
            let a = p.step();
            assert_eq!(a.kind, "ability", "{a:?}");
            settle(&mut p);
            assert_eq!(p.game.rig[0].virus, 1);
            assert!(!inspect(&mut p, Corp, |s| s.defense_at("remote1", 0).1));
        }
        let a = p.step();
        assert_eq!(a.server.as_deref(), Some("remote1"), "{a:?}");
        settle(&mut p);
        assert_eq!(p.game.winner, Some(Runner));
        assert!(p.game.rig.is_empty());
    }
}

#[test]
fn a_last_disposable_break_cannot_be_used_again_on_the_inner_guard() {
    for power in [0, 1] {
        let mut p = access_position(json!({
            "corp":{"hand":["project_atlas"]},
            "runner":{"credits":8,"hand":["sure_gamble"]},
            "rig":[{"id":"revolver","counters":{"power":power}}],
            "servers":[{"id":"hq","ice":vec![json!({"id":"guard","rezzed":true});2]}]
        }));
        assert_eq!(
            inspect(&mut p, Corp, |s| s.defense_at("hq", 0).1),
            power == 0
        );
        if power == 1 {
            attack(&mut p, "hq");
            assert_eq!(p.game.runner.points, 2);
            assert!(p.game.rig.is_empty());
        }
    }
}

#[test]
fn a_preparatory_click_keeps_the_sole_breaker_for_the_second_prize() {
    let mut p = access_position(json!({
        "clicks":3,
        "runner":{"credits":8,"hand":["sure_gamble","sure_gamble"]},
        "rig":["crypsis"],
        "servers":[
            {"id":"remote1","root":["project_atlas"],"ice":[{"id":"wall_of_static","rezzed":true}]},
            {"id":"remote2","root":["project_atlas"],"ice":[{"id":"wall_of_static","rezzed":true}]}
        ]
    }));
    for room in ["remote1", "remote2"] {
        p.game.server_mut(room).unwrap().root[0].runner_seen = true;
    }
    p.game.runner.points = p.game.goal - 4;
    p.opponent =
        List::from(["wall_of_static", "project_atlas", "hedge_fund"].map(|n| (id(n).unwrap(), 3)));
    let charge = p.step();
    assert_eq!(charge.id, id("crypsis").ok(), "{charge:?}");
    settle(&mut p);
    assert_eq!(p.game.rig[0].virus, 1);
    for retained in [true, false] {
        let a = p.step();
        assert_eq!(a.kind, "run", "{a:?}");
        settle(&mut p);
        assert_eq!(!p.game.rig.is_empty(), retained);
        if retained {
            assert_eq!(p.game.rig[0].virus, 0);
        }
    }
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn save_the_barrier_answer_before_a_funded_unknown_guard_despite_an_installed_decoder() {
    for (backup, bank, charge) in [
        ("gordian_blade", 5, true),
        ("gordian_blade", 0, false),
        ("corroder", 5, false),
    ] {
        let mut p = access_position(json!({
            "clicks":3, "corp":{"credits":bank},
            "runner":{"credits":8,"hand":["sure_gamble","sure_gamble"]},
            "rig":["crypsis",backup],
            "servers":[
                {"id":"remote1","root":["project_atlas"],"ice":[{"id":"wall_of_static","rezzed":false}]},
                {"id":"hq","ice":[{"id":"wall_of_static","rezzed":true}]}
            ]
        }));
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.opponent = List::from(
            ["wall_of_static", "project_atlas", "hedge_fund"].map(|n| (id(n).unwrap(), 3)),
        );
        let copy = p.game.rig[0].uid;
        if charge {
            let a = p.step();
            assert_eq!(a.id, id("crypsis").ok(), "{a:?}");
            settle(&mut p);
            assert_eq!(p.game.rig[0].virus, 1);
        }
        let a = p.step();
        assert_eq!(a.server.as_deref(), Some("remote1"), "{a:?}");
        for _ in 0..64 {
            if p.game.phase == Phase::Action {
                break;
            }
            if p.game.side == Runner {
                p.step();
            } else if let Some(rez) = p
                .game
                .actions()
                .into_iter()
                .find(|a| matches!(a, Action::Rez { .. }))
            {
                p.apply(rez);
            } else {
                p.pass();
            }
        }
        assert_eq!(p.game.server("remote1").unwrap().ice[0].rezzed, bank > 0);
        assert_eq!(p.game.runner.points, 2);
        assert!(p.game.rig.iter().any(|q| q.uid == copy && q.virus == 0));
    }
}

#[test]
fn install_a_fresh_power_balance_only_if_the_old_copy_cannot_close() {
    for (breaker, ice, layers, power, buy) in [
        ("revolver", "guard", 2, 0, true),
        ("revolver", "guard", 2, 6, false),
        ("propeller", "pharos", 1, 1, true),
        ("propeller", "pharos", 1, 3, false),
    ] {
        let mut p = access_position(json!({
            "clicks":2, "runner":{"credits":8,"hand":[breaker,"sure_gamble"]},
            "rig":[{"id":breaker,"counters":{"power":power}}],
            "servers":[{"id":"remote1","root":["project_atlas"],
                "ice":vec![json!({"id":ice,"rezzed":true});layers]}]
        }));
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.game.runner.points = p.game.goal - 2;
        p.opponent = List::from([ice, "project_atlas", "hedge_fund"].map(|n| (id(n).unwrap(), 3)));
        let a = p.step();
        assert_eq!(a.id == id(breaker).ok(), buy, "{a:?}");
        settle(&mut p);
        if p.game.winner.is_none() {
            let a = p.step();
            assert_eq!(a.server.as_deref(), Some("remote1"), "{a:?}");
            settle(&mut p);
        }
        assert_eq!(p.game.winner, Some(Runner));
    }
}

#[test]
fn installment_from_a_companion_keeps_the_pool_for_the_encounter() {
    for balance in [1, 2] {
        let mut p = access_position(json!({
            "clicks":2,
            "runner":{"credits":1,"hand":["corroder"]},
            "rig":[{"id":"paladin_poemu","counters":{"credit":balance}}],
            "servers":[{"id":"remote1","ice":[{"id":"ice_wall","rezzed":true}],
              "root":["offworld_office"]}]
        }));
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.game.runner.points = p.game.goal - 2;
        p.opponent =
            List::from(["offworld_office", "hedge_fund", "ice_wall"].map(|n| (id(n).unwrap(), 3)));
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let breaker = id("corroder").unwrap();
        let purchase = v.offers.iter().find(|a| a.id == Some(breaker)).unwrap();
        assert_eq!(s.install_debit(purchase, breaker), 2 - balance);
        assert_eq!(
            totals(s.install_payment(id("dr_nuka_vrolyck").unwrap(), 1, None)),
            (1, 0)
        );
        let reaches_now = |seat: &Seat<'_>| {
            let room = seat.server("remote1");
            seat.contest_timing(room, &room.root[0], seat.balances())
                .unwrap()
                .contest
                == Some(0)
        };
        assert_eq!(reaches_now(&s), balance == 2);
        let mut answering = p.game.clone();
        answering.side = Corp;
        let corp = answering.observe(Corp, &[]).unwrap();
        let mut public = Memory::default();
        let ctx = Context {
            level: ARCHITECT,
            ..Default::default()
        };
        assert!(!reaches_now(&Seat::new(&corp, &public, ctx)));
        public.knowledge.remember_public(&[], &["corroder"]);
        assert_eq!(reaches_now(&Seat::new(&corp, &public, ctx)), balance == 2);
        if balance == 2 {
            assert_eq!(p.step().id, Some(breaker));
            settle(&mut p);
            assert_eq!(p.game.runner.credits, 1);
            assert_eq!(p.step().server.as_deref(), Some("remote1"));
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
        }
    }
}
