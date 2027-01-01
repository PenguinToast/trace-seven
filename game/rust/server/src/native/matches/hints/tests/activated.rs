//! Real seat menus and their blocked peers share activation requirements.
use super::*;
use Side::{Corp, Runner};

fn quotes(g: &Game, viewer: Side, slot: &str) -> (Vec<Value>, Vec<Value>) {
    let menu = if viewer == g.side {
        g.actions()
    } else {
        vec![]
    };
    let v = view::view(g, viewer, &menu);
    let blocked = explain(&v, g).unwrap_or_default();
    (
        rows(&v["actions"])
            .iter()
            .filter(|a| a["card"] == slot)
            .cloned()
            .collect(),
        rows(&blocked[slot]).to_vec(),
    )
}

fn hold(g: &mut Game, name: &str) {
    let mut card = if name == "hedge_fund" {
        g.corp.deck.pop()
    } else {
        g.runner.deck.pop()
    }
    .unwrap();
    card.id = id(name).unwrap();
    card.host = Some(g.rig.last().unwrap().uid);
    card.faceup = true;
    g.hosted.push(card);
}

#[test]
fn a_copied_click_shortfall_belongs_to_the_current_and_only_the_corp_sees_it() {
    let mut g = runner();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 8;
    // Leave a real copy decision. A single target can resolve automatically.
    for name in ["government_contracts", "hostile_takeover"] {
        let mut agenda = g.corp.deck.pop().unwrap();
        agenda.id = id(name).unwrap();
        agenda.faceup = true;
        g.runner.scored.push(agenda);
    }
    let stolen = g.handle(&g.runner.scored[0]);
    let target = g.runner.scored[0].uid;
    in_hand(&mut g, 0, "media_blitz");
    let uid = g.corp.hand[0].uid;
    g.apply(Action::Play { uid, cost: 2 }).unwrap();
    g.apply(Action::Select(target)).unwrap();
    for _ in 0..2 {
        if g.phase == Phase::Action {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.phase, Phase::Action);
    let slot = g.handle(g.copied_agenda().unwrap());
    let (offered, blocked) = quotes(&g, Corp, &slot);
    assert_eq!(offered.len(), 1);
    assert!(blocked.is_empty());
    g.corp.clicks = 1;
    let (legal, blocked) = quotes(&g, Corp, &slot);
    assert!(legal.is_empty());
    assert_eq!(blocked.len(), 1);
    assert_eq!(blocked[0]["reason"], short(clicks(2), clicks(1)));
    assert_eq!(blocked[0]["terms"], offered[0]["terms"]);
    assert!(quotes(&g, Runner, &slot).1.is_empty());
    assert!(quotes(&g, Corp, &stolen).1.is_empty());
}

#[test]
fn a_blocked_tag_mode_has_the_same_terms_after_a_tag_and_is_private() {
    let mut g = runner();
    g.phase = Phase::Response;
    let slot = install(&mut g, "no_free_lunch", 0);
    let (offered, blocked) = quotes(&g, Runner, &slot);
    assert_eq!(
        offered
            .iter()
            .map(|a| &a["abilityMode"])
            .collect::<Vec<_>>(),
        ["gain"]
    );
    let [remove] = blocked.as_slice() else {
        panic!("{blocked:?}")
    };
    assert_eq!(remove["reason"], msg("The Runner must be tagged."));
    assert_eq!(remove["terms"]["effect"], amount("Remove {0} tag", 1));
    assert!(quotes(&g, Corp, &slot).1.is_empty());
    g.runner.tags = 1;
    let (offered, blocked) = quotes(&g, Runner, &slot);
    assert_eq!(
        offered
            .iter()
            .map(|a| &a["abilityMode"])
            .collect::<Vec<_>>(),
        ["gain", "remove-tag"]
    );
    assert_eq!(offered[1]["terms"], remove["terms"]);
    assert!(blocked.is_empty());
}

#[test]
fn either_side_needs_both_held_cards_and_their_own_click() {
    let mut g = runner();
    let slot = install(&mut g, "detente", 0);
    hold(&mut g, "hedge_fund");
    g.corp.clicks = 3;
    for player in [Corp, Runner] {
        g.side = player;
        g.active = player;
        let (offered, blocked) = quotes(&g, player, &slot);
        assert!(offered.is_empty());
        let [reason] = blocked.as_slice() else {
            panic!("{player:?} {blocked:?}")
        };
        assert_eq!(reason["reason"], amount("Requires {0} hosted cards.", 2));
    }
    hold(&mut g, "hedge_fund");
    g.corp.clicks = 0;
    let (offered, blocked) = quotes(&g, Runner, &slot);
    assert_eq!(offered.len(), 1);
    assert!(blocked.is_empty());
    g.side = Corp;
    g.active = Corp;
    let (offered, blocked) = quotes(&g, Corp, &slot);
    assert!(offered.is_empty());
    assert_eq!(blocked[0]["reason"], short(clicks(1), clicks(0)));
    g.side = Runner;
    g.phase = Phase::Response;
    let (_, blocked) = quotes(&g, Runner, &slot);
    assert_eq!(blocked[0]["reason"], msg("Only as an action on your turn."));
}

#[test]
fn a_flip_on_the_other_identity_face_is_absent_even_when_closed() {
    let mut g = runner();
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    g.corp.identity.id = id("earth_station_sea_headquarters").unwrap();
    let slot = g.handle(&g.corp.identity);
    assert_eq!(quotes(&g, Corp, &slot).0.len(), 1);
    g.corp.identity.face = 1;
    assert_eq!(quotes(&g, Corp, &slot), (vec![], vec![]));
    g.side = Runner;
    assert!(quotes(&g, Corp, &slot).1.is_empty());
}

#[test]
fn a_spent_host_does_not_quote_an_inactive_install_target() {
    let mut g = runner();
    g.runner.credits = 12;
    g.phase = Phase::Response;
    let slot = install(&mut g, "madani", 0);
    hold(&mut g, "cleaver");
    let (offered, _) = quotes(&g, Runner, &slot);
    let enabled = offered
        .iter()
        .find(|a| a["abilityMode"] == "install")
        .unwrap();
    let effect = &enabled["terms"]["effect"];
    assert_eq!(effect["key"], "Install {0}");
    assert_eq!(
        effect["args"]["0"],
        view::printed_title(id("cleaver").unwrap())
    );
    g.rig.last_mut().unwrap().used = Some(g.serial);
    let (_, blocked) = quotes(&g, Runner, &slot);
    let disabled = blocked
        .iter()
        .find(|a| a["terms"]["cue"] == "install")
        .unwrap();
    assert_eq!(disabled["terms"]["effect"], msg("Install a hosted card"));
    assert_eq!(disabled["reason"], msg("Already used this turn."));
    assert!(quotes(&g, Corp, &slot).1.is_empty());
}

#[test]
fn payout_keeps_the_current_balance_in_live_and_blocked_quotes() {
    let mut g = runner();
    let slot = install(&mut g, "telework_contract", 1);
    let (offered, _) = quotes(&g, Runner, &slot);
    let [quote] = offered.as_slice() else {
        panic!("{offered:?}")
    };
    g.rig.last_mut().unwrap().used = Some(g.serial);
    let (_, blocked) = quotes(&g, Runner, &slot);
    assert_eq!(blocked[0]["terms"], quote["terms"]);
    assert_eq!(quote["terms"]["effect"], amount("Take {0}₡", 1));
    g.rig.last_mut().unwrap().used = None;
    g.rig.last_mut().unwrap().credits = 3;
    let (printed, _) = quotes(&g, Runner, &slot);
    assert_eq!(printed[0]["terms"]["effect"], amount("Take {0}₡", 3));
}

#[test]
fn empty_power_prevents_the_breach_ability_without_changing_its_terms() {
    let mut g = runner();
    g.this_turn.successful.push("rd".into());
    let slot = install(&mut g, "cataloguer", 0);
    g.rig.last_mut().unwrap().power = 0;
    let (offered, blocked) = quotes(&g, Runner, &slot);
    assert!(offered.is_empty());
    assert_eq!(
        blocked[0]["reason"]["args"]["0"],
        json!({"key":"{n} power counter","args":{"n":1}})
    );
    g.rig.last_mut().unwrap().power = 1;
    let (offered, _) = quotes(&g, Runner, &slot);
    assert_eq!(offered[0]["terms"], blocked[0]["terms"]);
}

#[test]
fn the_action_and_double_click_are_separate_unless_the_first_surcharge_is_waived() {
    let mut g = runner();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 1;
    g.corp.credits = 12;
    g.corp.hand[0].id = id("corporate_hospitality").unwrap();
    let slot = g.handle(&g.corp.hand[0]);
    let (offered, blocked) = quotes(&g, Corp, &slot);
    assert!(offered.is_empty());
    assert_eq!(blocked[0]["reason"], short(clicks(2), clicks(1)));
    let mut asset = g.corp.deck.pop().unwrap();
    asset.id = id("synchrocyclotron").unwrap();
    asset.rezzed = true;
    asset.faceup = true;
    let mut remote = g.servers[0].clone();
    remote.id = "remote1".into();
    remote.root.push(asset);
    g.servers.push(remote);
    let (offered, blocked) = quotes(&g, Corp, &slot);
    assert!(blocked.is_empty() && !offered.is_empty());
}

#[test]
fn the_best_legal_host_discount_and_trojan_targets_control_hand_requirements() {
    let mut g = runner();
    install(&mut g, "hackerspace", 0);
    g.runner.clicks = 1;
    g.runner.credits = 2;
    g.runner.hand[0].id = id("the_artist").unwrap();
    g.runner.hand[1].id = id("botulus").unwrap();
    let artist = g.handle(&g.runner.hand[0]);
    let trojan = g.handle(&g.runner.hand[1]);
    let (offered, blocked) = quotes(&g, Runner, &artist);
    assert!(offered.is_empty());
    assert_eq!(blocked[0]["reason"], short(credits(3), credits(2)));
    assert_eq!(blocked[0]["terms"]["cost"], clicks(1));
    assert_eq!(
        blocked[0]["terms"]["detail"],
        msg("Choose where to install")
    );
    let (offered, blocked) = quotes(&g, Runner, &trojan);
    assert!(offered.is_empty());
    assert_eq!(blocked[0]["reason"], msg("No eligible ice"));
    let mut ice = g.corp.deck.pop().unwrap();
    ice.id = id("palisade").unwrap();
    g.servers
        .iter_mut()
        .find(|s| s.id == "hq")
        .unwrap()
        .ice
        .push(ice);
    let (offered, blocked) = quotes(&g, Runner, &trojan);
    assert!(blocked.is_empty());
    assert!(!rows(&offered[0]["iceHosts"]).is_empty());
    g.runner.credits += 1;
    let (offered, blocked) = quotes(&g, Runner, &artist);
    assert!(blocked.is_empty());
    assert_eq!(offered[0]["rigHosts"][0]["cost"], 3);
}
