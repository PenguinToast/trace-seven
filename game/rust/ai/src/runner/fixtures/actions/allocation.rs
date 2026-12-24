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
                (quote.credits, quote.grip, quote.weaken, quote.virus),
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
        assert_eq!(seat.route_price(&site.ice[0]), Some(5));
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
