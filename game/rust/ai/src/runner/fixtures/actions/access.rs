//! Choice, resolution and follow-up decisions use the same seat memory.
use super::*;

#[test]
fn clear_a_known_miss_when_the_filter_pays_out_without_taking_a_tag() {
    for (filter, top, expected) in [
        (
            json!({"id":"reboot_refragmenter","counters":{"power":3}}),
            "hedge_fund",
            "project_beale",
        ),
        (
            json!({"id":"reboot_refragmenter","counters":{"power":3}}),
            "napd_contract",
            "napd_contract",
        ),
        (json!("maya"), "hedge_fund", "hedge_fund"),
    ] {
        let mut p = access_position(json!({
            "corp":{"deck":[top,"project_beale"]},
            "runner":{"credits":0}, "rig":[filter]
        }));
        p.apply(Action::Run("rd".into()));
        settle(&mut p);
        assert_eq!(p.game.runner.tags, 0);
        assert_eq!(p.game.corp.deck[0].id, id(expected).unwrap());
    }
}

#[test]
fn deny_the_bioroid_rez_discount_on_rd_without_emptying_the_bank() {
    for asset in ["brain_taping_warehouse", "reboot_brain_taping_warehouse"] {
        for (credits, answer, remaining) in [(11, "trash", 7), (6, "leave", 6)] {
            let mut p = access_position(json!({
                "corp":{"deck":[asset]},
                "runner":{"credits":credits}
            }));
            let target = p.game.corp.deck[0].uid;
            p.apply(Action::Run("rd".into()));
            for _ in 0..32 {
                if p.game.side != Runner {
                    p.pass();
                } else if p.observe().phase == "access" {
                    break;
                } else {
                    p.step();
                }
            }
            let v = p.observe();
            assert_eq!(v.accessing.unwrap().id, Some(id(asset).unwrap()));
            assert!(
                v.offers
                    .iter()
                    .any(|a| a.access == Some(AccessKind::Trash) && a.credit_cost == 4)
            );
            assert_eq!(
                p.step().access.map(|k| k.key()),
                Some(answer),
                "{asset}, {credits} credits"
            );
            settle(&mut p);
            assert_eq!(p.game.runner.credits, remaining);
            assert_eq!(
                p.game.corp.discard.iter().any(|c| c.uid == target),
                answer == "trash"
            );
        }
    }
}

#[test]
fn stay_in_archives_when_the_agenda_is_known_and_preserve_stealth() {
    let mut p = pilot(
        "sidechannel",
        json!({
            "corp":{"discard":["offworld_office"]},
            "rig":["baker",{"id":"mantle","counters":{"credit":1}}]
        }),
    );
    let agenda = p.game.corp.discard[0].uid;
    p.game.corp.discard[0].faceup = true;
    let baker = p.game.handle(&p.game.rig[0]);
    let mantle = p.game.rig[1].uid;
    assert_eq!(p.game.rig[1].id.name(), "mantle");
    let seen = p.observe();
    assert_eq!(seen.rig[1].counters.credit, 1);
    p.choose(|a| a.card.as_ref() == Some(&baker));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|p| p.uid == agenda));
    assert_eq!(
        p.observe()
            .rig
            .iter()
            .find(|c| c.uid == p.game.handle(p.game.piece(mantle).unwrap()))
            .unwrap()
            .counters
            .credit,
        1
    );
}

#[test]
fn bypass_two_locked_lanes_via_archives_and_access_all_of_hq() {
    let mut p = pilot(
        "sidechannel",
        json!({
            "runner":{"identity":"mercury_chrome_libertador"},
            "corp":{"hand":["offworld_office","hedge_fund","hedge_fund"]},
            "rig":["baker",{"id":"mantle","counters":{"credit":1}},"docklands_pass"],
            "servers":[{"id":"hq","ice":["palisade"]},{"id":"rd","ice":["palisade"]}]
        }),
    );
    let baker = p.game.handle(&p.game.rig[0]);
    assert_eq!(p.game.rig.len(), 3);
    for site in ["hq", "rd"] {
        assert!(p.game.server(site).unwrap().ice[0].rezzed);
    }
    let target = p.game.corp.hand[0].uid;
    let first = p.step();
    assert_eq!(
        first.card,
        Some(baker),
        "selected {:?} {:?}",
        first.kind,
        first.server
    );
    let mut accesses = 0;
    for _ in 0..100 {
        if p.game.phase == Phase::Action {
            break;
        }
        if p.game.side == Runner {
            if p.observe().phase == "access" {
                accesses += 1;
            }
            p.step();
        } else {
            p.pass();
        }
    }
    assert_eq!(p.game.phase, Phase::Action);
    assert_eq!(accesses, 3);
    assert!(p.game.runner.scored.iter().any(|p| p.uid == target));
}

#[test]
fn use_a_bypass_counter_before_paying_for_the_decoder_or_losing_the_program() {
    let mut p = pilot(
        "sidechannel",
        json!({
            "corp":{"identity":"au_co_the_gold_standard_in_clones","scored":["offworld_office","offworld_office"]},
            "runner":{"identity":"mercury_chrome_libertador","hand":vec!["capybara";4],"credits":8},
            "rig":["sang_kancil",{"id":"malandragem","counters":{"power":2}}],
            "servers":[{"id":"remote1","root":["regenesis"],"ice":["diviner"]}]
        }),
    );
    let guarded = p.game.server("remote1").unwrap();
    assert!(guarded.ice[0].rezzed);
    assert_eq!(p.game.corp.scored.len(), 2);
    let agenda = guarded.root[0].uid;
    let tool = p.game.rig[1].uid;
    assert_eq!(p.game.rig[1].power, 2);
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|p| p.uid == agenda));
    assert_eq!(p.game.runner.credits, 8);
    assert!(p.game.rig.iter().any(|p| p.uid == tool));
    assert_eq!(p.game.piece(tool).unwrap().power, 1);
}

#[test]
fn remember_only_the_remote_card_actually_accessed_by_a_replacement() {
    let mut p = pilot(
        "sidechannel",
        json!({
            "runner":{"hand":["pinhole_threading"]},
            "servers":[{"id":"remote1","root":["urtica_cipher"]},{"id":"remote2","root":["offworld_office"]}]
        }),
    );
    let unseen = p.game.handle(&p.game.server("remote1").unwrap().root[0]);
    let target = p.game.handle(&p.game.server("remote2").unwrap().root[0]);
    let event = p.game.handle(&p.game.runner.hand[0]);
    p.choose(|a| a.card.as_ref() == Some(&event));
    for _ in 0..100 {
        if p.game.phase == Phase::Action {
            break;
        }
        if p.game.side == Runner {
            // The reference driver explicitly chooses Server 1 for the
            // event. A destination picker carries the server in its mode.
            let first = |a: &Offer| {
                a.pick_purpose == Some(PickPurpose::Run) && a.mode.as_deref() == Some("remote1")
            };
            if p.observe().offers.iter().any(first) {
                p.choose(first);
            } else {
                p.step();
            }
        } else {
            p.pass();
        }
    }
    assert_eq!(p.game.phase, Phase::Action);
    assert_eq!(p.memory.knowledge.known_root(&unseen), None);
    assert_eq!(
        p.memory.knowledge.known_root(&target),
        Some(id("offworld_office").unwrap())
    );
    // Checked roots and known agendas are the non-agenda and agenda
    // partitions of this map. Omitted handles belong to neither.
    assert_eq!(
        p.memory.knowledge.observed_roots(),
        &std::collections::BTreeMap::from([(target, id("offworld_office").unwrap())])
    );
    assert_eq!(p.pick().server.as_deref(), Some("remote2"));
}

/// tests/ai/ambushValue.test.ts. Access damage has a cost even when
/// the grip survives and a second paid action cannot follow this run.
#[test]
fn known_ambush_damage_is_a_cost_but_the_point_and_run_event_still_matter() {
    let quote = |name: &str, bank: i16, paid: bool| {
        let mut p = access_position(json!({
            "clicks":1,
            "runner":{"credits":6,"hand":["sure_gamble","sure_gamble","sure_gamble","sure_gamble","dirty_laundry"]},
            "corp":{"credits":bank},
            "servers":[{"id":"remote1","root":[{"id":name,"rezzed":true,"counters":{"advancement":1}}]}]
        }));
        p.opponent = List::from([(id(name).unwrap(), 3), (id("hedge_fund").unwrap(), 8)]);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        if paid {
            let event = v
                .offers
                .iter()
                .find(|a| a.kind == "play" && a.id == id("dirty_laundry").ok())
                .unwrap();
            seat.offered_route(event, "remote1")
        } else {
            seat.run("remote1", 0)
        }
    };
    let armed = quote("cerebral_overwriter", 30, false);
    let unarmed = quote("cerebral_overwriter", 2, false);
    assert!(quote("urtica_cipher", 30, false) <= 0);
    assert!(armed < unarmed, "{armed} vs {unarmed}");
    assert!(quote("cerebral_overwriter", 2, true) > unarmed);
    assert!(quote("gene_splicer", 30, false) > 0);
}
