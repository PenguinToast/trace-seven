use super::allocation::{attack, inspect};
use super::*;
use trace7_rules::{Occurrence, Side::Corp};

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
                .encounter_install(&s.server("hq").ice[0])
                .map(|(id, q)| (id, q.ordinary(0)))),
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
            assert_eq!(plan.layer(&layers[1]).unwrap().unwrap().credits, 0);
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
            "rig":["dzmz_optimizer",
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
                assert_eq!((accounts.ordinary, accounts.program), (0, 5 - cash));
                let (_, fee) = s.encounter_install(&site.ice[0]).unwrap();
                assert_eq!(fee.ordinary(accounts.program), 2);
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
