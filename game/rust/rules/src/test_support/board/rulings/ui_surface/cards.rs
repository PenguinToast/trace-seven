use super::*;

#[test]
fn public_counters_and_faceup_agendas_do_not_grant_an_unrelated_hidden_requirement() {
    let mut b = board(Corp);
    let office = install(&mut b, "offworld_office", "new");
    edit(&mut b, office).advancement = 2;
    let owner = face(&b, Corp, office);
    assert_eq!(owner["advancement"], 4);
    assert_eq!(owner["facedown"], true);
    let hidden = face(&b, Runner, office);
    assert!(hidden.get("id").is_none() && hidden.get("advancement").is_none());
    assert_eq!(hidden["counters"]["advancement"], 2);
    let agenda = install(&mut b, "sacrifice_zone_expansion", "new");
    for seat in [Corp, Runner] {
        let public = face(&b, seat, agenda);
        assert_eq!(public["id"], "sacrifice_zone_expansion");
        assert_ne!(public["rezzed"], true);
        assert_ne!(public["facedown"], true);
    }
}

#[test]
fn a_breach_turns_only_the_unrevealed_archive_copy_face_up() {
    let mut b = board(Runner);
    let hidden = roots::archived(&mut b, "hedge_fund");
    let public = discard(&mut b, "hedge_fund");
    assert_eq!(face(&b, Corp, hidden)["facedown"], true);
    assert_eq!(face(&b, Corp, hidden)["id"], "hedge_fund");
    assert_eq!(face(&b, Runner, hidden), json!({"uid":b.game.uid(hidden)}));
    assert_eq!(face(&b, Runner, public)["id"], "hedge_fund");
    b.run("archives");
    resolve(&mut b, |_, _| None);
    for uid in [hidden, public] {
        let visible = face(&b, Corp, uid);
        assert_eq!(visible["id"], "hedge_fund");
        assert_ne!(visible["facedown"], true);
        assert_eq!(visible, face(&b, Runner, uid));
    }
}

#[test]
fn a_derezzed_copy_hides_its_strength_but_keeps_the_public_hosted_counters_and_previous_face() {
    let mut b = board(Runner);
    let ice = live(&mut b, "echo", "rd");
    edit(&mut b, ice).advancement = 4;
    let trojan = attach(&mut b, ice, "physarum_entangler");
    let revealed = face(&b, Runner, ice);
    assert_eq!(revealed["strength"], 0);
    assert_ne!(face(&b, Corp, ice)["facedown"], true);
    b.game.derez(ice).unwrap();
    assert_eq!(face(&b, Corp, ice)["facedown"], true);
    let hidden = face(&b, Runner, ice);
    assert!(hidden.get("id").is_none() && hidden.get("strength").is_none());
    assert_eq!(hidden["seenId"], "echo");
    for row in [hidden, revealed] {
        assert_eq!(row["counters"]["advancement"], 4);
        assert_eq!(row["counters"]["power"], 1);
        assert_eq!(row["hosted"][0]["uid"], b.game.uid(trojan));
    }
}

#[test]
fn matching_copies_keep_their_own_remote_slot_credits_and_rig_counters() {
    let mut b = board(Runner);
    let a = live(&mut b, "nico_campaign", "new");
    let hidden = install(&mut b, "nico_campaign", "new");
    let c = live(&mut b, "nico_campaign", "new");
    edit(&mut b, a).credits = 3;
    edit(&mut b, c).credits = 9;
    let first = place(&mut b, "daily_casts", "");
    let spare = place(&mut b, "telework_contract", "");
    let second = place(&mut b, "daily_casts", "");
    let copies = [1, 2].map(|n| {
        let uid = place(&mut b, "audrey_v2", "");
        edit(&mut b, uid).virus = n;
        uid
    });
    for seat in [Corp, Runner] {
        let v = frame(&b, seat);
        let rig = v["rig"].as_array().unwrap();
        let original = [first, spare, second].map(|u| b.game.uid(u));
        assert_eq!(
            rig[..3]
                .iter()
                .map(|r| r["uid"].as_str().unwrap())
                .collect::<Vec<_>>(),
            original
        );
        for (uid, balance) in [(a, 3), (c, 9)] {
            let card = face(&b, seat, uid);
            assert_eq!(card["id"], "nico_campaign");
            assert_eq!(card["counters"]["credit"], balance);
        }
        for (i, u) in copies.iter().enumerate() {
            assert_eq!(face(&b, seat, *u)["counters"]["virus"], i + 1);
        }
        assert_eq!(face(&b, seat, hidden)["id"].is_string(), seat == Corp);
    }
    let site = site(&b, c);
    let ice = install(&mut b, "palisade", &site);
    assert!(face(&b, Runner, ice).get("id").is_none());
}

#[test]
fn lesson_and_target_references_receive_only_disclosed_physical_copies() {
    let mut b = board(Corp);
    let back = install(&mut b, "whitespace", "new");
    let project = install(&mut b, "tomorrows_headline", "new");
    let others = [
        live(&mut b, "whitespace", "rd"),
        live(&mut b, "whitespace", "hq"),
    ];
    for uid in [back, project] {
        assert!(face(&b, Runner, uid).get("id").is_none());
        assert_eq!(face(&b, Corp, uid)["id"], piece(&b, uid).id.name());
    }
    assert_ne!(
        face(&b, Runner, others[0])["uid"],
        face(&b, Runner, others[1])["uid"]
    );
    b.game.rez(back, 0).unwrap();
    settle(&mut b);
    assert_eq!(face(&b, Runner, back)["id"], "whitespace");
    for name in ["complete_image", "bigger_picture"] {
        let uid = hand(&mut b, name);
        assert_eq!(face(&b, Corp, uid)["id"], name);
        assert!(!frame(&b, Runner)["corp"]["hand"].to_string().contains(name));
    }
}

#[test]
fn a_private_heap_target_does_not_disclose_a_facedown_archives_card() {
    let mut b = board(Runner);
    let a = discard(&mut b, "cleaver");
    let bcopy = discard(&mut b, "cleaver");
    let hidden = roots::archived(&mut b, "offworld_office");
    for uid in [a, bcopy] {
        assert_eq!(face(&b, Runner, uid)["id"], "cleaver");
    }
    assert_eq!(face(&b, Runner, hidden), json!({"uid":b.game.uid(hidden)}));
    let target = install(&mut b, "palisade", "hq");
    assert!(face(&b, Runner, target).get("id").is_none());
    edit(&mut b, target).faceup = true;
    assert_eq!(face(&b, Runner, target)["id"], "palisade");
}

#[test]
fn an_installed_fracter_is_visible_without_exposing_the_other_grip_or_deck() {
    let mut b = board(Runner);
    let a = hand(&mut b, "cleaver");
    let second = hand(&mut b, "cleaver");
    for uid in [a, second] {
        assert_eq!(face(&b, Runner, uid)["id"], "cleaver");
        assert!(
            !frame(&b, Corp)["runner"]["hand"]
                .to_string()
                .contains(&b.game.uid(uid))
        );
    }
    let card = b.game.runner.hand.remove(0);
    assert_eq!(card.uid, second);
    b.game.runner.deck.insert(0, card);
    assert!(
        !frame(&b, Runner)["runner"]["hand"]
            .to_string()
            .contains(&b.game.uid(second))
    );
    let mut card = b.game.runner.deck.remove(0);
    card.faceup = true;
    b.game.runner.discard.push(card);
    assert_eq!(face(&b, Runner, second)["id"], "cleaver");
    let gauss = place(&mut b, "gauss", "");
    assert_eq!(face(&b, Runner, gauss)["id"], "gauss");
}
