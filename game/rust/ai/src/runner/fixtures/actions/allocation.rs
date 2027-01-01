use super::*;
use trace7_rules::Side::{self, Corp};

/// Observe the board from either seat without sharing the policy memory
/// or offers of the other side.
pub(super) fn inspect<T>(p: &mut Pilot, side: Side, read: impl FnOnce(&Seat<'_>) -> T) -> T {
    let actor = std::mem::replace(&mut p.game.side, side);
    let view = p.game.observe(side, &[]).unwrap();
    p.game.side = actor;
    read(&Seat::new(&view, &Memory::default(), p.context()))
}

pub(super) fn attack(p: &mut Pilot, server: &str) {
    p.choose(|a| a.kind == "run" && a.server.as_deref() == Some(server));
    settle(p);
    assert!(p.game.run.is_none());
}

#[test]
fn the_same_grip_loss_can_spend_or_preserve_the_only_answer_to_a_remote() {
    let mut p = access_position(json!({
        "clicks":2, "runner":{"credits":3,"hand":["corroder","sure_gamble"]},
        "servers":[{"id":"remote1","root":["project_atlas"],
            "ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    p.game.server_mut("remote1").unwrap().root[0].faceup = true;
    inspect(&mut p, Runner, |s| {
        let breaker = s.hand.iter().find(|p| p.id == id("corroder").ok()).unwrap();
        let event = s
            .hand
            .iter()
            .find(|p| p.id == id("sure_gamble").ok())
            .unwrap();
        let mut w = s.balances();
        w.grip -= 1;
        assert_eq!(s.projected_race(w, None, &[&event.uid], None), 0.);
        assert_eq!(s.projected_race(w, None, &[&breaker.uid], None), -2.);
        w.cash -= 2;
        w.clicks -= 1;
        assert_eq!(
            s.projected_race(w, None, &[&breaker.uid], Some(breaker)),
            0.
        );
    });
}

#[test]
fn installation_strength_counts_only_the_surviving_piles_from_either_seat() {
    let mut p = access_position(json!({
        "runner":{"hand":["cradle","sure_gamble","sure_gamble"],"discard":["cradle","rising_tide"]},
        "rig":["rising_tide","corroder"]
    }));
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            let site = s.server("rd");
            let copy = |name| {
                s.view
                    .runner
                    .discard
                    .iter()
                    .find(|p| p.id == id(name).ok())
                    .unwrap()
            };
            let cradle = id("cradle").unwrap();
            // A grip install leaves two cards. Recovering a copy from
            // the heap or searching the stack leaves three.
            assert_eq!(s.grip_install(cradle).program(site).strength, Some(3));
            assert_eq!(
                s.heap_install(copy("cradle"))
                    .unwrap()
                    .program(site)
                    .strength,
                Some(2)
            );
            assert_eq!(s.new_install(cradle).program(site).strength, Some(2));
            if side == Runner {
                let held = s.hand.iter().find(|p| p.id == Some(cradle)).unwrap();
                let added = s.visible_install(cradle, Some(&held.uid)).program(site);
                s.with_rig(s.balances(), &[], Some(&added), |next| {
                    assert_eq!(next.hand.len(), 2);
                    assert_eq!(next.new_install(cradle).program(site).strength, Some(3));
                });
            }
            let rising = s.rig().find(|p| p.id == id("rising_tide").ok()).unwrap();
            let old = s.rig().find(|p| p.id == id("corroder").ok()).unwrap();
            let movement = s.heap_install(copy("rising_tide")).unwrap();
            let added = movement.program(site);
            assert_eq!(added.uid, copy("rising_tide").uid);
            assert_eq!(added.strength, Some(1));
            // Removing a fracter from the heap also weakens the copy
            // already installed, unless the trade puts another one back.
            assert_eq!(
                s.companion_after_install(rising, &added, None, site)
                    .unwrap()
                    .strength,
                Some(1)
            );
            assert_eq!(movement.retiring(Some(old)).program(site).strength, Some(2));
            assert!(
                s.companion_after_install(rising, &added, Some(old), site)
                    .is_none()
            );
            s.with_rig(s.balances(), &[&old.uid], Some(&added), |next| {
                assert!(!next.remaining_heap().any(|p| p.uid == added.uid));
                let later = next.new_install(rising.id.unwrap()).retiring(Some(old));
                assert_eq!(later.program(site).strength, Some(2));
                assert_eq!(later.space(), 1);
            });
        });
    }
}

#[test]
fn each_seat_sees_the_loss_of_the_last_installed_answer() {
    let mut p = access_position(json!({
        "clicks":1, "runner":{"credits":1}, "rig":["corroder","corroder"],
        "servers":[{"id":"remote1","root":["project_atlas"],
            "ice":[{"id":"ice_wall","rezzed":true}]}]
    }));
    for (side, revealed, stakes) in [(Runner, false, 0.), (Corp, false, 2.), (Runner, true, -2.)] {
        p.game.server_mut("remote1").unwrap().root[0].faceup = revealed;
        inspect(&mut p, side, |s| {
            let spent = [s.view.rig[0].uid.as_str(), s.view.rig[1].uid.as_str()];
            assert_eq!(s.projected_race(s.balances(), None, &spent[..1], None), 0.);
            assert_eq!(s.projected_race(s.balances(), None, &spent, None), stakes);
            assert_eq!(
                s.projected_race(s.balances(), Some("remote1"), &spent, None),
                0.
            );
        });
    }
}

#[test]
fn a_mid_encounter_exit_prices_only_the_remaining_hit_and_funded_remote() {
    for (cash, cards, trap, safe, placed, continue_run) in [
        (8, 5, "byte", 3, 1, true),
        (7, 5, "byte", 3, 1, false),
        (8, 3, "byte", 3, 1, false),
        (8, 5, "urtica_cipher", 3, 1, false),
        (8, 5, "fujii_asset_retrieval", 3, 1, true),
        (8, 5, "fujii_asset_retrieval", 1, 1, false),
        // Even the lethal agenda could now score out before a retry.
        (8, 5, "fujii_asset_retrieval", 1, 2, true),
        (7, 5, "fujii_asset_retrieval", 1, 2, false),
    ] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":2,
                "runner":{"credits":cash,"hand":vec!["sure_gamble"; cards]},
                "corp":{"credits":5},
                "rig":["curupira"],
                "servers":[{"id":"remote1","root":[
                    {"id":"offworld_office","counters":{"advancement":placed}},
                    {"id":"manegarm_skunkworks","rezzed":true}],
                    "ice":[{"id":"hafrun","rezzed":true},{"id":"karuna","rezzed":true}]}]
            }),
            &[
                ("offworld_office", safe),
                (trap, 2),
                ("manegarm_skunkworks", 1),
            ],
        );
        p.game.corp.points = p.game.goal - 1;
        attack(&mut p, "remote1");
        assert_eq!(
            p.game.runner.points > 0,
            continue_run,
            "{cash} {cards} {trap}"
        );
        assert_eq!(
            p.game.runner.hand.len(),
            cards - if continue_run { 4 } else { 2 }
        );
    }
}

#[test]
fn escape_before_the_second_hit_if_a_successful_transfer_still_funds_an_ambush() {
    for (bank, stay) in [(7, false), (6, true)] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":1,
                "runner":{"credits":2,"hand":["transfer_of_wealth","sure_gamble",
                    "sure_gamble","sure_gamble","sure_gamble"]},
                "corp":{"credits":bank, "hand":["hedge_fund","hedge_fund"]},
                "servers":[{"id":"hq","ice":[{"id":"karuna","rezzed":true}]}]
            }),
            &[("hedge_fund", 3), ("byte", 1), ("karuna", 1)],
        );
        p.choose(|a| a.kind == "play" && a.id == id("transfer_of_wealth").ok());
        settle(&mut p);
        assert_eq!(p.game.runner.hand.len(), if stay { 0 } else { 2 });
        assert_eq!(p.game.corp.credits, if stay { bank - 3 } else { bank });
        assert_eq!(p.game.runner.credits, if stay { 8 } else { 2 });
    }
}

fn remote(ice: &[&str], rig: Value, cash: i64) -> Pilot {
    let mut p = access_position(json!({
        "runner":{"credits":cash,"hand":vec!["sure_gamble";5]},
        "rig":rig,
        "servers":[{"id":"remote1","root":["offworld_office"],
            "ice":ice.iter().map(|id|json!({"id":id,"rezzed":true})).collect::<Vec<_>>()}],
    }));
    p.game.server_mut("remote1").unwrap().root[0].faceup = true;
    p
}

// tests/ai/gripBreaks.test.ts
#[test]
fn two_weakens_save_a_discard_then_the_pump_covers_both_batches() {
    let mut p = access_position(json!({
        "runner":{"credits":5,"hand":vec!["sure_gamble";5]},
        "corp":{"deck":["offworld_office"]},
        "servers":[{"id":"rd","ice":[{"id":"pharos","rezzed":true}]}],
        "rig":[{"id":"audrey_v2","counters":{"virus":4}},{"id":"leech","counters":{"virus":4}},"rising_tide"]
    }));
    let prize = p
        .game
        .corp
        .deck
        .iter()
        .find(|p| p.id.name() == "offworld_office")
        .unwrap()
        .uid;
    for side in [Runner, Corp] {
        inspect(&mut p, side, |seat| {
            let s = seat.server("rd");
            let quote = seat
                .allocation(s.ice.iter().rev(), 5, None)
                .unwrap()
                .layer(&s.ice[0])
                .flatten()
                .unwrap();
            assert_eq!(
                (
                    quote.price.credits,
                    quote.price.grip,
                    quote.weaken,
                    quote.price.virus
                ),
                (0, 1, 2, 2),
                "{side:?}"
            );
        });
    }
    attack(&mut p, "rd");
    assert!(p.game.runner.scored.iter().any(|c| c.uid == prize));
    assert_eq!(p.game.runner.credits, 5);
    assert_eq!(p.game.runner.hand.len(), 4);
    assert_eq!(p.game.rig[0].virus, 2);
    assert_eq!(p.game.rig[1].virus, 3);
    assert_eq!(p.game.runner.tags, 0);
}

#[test]
fn unlisted_runners_pay_the_quoted_grip_and_virus_cost_to_pass_a_stop() {
    for level in [APPRENTICE, 1] {
        let mut p = access_position(json!({
            "runner":{"hand":vec!["sure_gamble";4]},
            "corp":{"deck":["offworld_office"]},
            "servers":[{"id":"rd","ice":[{"id":"sleipnir","rezzed":true}]}],
            "rig":[{"id":"audrey_v2","counters":{"virus":2}}]
        }));
        p.level = level;
        inspect(&mut p, Runner, |seat| {
            let layers = &seat.server("rd").ice;
            assert!(seat.opponent.is_none());
            assert!(seat.passage(layers, 0, 1).is_none());
            assert!(seat.passage(layers, 0, 4).is_some());
        });
        attack(&mut p, "rd");
        assert_eq!(p.game.runner.scored[0].id.name(), "offworld_office");
        assert_eq!(p.game.runner.hand.len(), 2);
        assert_eq!(p.game.rig[0].virus, 0);
    }
}

#[test]
fn two_hantu_cannot_both_reserve_the_same_hivemind_counter() {
    for donor in 0..=2 {
        let mut p = access_position(json!({
            "runner":{"credits":8},
            "servers":[{"id":"rd","ice":vec![json!({"id":"karuna","rezzed":true});2]}],
            "rig":[{"id":"hantu","counters":{"virus":0}},{"id":"hantu","counters":{"virus":0}},
                {"id":"hivemind","counters":{"virus":donor}},{"id":"cache","counters":{"virus":3}}]
        }));
        inspect(&mut p, Runner, |seat| {
            let ice = &seat.server("rd").ice;
            let tool = seat.rig().find(|p| p.id == id("hantu").ok()).unwrap();
            assert_eq!(
                seat.breaker_quote_at(tool, &ice[0], 3, 2).map(|p| p.virus),
                (donor > 0).then_some(1)
            );
            let plan = seat.allocation(ice.iter().rev(), 0, None);
            let funded = ice
                .iter()
                .filter(|layer| {
                    plan.as_ref()
                        .and_then(|p| p.layer(layer))
                        .flatten()
                        .is_some_and(|p| p.price.virus == 1)
                })
                .count();
            assert_eq!(funded, donor);
            if donor == 2 {
                let mut traversal = crate::runner::alternatives::Traversal::default();
                let plan = plan.unwrap();
                for (left, layer) in [1, 0].into_iter().zip(ice.iter().rev()) {
                    plan.commit(layer, &mut traversal);
                    seat.with_counters(&traversal.counters, "rd", |next| {
                        let holder = next.rig().find(|p| p.id == id("hivemind").ok()).unwrap();
                        assert_eq!(holder.counters.virus, left);
                        assert_eq!(next.counted_viruses(tool, false), left);
                    });
                }
            }
        });
    }
}

#[test]
fn the_next_run_sees_both_the_empty_breaker_and_the_partly_spent_donor() {
    let mut p = access_position(json!({
        "runner":{"credits":8},
        "servers":[{"id":"rd","ice":vec![json!({"id":"karuna","rezzed":true});2]}],
        "rig":[{"id":"hantu","counters":{"virus":1}},
               "progenitor",{"id":"hivemind","counters":{"virus":2}},
               {"id":"cache","counters":{"virus":3}},"aumakua"]
    }));
    p.game.rig[2].host = Some(p.game.rig[1].uid);
    for side in [Runner, Corp] {
        inspect(&mut p, side, |seat| {
            let ice = &seat.server("rd").ice;
            let plan = seat.allocation(ice.iter().rev(), 0, None).unwrap();
            let mut crossing = crate::runner::alternatives::Traversal::default();
            for layer in ice.iter().rev() {
                assert_eq!(plan.layer(layer).flatten().unwrap().price.virus, 1);
                plan.commit(layer, &mut crossing);
            }
            seat.with_counters(&crossing.counters, "rd", |later| {
                let tool = |name| later.rig().find(|p| p.id == id(name).ok()).unwrap();
                assert_eq!(tool("hantu").counters.virus, 0);
                assert_eq!(tool("hivemind").counters.virus, 1);
                assert_eq!(later.virus_stock(tool("hivemind"), true), 1);
                assert_eq!(tool("cache").counters.virus, 3);
                assert_eq!(tool("aumakua").strength, Some(1));
                let guards = &later.server("rd").ice;
                let next = later.allocation(guards.iter().rev(), 0, None).unwrap();
                assert_eq!(
                    guards
                        .iter()
                        .filter(|layer| next.layer(layer).flatten().is_some())
                        .count(),
                    1
                );
            });
            assert_eq!(seat.rig().map(|p| p.counters.virus).sum::<i64>(), 6);
        });
    }
}

#[test]
fn an_ice_attachment_and_an_inner_breaker_share_one_donor() {
    for (donor, funded) in [(1, 1), (2, 2)] {
        let mut p = remote(
            &["karuna", "ice_wall"],
            json!([
                {"id":"hantu","counters":{"virus":0}},
                {"id":"botulus","counters":{"virus":0}},
                {"id":"hivemind","counters":{"virus":donor}},
                {"id":"cache","counters":{"virus":3}}
            ]),
            6,
        );
        p.game.rig[1].host = Some(p.game.server("remote1").unwrap().ice[1].uid);
        inspect(&mut p, Runner, |seat| {
            let layers = &seat.server("remote1").ice;
            let plan = seat.allocation(layers.iter().rev(), 0, None).unwrap();
            let mut crossing = crate::runner::alternatives::Traversal::default();
            let mut crossed = 0;
            for layer in layers.iter().rev() {
                if plan.layer(layer).flatten().is_some() {
                    plan.commit(layer, &mut crossing);
                    crossed += 1;
                }
            }
            assert_eq!(crossed, funded);
            seat.with_counters(&crossing.counters, "remote1", |later| {
                assert_eq!(
                    later
                        .rig()
                        .find(|p| p.id == id("hivemind").ok())
                        .unwrap()
                        .counters
                        .virus,
                    0
                );
                assert_eq!(later.rig().map(|p| p.counters.virus).sum::<i64>(), 3);
            });
        });
    }
}

#[test]
fn two_encounters_cannot_share_the_same_discard_or_counter() {
    for (grip, virus, stop) in [(1, 2, true), (2, 2, false), (2, 1, true)] {
        let mut p = access_position(json!({
            "runner":{"hand":vec!["sure_gamble";grip]},
            "servers":[{"id":"rd","ice":vec![json!({"id":"palisade","rezzed":true});2]}],
            "rig":[{"id":"audrey_v2","counters":{"virus":virus}}]
        }));
        assert_eq!(
            inspect(&mut p, Runner, |s| s.defense_at("rd", 0).1),
            stop,
            "{grip} cards, {virus} counters"
        );
    }
}

#[test]
fn a_public_deck_list_does_not_price_the_unrevealed_inner_layer() {
    let mut p = access_position(json!({
        "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":false},{"id":"pharos","rezzed":true}]}],
        "rig":[{"id":"leech","counters":{"virus":2}},"cleaver"]
    }));
    p.opponent = List::from(["palisade", "pharos"].map(|n| (id(n).unwrap(), 1)));
    inspect(&mut p, Runner, |seat| {
        let s = seat.server("rd");
        assert_eq!(s.ice[0].id, None);
        let outer = &s.ice[1];
        assert_eq!(outer.id, id("pharos").ok());
        let plan = seat.allocation(s.ice.iter().rev(), 0, None).unwrap();
        let known = seat.allocation(std::iter::once(outer), 0, None).unwrap();
        assert_eq!(plan.layer(outer), known.layer(outer));
    });
}

// tests/ai/leech.test.ts
#[test]
fn one_counter_avoids_a_pump_and_recharges_on_the_successful_central_run() {
    let mut p = access_position(json!({
        "corp":{"hand":["offworld_office"],"scored":["offworld_office","offworld_office"]},
        "runner":{"credits":2},
        "servers":[{"id":"hq","ice":[{"id":"n_pot","rezzed":true}]}],
        "rig":["buzzsaw",{"id":"leech","counters":{"virus":1}}]
    }));
    let prize = p.game.corp.hand[0].uid;
    assert_eq!(p.game.corp.points, 4);
    inspect(&mut p, Corp, |seat| {
        let site = seat.server("hq");
        assert_eq!(seat.row_price(&site.ice[0]), Some(5));
        assert_eq!(seat.defense_at("hq", 0).0, 2.);
    });
    p.level = 1;
    assert_eq!(inspect(&mut p, Corp, |seat| seat.defense_at("hq", 0).0), 5.);
    p.level = ARCHITECT;
    attack(&mut p, "hq");
    assert!(p.game.runner.scored.iter().any(|c| c.uid == prize));
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(p.game.rig[1].virus, 1);
}

#[test]
fn each_installed_copy_only_funds_one_reduction_across_two_layers() {
    for (number, price) in [(1, 7.), (2, 4.)] {
        let mut rig = vec![json!("buzzsaw")];
        rig.extend(std::iter::repeat_n(
            json!({"id":"leech","counters":{"virus":1}}),
            number,
        ));
        let mut p = remote(&["sleipnir", "sleipnir"], json!(rig), 4);
        p.game.runner.clicks = 1;
        let prize = p.game.server("remote1").unwrap().root[0].uid;
        assert_eq!(
            inspect(&mut p, Corp, |seat| seat.defense_at("remote1", 0).0),
            price
        );
        if number == 1 {
            assert_ne!(p.pick().server.as_deref(), Some("remote1"));
            continue;
        }
        assert_eq!(p.step().server.as_deref(), Some("remote1"));
        settle(&mut p);
        assert!(p.game.runner.scored.iter().any(|c| c.uid == prize));
        assert_eq!(p.game.runner.credits, 0);
    }
}

#[test]
fn bank_the_counter_for_the_more_expensive_inner_pump() {
    for charges in [1, 2] {
        let mut p = remote(
            &["sleipnir", "ballista"],
            json!(["buzzsaw","carmen",{"id":"leech","counters":{"virus":charges}}]),
            5,
        );
        let prize = p.game.server("remote1").unwrap().root[0].uid;
        assert_eq!(
            inspect(&mut p, Corp, |seat| seat.defense_at("remote1", 0).0),
            5.
        );
        attack(&mut p, "remote1");
        assert!(p.game.runner.scored.iter().any(|c| c.uid == prize));
        assert_eq!(p.game.runner.credits, 0);
        assert_eq!(p.game.rig[2].virus, charges - 1);
    }
}

// tests/ai/breakDiscounts.test.ts
fn defense(p: &mut Pilot, server: &str, price: Option<f64>) {
    for side in [Corp, Runner] {
        let (tax, stop) = inspect(p, side, |s| s.defense_at(server, 0));
        assert_eq!(stop, price.is_none(), "{side:?} at {server}, tax {tax}");
        if let Some(want) = price {
            assert_eq!(tax, want, "{side:?} at {server}");
        }
    }
}

fn duel(p: &mut Pilot) {
    p.choose(|a| a.kind == "run" && a.server.as_deref() == Some("remote1"));
    let mut corp = Memory::default();
    for _ in 0..40 {
        if p.game.run.is_none() {
            break;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            let next = decide(&p.observe(), &corp, p.context()).unwrap();
            corp = next.memory;
            p.apply(p.game.actions()[next.index].clone());
        }
    }
    assert!(p.game.run.is_none());
}

fn contest(p: &mut Pilot, won: bool) {
    let prize = p.game.server("remote1").unwrap().root[0].uid;
    duel(p);
    assert_eq!(
        p.game.runner.scored.iter().any(|c| c.uid == prize),
        won,
        "cash {}, tools {:?}",
        p.game.runner.credits,
        p.game
            .rig
            .iter()
            .map(|p| (p.id.name(), p.power, p.virus))
            .collect::<Vec<_>>()
    );
}

fn ship(credits: i64) -> Pilot {
    remote(
        &["ivik", "maskirovka"],
        json!([{"id":"endurance","counters":{"power":3}},"cleaver"]),
        credits,
    )
}

fn vial() -> Value {
    json!({"id":"poison_vial","counters":{"power":3}})
}

#[test]
fn save_the_last_multirow_activation_for_the_costlier_inner_layer() {
    let mut p = ship(1);
    defense(&mut p, "remote1", Some(1.));
    contest(&mut p, true);
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(p.game.rig[0].power, 2);
}

#[test]
fn a_followup_break_cannot_open_an_encounter() {
    let mut p = remote(&["logjam"], json!([vial()]), 5);
    defense(&mut p, "remote1", None);
    contest(&mut p, false);
    assert_eq!(p.game.rig[0].power, 3);
}

#[test]
fn a_hosted_opener_unblocks_a_conditional_followup_without_credits() {
    let mut p = remote(
        &["logjam"],
        json!([vial(),{"id":"botulus","counters":{"virus":1}}]),
        0,
    );
    p.game.rig[1].host = Some(p.game.server("remote1").unwrap().ice[0].uid);
    inspect(&mut p, Runner, |seat| {
        let layer = &seat.server("remote1").ice[0];
        let plan = seat.allocation(std::iter::once(layer), 0, None).unwrap();
        let mut crossing = crate::runner::alternatives::Traversal::default();
        plan.commit(layer, &mut crossing);
        seat.with_counters(&crossing.counters, "remote1", |after| {
            assert_eq!(after.server("remote1").ice[0].hosted[0].counters.virus, 0);
            assert_eq!(
                after
                    .rig()
                    .find(|p| p.id == id("poison_vial").ok())
                    .unwrap()
                    .counters
                    .power,
                2
            );
        });
    });
    defense(&mut p, "remote1", Some(0.));
    contest(&mut p, true);
    assert_eq!(p.game.rig[1].virus, 0);
    assert_eq!(p.game.rig[0].power, 2);
}

#[test]
fn suppress_the_host_before_using_its_inactive_attachment() {
    let mut p = remote(
        &["magnet"],
        json!([{"id":"botulus","counters":{"virus":1}},"hush"]),
        5,
    );
    let host = p.game.server("remote1").unwrap().ice[0].uid;
    let mut hush = p.game.rig.pop().unwrap();
    p.game.rig[0].host = Some(host);
    defense(&mut p, "remote1", None);
    contest(&mut p, false);
    p.until_action();
    assert_eq!(p.game.rig[0].virus, 1);
    hush.host = Some(host);
    p.game.rig.push(hush);
    defense(&mut p, "remote1", Some(0.));
    contest(&mut p, true);
    assert_eq!(p.game.rig[0].virus, 0);
}

#[test]
fn buy_one_break_to_unlock_a_counter_instead_of_paying_for_all_rows() {
    let mut p = remote(&["logjam"], json!([vial(), "gauss"]), 3);
    defense(&mut p, "remote1", Some(1.));
    contest(&mut p, true);
    assert_eq!(p.game.runner.credits, 2);
    assert_eq!(p.game.rig[0].power, 2);
}

#[test]
fn save_a_one_shot_reduction_for_the_more_expensive_decoder_pump() {
    let mut p = remote(
        &["sleipnir", "ballista"],
        json!(["carmen", "buzzsaw", "devil_charm"]),
        5,
    );
    let charm = p.game.rig[2].uid;
    defense(&mut p, "remote1", Some(5.));
    contest(&mut p, true);
    assert_eq!(p.game.runner.credits, 0);
    assert!(p.game.runner.removed.iter().any(|c| c.uid == charm));
}

#[test]
fn combine_two_expendable_sources_to_remove_a_stop_without_a_breaker() {
    let tools = json!(["devil_charm", "arruaceiras_crew"]);
    let mut p = remote(&["scatter_field"], tools.clone(), 2);
    defense(&mut p, "remote1", Some(2.));
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
    assert!(p.game.server("remote1").is_none_or(|s| s.ice.is_empty()));
    assert_eq!(p.game.runner.tags, 0);
    assert_eq!(p.game.runner.credits, 0);

    // Neither a missing ordinary credit nor a second guarded layer
    // can be covered by promising the same two pieces twice.
    let mut poor = remote(&["scatter_field"], tools.clone(), 1);
    contest(&mut poor, false);
    assert!(poor.game.runner.removed.is_empty());
    let mut two = remote(&["hive", "hive"], tools, 4);
    defense(&mut two, "remote1", None);
}

#[test]
fn a_tag_trigger_can_only_spend_the_surplus_above_the_follow_up() {
    for (cash, bad_pub, connection, install) in [
        (2, 0, "friend_of_a_friend", false),
        (3, 0, "friend_of_a_friend", true),
        (2, 1, "friend_of_a_friend", true),
        (2, 0, "hannah_wheels_pilintra", true),
    ] {
        let mut p = remote(&["ablative_barrier"], json!(["arruaceiras_crew"]), cash);
        p.game.bad_pub = bad_pub;
        p.game.runner.identity.id = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        p.game.runner.hand[0].id = id(connection).unwrap();
        p.game.runner.clicks = 2;
        p.opponent = List::from([
            (id("ablative_barrier").unwrap(), 1),
            (id("offworld_office").unwrap(), 1),
            (id("hedge_fund").unwrap(), 8),
        ]);
        attack(&mut p, "remote1");
        assert_eq!(p.game.runner.tags, 1);
        assert_eq!(p.game.runner.points, 2);
        assert_eq!(p.game.runner.credits, 0);
        assert!(p.game.server("remote1").is_none_or(|s| s.ice.is_empty()));
        assert_eq!(
            p.game.rig.iter().any(|p| p.id == id(connection).unwrap()),
            install
        );
    }
}

#[test]
fn remove_tag_and_damage_ice_when_the_follow_up_is_lethal() {
    for finisher in [true, false] {
        let mut p = remote(
            &["unsmiling_tsarevna"],
            json!(["devil_charm", "arruaceiras_crew"]),
            4,
        );
        p.game.runner.clicks = 1;
        p.game.runner.hand.truncate(3);
        p.opponent = List::from([
            (id("unsmiling_tsarevna").unwrap(), 1),
            (id("offworld_office").unwrap(), 1),
            (id("hedge_fund").unwrap(), 8),
        ]);
        if finisher {
            let hit = id("end_of_the_line").unwrap();
            p.game.corp.deck[0].id = hit;
            p.opponent.insert(hit, 1);
            p.opponent.insert(id("hedge_fund").unwrap(), 7);
        }
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let ice = &s.server("remote1").ice[0];
        let pay = s
            .allocate_route(std::iter::once(ice), 3, Some(4), 0)
            .and_then(|plan| plan.layer(ice).flatten());
        assert_eq!(pay.is_some_and(|p| p.trash.is_some()), finisher);
        if finisher {
            attack(&mut p, "remote1");
            assert_eq!(p.game.runner.points, 2);
            assert_eq!(p.game.runner.tags, 0);
            assert_eq!(p.game.runner.hand.len(), 3);
        }
    }
}

#[test]
fn draw_for_removal_before_selling_counters_when_the_steal_needs_a_click() {
    let mut p = access_position(json!({
        "runner":{"credits":5,"tags":1,"hand":vec!["deep_dive";3],"deck":["devil_charm"]},
        "rig":["arruaceiras_crew",{"id":"fermenter","counters":{"virus":3}}],
        "servers":[{"id":"rd","ice":[{"id":"scatter_field","rezzed":true}]},
            {"id":"hq","ice":[{"id":"scatter_field","rezzed":true}]},
            {"id":"remote1","ice":[{"id":"scatter_field","rezzed":true}],
            "root":[{"id":"melies_city_luxury_line","counters":{"advancement":2}}]}]
    }));
    p.game.turn = 9;
    p.game.corp.points = 3;
    p.own = List::from([
        (id("arruaceiras_crew").unwrap(), 1),
        (id("fermenter").unwrap(), 1),
        (id("deep_dive").unwrap(), 3),
        (id("devil_charm").unwrap(), 1),
        (id("sure_gamble").unwrap(), 8),
    ]);
    p.opponent = List::from([
        (id("melies_city_luxury_line").unwrap(), 1),
        (id("scatter_field").unwrap(), 3),
        (id("hedge_fund").unwrap(), 8),
    ]);
    assert!(inspect(&mut p, Runner, |s| s.server("remote1").root[0]
        .print()
        .is_none()));
    assert_eq!(p.step().kind, "draw");
    settle(&mut p);
    assert_eq!(p.step().id, id("devil_charm").ok());
    settle(&mut p);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.runner.points, 3);
}

#[test]
fn a_hosted_break_discounts_only_its_own_copy_of_the_same_ice() {
    let mut p = remote(
        &["logjam", "logjam"],
        json!([{"id":"botulus","counters":{"virus":1}},"gauss"]),
        5,
    );
    p.game.rig[0].host = Some(p.game.server("remote1").unwrap().ice[0].uid);
    defense(&mut p, "remote1", Some(5.));
    contest(&mut p, true);
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(p.game.rig[0].virus, 0);
}

#[test]
fn a_marked_break_uses_the_recorded_target_even_without_install_memory() {
    let mut p = access_position(json!({
        "runner":{"credits":1,"hand":vec!["sure_gamble";5]},
        "rig":["gauss","boomerang"],
        "servers":[
            {"id":"remote1","root":["offworld_office"],"ice":[{"id":"logjam","rezzed":true}]},
            {"id":"hq","ice":[{"id":"logjam","rezzed":true}]}
        ]
    }));
    let tool = p.game.rig[1].uid;
    let site = p.game.server_mut("remote1").unwrap();
    site.root[0].faceup = true;
    let ice = site.ice[0].uid;
    p.game.runner_state.marked_ice.push((tool, Some(ice)));
    defense(&mut p, "hq", Some(3.));
    defense(&mut p, "remote1", Some(1.));
    contest(&mut p, true);
    assert_eq!(p.game.runner.credits, 0);
    assert!(p.game.rig.iter().all(|c| c.uid != tool));
}

#[test]
fn an_unpayable_first_encounter_uses_the_last_counter_now() {
    let mut p = ship(0);
    duel(&mut p);
    assert_eq!(p.game.rig[0].power, 1);
}

/// One click left to steal a previously accessed NAPD Contract. The
/// inner Ice Wall costs one credit and the agenda costs four more.
fn steal_behind_thorns(breaker: &str, cash: i16, grip: usize, damage: usize) {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":1,
            "runner":{"credits":cash, "hand":vec!["sure_gamble";grip]},
            "corp":{"credits":0},
            "rig":[breaker],
            "servers":[{"id":"remote1","root":["napd_contract"],
                "ice":[{"id":"ice_wall","rezzed":true},{"id":"wall_of_thorns","rezzed":true}]}]
        }),
        &[
            ("ice_wall", 1),
            ("wall_of_thorns", 1),
            ("napd_contract", 1),
            ("hedge_fund", 8),
        ],
    );
    p.game.runner.points = p.game.goal - 2;
    let prize = &mut p.game.server_mut("remote1").unwrap().root[0];
    prize.runner_seen = true;
    let copy = prize.uid;
    let first = p.step();
    assert_eq!(first.server.as_deref(), Some("remote1"), "{first:?}");
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
    assert!(p.game.runner.scored.iter().any(|c| c.uid == copy));
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(p.game.runner.hand.len(), grip - damage);
}

#[test]
fn take_one_net_hit_to_fund_the_inner_barrier_and_winning_steal() {
    // Three boosts and one break leave five credits. Breaking both
    // outer rows is affordable now but leaves the steal one short.
    steal_behind_thorns("corroder", 9, 4, 2);
}

#[test]
fn break_the_lethal_row_before_paying_for_the_winning_steal() {
    steal_behind_thorns("corroder", 10, 1, 0);
}

#[test]
fn protect_the_grip_when_a_single_paid_batch_covers_both_rows() {
    // Cleaver spends four on strength and one to break up to two.
    steal_behind_thorns("cleaver", 10, 4, 0);
}

#[test]
fn take_a_pure_tag_only_when_the_registered_corp_cannot_punish_it() {
    // Pharos has two stops and a tag. Cleaver pays four for strength,
    // then one credit per two rows. There is no spare click to untag.
    for (operation, takes_tag) in [("hedge_fund", true), ("scorched_earth", false)] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":1,
                "runner":{"credits":10, "hand":vec!["sure_gamble";3]},
                "corp":{"credits":8, "hand":[operation]},
                "rig":["cleaver"],
                "servers":[{"id":"remote1","root":["napd_contract"],
                    "ice":[{"id":"pharos","rezzed":true}]}]
            }),
            &[("pharos", 1), ("napd_contract", 1), ("hedge_fund", 8)],
        );
        *p.opponent.entry(id(operation).unwrap()).or_default() += 1;
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        attack(&mut p, "remote1");
        assert_eq!(p.game.runner.points, 2);
        assert!(p.game.winner.is_none());
        assert_eq!(p.game.runner.tags, if takes_tag { 1 } else { 0 });
        assert_eq!(p.game.runner.credits, if takes_tag { 1 } else { 0 });
    }
}

#[test]
fn take_net_damage_only_when_saving_the_break_funds_a_surviving_payout() {
    // Two damage cannot remove all three Sure Gambles. With one extra
    // credit both rows can be broken and the payout is still affordable.
    for (cash, remaining) in [(13, 3), (14, 5)] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":2,
                "runner":{"credits":cash,"hand":["sure_gamble","sure_gamble","sure_gamble","corroder","corroder"]},
                "corp":{"credits":0},
                "rig":["corroder"],
                "servers":[{"id":"remote1","root":["napd_contract"],
                    "ice":[{"id":"wall_of_thorns","rezzed":true}]}]
            }),
            &[
                ("wall_of_thorns", 1),
                ("napd_contract", 1),
                ("hedge_fund", 8),
            ],
        );
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        attack(&mut p, "remote1");
        assert_eq!(p.game.runner.points, 2);
        assert!(p.game.winner.is_none());
        assert_eq!(p.game.runner.hand.len(), remaining);
        assert_eq!(p.game.runner.credits, 5);
        assert_eq!(p.step().id, id("sure_gamble").ok());
        settle(&mut p);
        assert_eq!(p.game.runner.credits, 9);
    }
}

#[test]
fn an_empty_program_row_needs_no_second_directive_break() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":4, "runner":{"credits":4,"hand":["sure_gamble"]},
            "rig":["always_be_running"],
            "servers":[{"id":"remote1","root":["napd_contract"],
                "ice":[{"id":"rototurret","rezzed":true}]}]
        }),
        &[("rototurret", 1), ("napd_contract", 1), ("hedge_fund", 8)],
    );
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    p.game.runner.points = p.game.goal - 2;
    inspect(&mut p, Corp, |s| assert!(!s.defense_at("remote1", 0).1));
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
    assert_eq!(p.game.runner.clicks, 1);
}

#[test]
fn extend_a_native_or_directive_click_break_with_ordinary_funds() {
    for (ice, clicks, cash, directive) in [("eli_1_0", 2, 5, false), ("curtain_wall", 3, 6, true)] {
        let mut rig = vec!["e3_feedback_implants", "multithreader"];
        if directive {
            rig.push("always_be_running");
        }
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":clicks, "runner":{"credits":cash, "hand":["sure_gamble"]}, "rig":rig,
                "servers":[{"id":"remote1","root":["napd_contract"],
                    "ice":[{"id":ice,"rezzed":true}]}]
            }),
            &[(ice, 1), ("napd_contract", 1), ("hedge_fund", 8)],
        );
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        p.game.runner.points = p.game.goal - 2;
        inspect(&mut p, Runner, |s| {
            let site = s.server("remote1");
            let quote = |bank| {
                let entry = crate::runner::routes::Entry {
                    event: None,
                    cash: bank,
                    clicks: clicks - 1,
                    setup: Default::default(),
                    pending_install: false,
                };
                s.approach_cost("remote1", site.ice.iter(), bank, 1, 0, Some(entry))
                    .map(|a| (a.credits, a.clicks))
            };
            // Two program credits cannot pay the implants.
            assert_eq!(quote(cash - 1), Some((3, 0)), "{ice}");
            assert_eq!(quote(cash), Some((4, 0)), "{ice}");
        });
        assert_eq!(p.step().server.as_deref(), Some("remote1"));
        settle(&mut p);
        assert_eq!(p.game.winner, Some(Runner));
        assert_eq!(p.game.runner.credits, 0);
    }
}

#[test]
fn the_outer_directive_and_inner_bioroid_share_the_same_clicks() {
    for (outer, inner, clicks, left, points) in [
        ("enigma", "viktor_1_0", 4, 2, 0),
        ("ice_wall", "eli_1_0", 4, 3, 0),
        ("ice_wall", "eli_1_0", 5, 0, 2),
        // One click covers Ichi's trace. The other rows cannot stop
        // the breach, even though we cannot pay to break all three.
        ("ice_wall", "ichi_1_0", 4, 0, 2),
    ] {
        let mut p = access_position(json!({
            "runner":{"credits":0, "hand":[]},
            "rig":["always_be_running"],
            "servers":[{"id":"remote1","root":["project_atlas"],"ice":[
                {"id":inner,"rezzed":true},{"id":outer,"rezzed":true}]}]
        }));
        p.game.runner.clicks = clicks;
        attack(&mut p, "remote1");
        assert_eq!(p.game.runner.clicks, left, "{outer} with {clicks} clicks");
        assert_eq!(p.game.runner.points, points);
        assert!(p.game.winner.is_none());
    }
}

#[test]
fn save_the_directive_clicks_when_one_credit_still_funds_the_steal() {
    for (cash, remaining, clicks) in [(14, 9, 3), (4, 0, 1)] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":4, "runner":{"credits":cash,"hand":["sure_gamble"]},
                "rig":["always_be_running","corroder"],
                "servers":[{"id":"remote1","root":["napd_contract"],
                    "ice":[{"id":"ice_wall","rezzed":true}]}]
            }),
            &[("ice_wall", 1), ("napd_contract", 1), ("hedge_fund", 8)],
        );
        p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
        inspect(&mut p, Runner, |s| {
            let site = s.server("remote1");
            let plan = s
                .allocate_prepared(
                    site.ice.iter(),
                    1,
                    crate::runner::allocation::Bank::Launch(
                        site,
                        &RouteFunds::new(cash, 0, s.runner_accounts(site).program),
                    ),
                    3,
                    None,
                    crate::encounter::BreakGoal::Access,
                )
                .unwrap();
            assert_eq!(
                plan.layer(&site.ice[0]).flatten().unwrap().clicks,
                3 - clicks
            );
        });
        attack(&mut p, "remote1");
        assert_eq!(p.game.runner.points, 2);
        assert_eq!(p.game.runner.credits, remaining);
        assert_eq!(i64::from(p.game.runner.clicks), clicks);
    }
}

#[test]
fn a_click_rebate_earns_credits_only_after_the_breach() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":4, "runner":{"credits":2,"hand":["sure_gamble"]},
            "rig":["always_be_running","reboot_synaptic_remodulator"],
            "servers":[{"id":"remote1","root":["napd_contract"],
                "ice":[{"id":"ice_wall","rezzed":true}]}]
        }),
        &[("ice_wall", 1), ("napd_contract", 1), ("hedge_fund", 8)],
    );
    attack(&mut p, "remote1");
    assert_eq!(p.game.runner.points, 0);
    assert_eq!(p.game.runner.credits, 4);
    assert_eq!(p.game.runner.clicks, 1);
}

#[test]
fn buy_and_mark_the_one_guard_that_unlocks_a_winning_breach() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":2,
            "runner":{"credits":10, "hand":["femme_fatale"]},
            "servers":[
                {"id":"hq","ice":[{"id":"wraparound","rezzed":true}]},
                {"id":"remote1","root":["offworld_office"],
                    "ice":[{"id":"ice_wall","rezzed":true}]}
            ]
        }),
        &[
            ("ice_wall", 1),
            ("wraparound", 1),
            ("offworld_office", 1),
            ("hedge_fund", 8),
        ],
    );
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    p.game.runner.points = p.game.goal - 2;
    assert_eq!(p.step().id, id("femme_fatale").ok());
    settle(&mut p);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn designate_the_guarded_prize_even_when_another_server_has_more_matching_ice() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":2,
            "runner":{"credits":8, "hand":["cyber_cypher"]},
            "servers":[
                {"id":"hq","ice":[{"id":"enigma","rezzed":true},{"id":"enigma","rezzed":true}]},
                {"id":"remote1","root":["offworld_office"],
                    "ice":[{"id":"enigma","rezzed":true}]}
            ]
        }),
        &[("enigma", 3), ("offworld_office", 1), ("hedge_fund", 8)],
    );
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    p.game.runner.points = p.game.goal - 2;
    assert_eq!(p.step().id, id("cyber_cypher").ok());
    settle(&mut p);
    assert_eq!(p.observe().rig[0].marked_server.as_deref(), Some("remote1"));
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn a_paid_bypass_stays_on_the_marked_copy_after_a_steal() {
    let mut p = access_position(json!({
        "runner":{"credits":1,"hand":vec!["sure_gamble";5]},
        "rig":["femme_fatale"],
        "servers":[
            {"id":"remote1","root":["offworld_office"],"ice":[{"id":"wraparound","rezzed":true}]},
            {"id":"hq","ice":[{"id":"wraparound","rezzed":true}]}
        ]
    }));
    let tool = p.game.rig[0].uid;
    let site = p.game.server_mut("remote1").unwrap();
    site.root[0].faceup = true;
    let ice = site.ice[0].uid;
    p.game.runner_state.marked_ice.push((tool, Some(ice)));
    defense(&mut p, "hq", None);
    defense(&mut p, "remote1", Some(1.));
    inspect(&mut p, Runner, |seat| {
        assert_eq!(
            seat.return_crossing(seat.server("remote1"))
                .unwrap()
                .credits,
            1
        );
        assert!(seat.return_crossing(seat.server("hq")).is_none());
    });
    contest(&mut p, true);
    assert_eq!(p.game.runner.credits, 0);
    defense(&mut p, "remote1", Some(1.));
}

#[test]
fn the_last_steal_can_shuffle_the_rig_that_paid_for_the_approach() {
    for (rig, wins) in [
        (json!(["corroder"]), false),
        (json!(["corroder", "gordian_blade"]), true),
    ] {
        let mut p = access_position(json!({
            "runner":{"credits":1},
            "rig":rig,
            "servers":[{"id":"remote1","root":["degree_mill"],"ice":[{"id":"ice_wall","rezzed":true}]}]
        }));
        p.game.runner.points = p.game.goal - 3;
        p.game.server_mut("remote1").unwrap().root[0].faceup = true;
        inspect(&mut p, Runner, |x| {
            assert_eq!(x.visible_win(x.server("remote1")), wins);
        });
    }
}

#[test]
fn earlier_copies_in_the_heap_can_fund_the_last_steal() {
    for (print, copies) in [("exclusive_party", 3), ("reboot_exclusive_party", 2)] {
        for previous in [copies - 1, copies] {
            let mut p = super::historical_damage::listed_position(
                json!({
                    "clicks":2,
                    "runner":{"credits":1,"hand":[print],"discard":vec![print; previous]},
                    "servers":[{"id":"remote1","root":["napd_contract"]}]
                }),
                &[("napd_contract", 1), ("hedge_fund", 8)],
            );
            p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
            p.game.runner.points = p.game.goal - 2;
            let view = p.observe();
            let seat = Seat::new(&view, &p.memory, p.context());
            let offer = view.offers.iter().find(|a| a.kind == "play").unwrap();
            let quote = crate::runner::economy::Income::from_offer(&seat, offer).unwrap();
            let enough = previous == copies;
            assert_eq!(quote.credits - quote.cost, if enough { 3 } else { 2 });
            assert_eq!(quote.draw, 1);
            if enough {
                assert_eq!(p.step().id, id(print).ok());
                settle(&mut p);
                assert_eq!(p.game.runner.credits, 4);
                assert_eq!(p.step().server.as_deref(), Some("remote1"));
                settle(&mut p);
                assert_eq!(p.game.winner, Some(Runner));
            }
        }
    }
}

#[test]
fn a_known_advanced_asset_can_flatline_even_with_an_empty_corp_bank() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "corp":{"credits":0},
            "runner":{"hand":["sure_gamble"]},
            "servers":[{"id":"remote1","root":[{"id":"gene_splicer","rezzed":false,
                "counters":{"advancement":2}}]}]
        }),
        &[("gene_splicer", 1), ("project_atlas", 1), ("hedge_fund", 8)],
    );
    for seen in [false, true] {
        let root = &mut p.game.server_mut("remote1").unwrap().root[0];
        root.rezzed = seen;
        root.faceup = seen;
        let known = inspect(&mut p, Runner, |s| {
            s.known_access_damage(s.server("remote1"))
        });
        assert_eq!(known, if seen { 2 } else { 0 });
    }
    assert_ne!(p.step().server.as_deref(), Some("remote1"));
}

#[test]
fn a_choice_of_money_or_cards_preserves_low_reserves_and_refills_a_short_grip() {
    for (cash, draw) in [(4, 0), (15, 4)] {
        let mut p = super::historical_damage::listed_position(
            json!({"runner":{"credits":cash,"hand":["office_supplies","sure_gamble"]}}),
            &[("hedge_fund", 8)],
        );
        let fee = {
            let view = p.observe();
            let s = Seat::new(&view, &p.memory, p.context());
            let offer = s
                .view
                .offers
                .iter()
                .find(|a| a.kind == "play" && a.id == id("office_supplies").ok())
                .unwrap();
            let (credits, cards) = crate::rules(offer).unwrap().runner_gain_or_draw().unwrap();
            let fee = crate::cost(offer);
            let terms = s.choose_refill(credits, cards, Some(fee));
            assert_eq!((terms.credits, terms.draw), (4 - draw, draw));
            fee
        };
        p.choose(|a| a.kind == "play" && a.id == id("office_supplies").ok());
        settle(&mut p);
        assert_eq!(p.game.runner.hand.len() as i64, 1 + draw);
        assert_eq!(i64::from(p.game.runner.credits), cash - fee + (4 - draw));
    }
}

#[test]
fn draw_to_limit_spends_the_double_only_for_a_useful_refill() {
    for (held, stack, wanted) in [(1, 7, 5), (5, 7, 1), (1, 1, 1)] {
        let mut cards = vec!["game_day"];
        cards.resize(held, "sure_gamble");
        let mut p = super::historical_damage::listed_position(
            json!({"runner":{"hand":cards,"credits":3}}),
            &[("hedge_fund", 8)],
        );
        p.game.runner.deck.truncate(stack);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let a = v
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.id == id("game_day").ok())
            .unwrap();
        let terms = s.conditional_refill(crate::rules(a).unwrap(), a).unwrap();
        assert_eq!(terms.draw, wanted);
        if wanted == 1 {
            assert_ne!(p.pick().id, a.id);
        } else {
            assert_eq!(p.step().id, a.id);
            settle(&mut p);
            assert_eq!(p.game.runner.hand.len(), 5);
        }
    }
}

#[test]
fn scale_priority_draw_by_installed_resources_and_keep_the_separate_tag_income() {
    for funded in [true, false] {
        let rig = if funded {
            vec!["clan_vengeance", "salvaged_vanadis_armory", "corroder"]
        } else {
            vec!["corroder"]
        };
        let mut p = super::historical_damage::listed_position(
            json!({"runner":{"hand":["mars_for_martians"], "credits":4,
                  "tags":if funded {2} else {0}}, "rig":rig}),
            &[("hedge_fund", 8)],
        );
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let a = v
            .offers
            .iter()
            .find(|a| a.kind == "play" && a.id == id("mars_for_martians").ok())
            .unwrap();
        let terms = s.conditional_refill(crate::rules(a).unwrap(), a).unwrap();
        assert_eq!(
            (terms.draw, terms.credits),
            if funded { (2, 2) } else { (0, 0) }
        );
        assert_eq!(s.play(a) > 0, funded);
        if funded {
            p.choose(|b| b.id == a.id && b.kind == "play");
            settle(&mut p);
            assert_eq!(p.game.runner.hand.len(), 2);
            assert_eq!(p.game.runner.credits, 6);
        }
    }
}

#[test]
fn install_a_breaker_before_the_access_that_can_pay_for_its_first_break() {
    let mut p = access_position(json!({
        "runner":{"credits":12,"hand":vec!["audrey_v2";3]},
        "corp":{"deck":["offworld_office"]},
        "servers":[
            {"id":"rd","ice":[{"id":"palisade","rezzed":true}]},
            {"id":"remote1","root":[{"id":"regolith_mining_license","rezzed":true,"counters":{"credit":9}}]}
        ]
    }));
    p.opponent = List::from([
        (id("palisade").unwrap(), 3),
        (id("regolith_mining_license").unwrap(), 3),
        (id("hedge_fund").unwrap(), 8),
        (id("offworld_office").unwrap(), 1),
    ]);
    assert_eq!(p.step().id, id("audrey_v2").ok());
    settle(&mut p);
    assert!(inspect(&mut p, Runner, |s| s.defense_at("rd", 9).1));
    attack(&mut p, "remote1");
    assert_eq!(p.game.rig[0].virus, 1);
    attack(&mut p, "rd");
    assert_eq!(p.game.rig[0].virus, 0);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn replace_redundant_coverage_for_a_repeatable_central_attack_at_full_memory() {
    let mut p = access_position(json!({
        "runner":{"identity":"magdalene_keino_chemutai_cryptarchitect","credits":14,
            "hand":["revolver","deep_dive","deep_dive","pinhole_threading","pinhole_threading"]},
        "corp":{"hand":[],"deck":vec!["offworld_office";3]},
        "rig":["rising_tide",{"id":"propeller","counters":{"power":1}},
              "unity",{"id":"fermenter","counters":{"virus":3}},"r_d_interface"],
        "servers":[{"id":"rd","ice":vec![json!({"id":"bumi_1_0","rezzed":true});2]}]
    }));
    p.game.turn = 8;
    p.game.serial = 16;
    p.opponent = List::from([
        (id("bumi_1_0").unwrap(), 2),
        (id("hedge_fund").unwrap(), 8),
        (id("offworld_office").unwrap(), 3),
    ]);
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    assert_eq!(s.draw_to_install(), None);
    let revolver = id("revolver").unwrap();
    let install = v.offers.iter().find(|a| a.id == Some(revolver)).unwrap();
    assert!(s.attack_replacement(install).is_some());
    assert_eq!(p.step().id, Some(revolver));
    settle(&mut p);
    for name in ["unity", "fermenter", "revolver"] {
        assert!(p.game.rig.iter().any(|p| p.id == id(name).unwrap()));
    }
    attack(&mut p, "rd");
    assert_eq!(p.game.runner.points, 4);
}

#[test]
fn a_required_attack_still_prices_the_break_to_an_empty_remote() {
    for occupied in [false, true] {
        let mut p = super::historical_damage::listed_position(
            json!({
                "clicks":4, "runner":{"credits":2,"hand":vec!["sure_gamble";5]},
                "corp":{"credits":9,"hand":["the_cleaners","hedge_fund"],"deck":vec!["hedge_fund";10]},
                "rig":["always_be_running","find_the_truth","neutralize_all_threats","corroder"],
                "servers":[
                    {"id":"hq","ice":[{"id":"colossus","rezzed":true},{"id":"shadow","rezzed":true}]},
                    {"id":"rd","ice":[{"id":"fire_wall","rezzed":true},{"id":"shadow","rezzed":true}]},
                    {"id":"archives","ice":[{"id":"fire_wall","rezzed":true}]},
                    {"id":"remote1","ice":[{"id":"fire_wall","rezzed":true}]}
                ]
            }),
            &[
                ("fire_wall", 3),
                ("shadow", 2),
                ("colossus", 1),
                ("the_cleaners", 1),
                ("hedge_fund", 19),
            ],
        );
        p.game.runner.points = p.game.goal - 3;
        p.game.turn = 11;
        if occupied {
            let i = p
                .game
                .corp
                .hand
                .iter()
                .position(|c| c.id.name() == "the_cleaners")
                .unwrap();
            let mut prize = p.game.corp.hand.remove(i);
            prize.runner_seen = true;
            p.game.server_mut("remote1").unwrap().root.push(prize);
        }
        // Two spare clicks buy the same wall break either way.
        // With the room empty, HQ offers two fresh accesses and
        // the same first-success look at R&D.
        let target = if occupied { "remote1" } else { "hq" };
        assert_eq!(p.step().server.as_deref(), Some(target));
        settle(&mut p);
        assert_eq!(p.game.winner, Some(Runner));
    }
}

#[test]
fn at_stack_exhaustion_trade_income_for_a_funded_route_without_losing_inner_coverage() {
    for (bank, release) in [(5, false), (25, true)] {
        let mut p = access_position(json!({
            "clicks":3, "runner":{"credits":bank,
                "hand":["battering_ram","diesel","diesel","diesel"]},
            "corp":{"hand":[],"deck":vec!["offworld_office";3]},
            "rig":["magnum_opus","gordian_blade","net_shield","akamatsu_mem_chip"],
            "servers":[{"id":"rd","ice":[{"id":"enigma","rezzed":true},{"id":"kakugo","rezzed":true}]}]
        }));
        p.game.runner.deck.clear();
        p.game.runner.points = p.game.goal - 2;
        p.opponent = List::from([
            (id("enigma").unwrap(), 1),
            (id("kakugo").unwrap(), 1),
            (id("offworld_office").unwrap(), 3),
        ]);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let ram = id("battering_ram").unwrap();
        let install = v.offers.iter().find(|a| a.id == Some(ram)).unwrap();
        let income = s.rig().find(|p| p.id == id("magnum_opus").ok()).unwrap();
        assert_eq!(
            s.attack_replacement(install)
                .is_some_and(|(_, uid)| uid == income.uid),
            release
        );
        if release {
            assert_eq!(p.step().id, Some(ram));
            settle(&mut p);
            assert!(
                p.game
                    .rig
                    .iter()
                    .any(|p| p.id == id("gordian_blade").unwrap())
            );
            assert_eq!(p.step().server.as_deref(), Some("rd"));
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
        }
    }
}

#[test]
fn a_new_fracter_can_make_the_installed_killer_affordable_too() {
    use crate::runner::allocation::Bank;
    let mut p = super::historical_damage::listed_position(
        json!({
            "clicks":2, "runner":{"credits":5,"hand":["propeller","sure_gamble"]},
            "rig":["euler","gauss","echelon"],
            "servers":[{"id":"remote1","root":["project_atlas"],
                "ice":[{"id":"ballista","rezzed":true},{"id":"pharos","rezzed":true}]}]
        }),
        &[
            ("ballista", 1),
            ("pharos", 1),
            ("project_atlas", 1),
            ("hedge_fund", 8),
        ],
    );
    p.game.runner.points = p.game.goal - 2;
    p.game.server_mut("remote1").unwrap().root[0].runner_seen = true;
    inspect(&mut p, Runner, |s| {
        let site = s.server("remote1");
        let (killer, decoder) = (
            s.rig().find(|q| q.id == id("echelon").ok()).unwrap(),
            s.rig().find(|q| q.id == id("euler").ok()).unwrap(),
        );
        let fresh = id("propeller").unwrap();
        let program = s.grip_install(fresh).program(site);
        assert!(
            s.companion_after_install(killer, &program, Some(decoder), site)
                .is_none()
        );
        let plan = s
            .allocate_prepared(
                site.ice.iter().rev(),
                1,
                Bank::Launch(
                    site,
                    &RouteFunds::new(4, 0, s.runner_accounts(site).program),
                ),
                0,
                Some(&program),
                crate::encounter::BreakGoal::Access,
            )
            .unwrap();
        assert_eq!(plan.layer(&site.ice[0]).flatten().unwrap().price.credits, 1);
        assert_eq!(plan.layer(&site.ice[1]).flatten().unwrap().price.credits, 3);
    });
    assert_eq!(p.step().id, id("propeller").ok());
    settle(&mut p);
    let run = p.step();
    assert_eq!(run.server.as_deref(), Some("remote1"), "{run:?}");
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn memory_reserved_for_viruses_is_available_to_sage_but_never_to_a_fracter() {
    let mut p = access_position(json!({
        "runner":{"hand":["datasucker","corroder","sage"]},
        "rig":["memstrips","magnum_opus","garrote"]
    }));
    let virus = id("datasucker").unwrap();
    let fracter = id("corroder").unwrap();
    let sage = id("sage").unwrap();
    assert_eq!(trace7_rules::runner::memory(&p.game), 4);
    assert_eq!(trace7_rules::runner::unused_memory(&p.game), 3);
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            let provider = s.rig().find(|p| p.id == id("memstrips").ok()).unwrap();
            let opus = s.rig().find(|p| p.id == id("magnum_opus").ok()).unwrap();
            let room = s.projected_memory();
            assert_eq!((room.free(), room.unused()), (0, 3));
            assert_eq!(s.grip_install(virus).space(), 0);
            assert_eq!(s.grip_install(fracter).space(), -1);
            assert_eq!(s.grip_install(virus).retiring(Some(provider)).space(), -1);
            assert_eq!(s.grip_install(fracter).retiring(Some(opus)).space(), 1);
            assert!(s.programs_fit(3, [virus, virus, virus]));
            assert!(!s.programs_fit(4, [virus, virus, virus, virus]));
            let proposed = s.grip_install(sage).retiring(Some(opus));
            assert_eq!(proposed.space(), 0);
            assert_eq!(proposed.program(s.server("rd")).strength, Some(3));
        });
    }
    p.choose(|a| a.kind == "play" && a.id == Some(virus));
    assert_eq!(trace7_rules::runner::memory(&p.game), 4);
    assert_eq!(trace7_rules::runner::unused_memory(&p.game), 2);
}

#[test]
fn memory_grip_capacity_distinguishes_the_source_and_the_actual_host_chain() {
    let mut p = access_position(json!({
        "runner":{"hand":["corroder","sure_gamble","sure_gamble"],"discard":["corroder"]},
        "rig":["ekomind","magnum_opus"]
    }));
    let fracter = id("corroder").unwrap();
    assert_eq!(trace7_rules::runner::max_memory(&p.game), 3);
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            assert_eq!(s.projected_memory().free(), 1);
            assert_eq!(s.grip_install(fracter).space(), -1);
            assert_eq!(
                s.heap_install(&s.view.runner.discard[0]).unwrap().space(),
                0
            );
            let console = s.rig().find(|p| p.id == id("ekomind").ok()).unwrap();
            assert_eq!(s.grip_install(fracter).retiring(Some(console)).space(), 1);
        });
    }
    let mut p = access_position(json!({"rig":["leprechaun","reboot_negative_space","garrote"]}));
    p.game.rig[1].host = Some(p.game.rig[0].uid);
    p.game.rig[2].host = Some(p.game.rig[0].uid);
    // The hosted grant covers the daemon's own MU with a utility slot.
    assert_eq!(trace7_rules::runner::memory(&p.game), 0);
    assert_eq!(trace7_rules::runner::unused_memory(&p.game), 5);
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            assert_eq!(s.projected_memory().unused(), 5);
            let host = s.rig().find(|p| p.id == id("leprechaun").ok()).unwrap();
            assert_eq!(s.new_install(fracter).retiring(Some(host)).space(), 3);
            let opus = s.new_install(id("magnum_opus").unwrap());
            assert_eq!(opus.space(), 3);
            assert_eq!(opus.retiring(Some(host)).space(), 2);
        });
    }
}

#[test]
fn memory_lost_with_a_link_provider_reprices_installed_and_arriving_cloud_programs() {
    let mut p = access_position(json!({"rig":["the_toolbox","creeper"]}));
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            let source = s.rig().find(|p| p.id == id("the_toolbox").ok()).unwrap();
            let cloud = s.new_install(id("creeper").unwrap());
            assert_eq!(s.projected_memory().unused(), 6);
            assert_eq!(cloud.space(), 6);
            assert_eq!(cloud.retiring(Some(source)).space(), 2);
        });
    }
}

#[test]
fn memory_counts_installed_power_but_the_next_copy_enters_unloaded() {
    let mut p = access_position(json!({"rig":["puffer","deep_red"]}));
    p.game.rig[0].power = 2;
    assert_eq!(trace7_rules::runner::memory(&p.game), 3);
    for side in [Runner, Corp] {
        inspect(&mut p, side, |s| {
            let source = s.rig().find(|p| p.id == id("puffer").ok()).unwrap();
            let fresh = s.new_install(id("puffer").unwrap());
            assert_eq!(s.projected_memory().unused(), 4);
            assert_eq!(fresh.space(), 0);
            assert_eq!(fresh.retiring(Some(source)).space(), 3);
            assert_eq!(s.new_install(id("knight").unwrap()).space(), 1);
        });
    }
}
