use super::*;

#[test]
fn inaccessible_payment_accounts_keep_their_original_copy_position() {
    let mut b = board(Runner);
    let first = install(&mut b, "cezve", "");
    let spare = install(&mut b, "daily_casts", "");
    let second = install(&mut b, "cezve", "");
    edit(&mut b, first).credits = 0;
    for side in [Corp, Runner] {
        let view = frame(&b, side);
        let rig = view["rig"].as_array().unwrap();
        assert_eq!(rig.len(), 3);
        for (face, uid) in rig.iter().zip([first, spare, second]) {
            assert_eq!(face["uid"], b.game.uid(uid));
        }
        assert_eq!(rig[0]["id"], "cezve");
        assert_eq!(rig[2]["id"], "cezve");
        assert_ne!(rig[0]["counters"]["credit"], rig[2]["counters"]["credit"]);
    }
}

#[test]
fn each_hush_discloses_its_host_position_but_only_one_ice_title() {
    let mut b = board(Runner);
    let hidden = install(&mut b, "palisade", "hq");
    let public = live(&mut b, "whitespace", "rd");
    for host in [hidden, public] {
        let hush = attach(&mut b, host, "hush");
        let card = face(&b, Runner, host);
        assert_eq!(card["hosted"][0]["uid"], b.game.uid(hush));
        assert_eq!(card["hosted"][0]["id"], "hush");
        assert_eq!(
            card["id"].as_str(),
            (host == public).then_some("whitespace")
        );
    }
}

#[test]
fn an_ordered_choice_opens_only_the_selected_physical_copy_and_hides_unfinished_progress() {
    let mut b = board(Corp);
    for name in [
        "tithe",
        "offworld_office",
        "tithe",
        "hedge_fund",
        "whitespace",
    ] {
        top(&mut b, name);
    }
    let ids = ids(&b.game.corp.deck[..5]);
    play(&mut b, "cultivate");
    let order = |b: &Board| {
        // Only the explicit deck positions convey the viewed order.
        // The underlying deck-search menu is alphabetized.
        let mut rows = b.offers();
        rows.sort_by_key(|r| r["deckPosition"].as_u64().unwrap());
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row["deckPosition"], i + 1);
        }
        rows.into_iter()
            .map(|r| r["card"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let handles = |b: &Board, from: usize| {
        ids[from..]
            .iter()
            .map(|&u| b.game.uid(u))
            .collect::<Vec<_>>()
    };
    assert_eq!(order(&b), handles(&b, 0));
    select(&mut b, ids[0]);
    select(&mut b, ids[1]);
    let mut b = b.reopen();
    assert_eq!(order(&b), handles(&b, 2));
    select(&mut b, ids[4]);
    assert_eq!(
        frame(&b, Corp)["pickProgress"]["orderedPrints"],
        json!(["tithe"])
    );
    assert!(frame(&b, Runner).get("pickProgress").is_none());
    select(&mut b, ids[3]);
    if b.game.actions() == [Action::Select(ids[2])] {
        select(&mut b, ids[2]);
    }
    assert_eq!(
        b.game.corp.deck[..3]
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [ids[4], ids[3], ids[2]]
    );
    top(&mut b, "offworld_office");
    play(&mut b, "fast_track");
    let search = b.offers();
    assert!(search.iter().any(|a| a["card"].is_string()));
    assert!(search.iter().all(|a| a.get("deckPosition").is_none()));
}

#[test]
fn access_replacement_reorders_duplicate_rd_prints_without_revealing_their_handles() {
    let mut b = board(Runner);
    let source = install(&mut b, "cataloguer", "");
    for name in ["tithe", "offworld_office", "tithe"] {
        top(&mut b, name);
    }
    let mut top = b.game.corp.deck[..4].to_vec();
    act(&mut b, Runner);
    b.run("rd");
    roots::through(&mut b, |b| b.offers().iter().any(|a| a["answer"] == true));
    assert_eq!(frame(&b, Runner)["focus"]["uid"], b.game.uid(source));
    boolean(&mut b, true);
    top.reverse();
    for count in 0..3 {
        let v = frame(&b, Runner);
        let current = &v["pickProgress"];
        let chosen = top[..count].iter().map(|p| p.id.name()).collect::<Vec<_>>();
        assert_eq!(current["orderedPrints"], json!(chosen), "{current}");
        assert_eq!(current["picked"], json!([]));
        let options = b.offers();
        assert!(!options.is_empty());
        assert!(
            options.iter().all(|a| a.get("card").is_none()
                && a["id"].is_string()
                && a["deckPosition"].is_number()),
            "{options:?}"
        );
        b.choose(|a| a["deckPosition"] == 4 - count);
    }
    assert_eq!(ids(&b.game.corp.deck[..4]), ids(&top));
}

#[test]
fn stopping_storage_after_one_keeps_the_other_in_grip_and_charges_only_at_installation() {
    let mut b = board(Runner);
    let console = install(&mut b, "madani", "");
    let unity = hand(&mut b, "unity");
    let cleaver = hand(&mut b, "cleaver");
    let credits = b.game.runner.credits;
    act(&mut b, Runner);
    ability(&mut b, console, 0);
    select(&mut b, unity);
    let v = frame(&b, Runner);
    assert!(
        v["pickProgress"].to_string().contains(&b.game.uid(unity)),
        "{}",
        v["pickProgress"]
    );
    assert_eq!(offers(&b, cleaver).len(), 1);
    b.choose(|a| a["mode"] == "decline");
    assert_eq!(b.game.runner.credits, credits);
    assert_eq!(piece(&b, unity).host, Some(console));
    assert!(!installed(&b, unity));
    b.choose(|a| a["abilityMode"] == "install");
    assert!(installed(&b, unity));
    assert!(has(&b.game.runner.hand, cleaver));
    assert_eq!(b.game.runner.credits, credits - 3);
}

#[test]
fn a_private_target_never_replaces_the_acting_identity_or_appears_to_the_opponent() {
    let mut b = board(Corp);
    let source = identity(&mut b, "nuvem_sa_law_of_the_land");
    let target = top(&mut b, "whitespace");
    play(&mut b, "hedge_fund");
    let private = frame(&b, Corp);
    let other = frame(&b, Runner);
    assert_eq!(
        private["focus"]["uid"],
        b.game.uid(target),
        "{}",
        private["focus"]
    );
    assert_eq!(private["corp"]["identity"]["uid"], b.game.uid(source));
    assert_eq!(private["reaction"]["source"], "nuvem_sa_law_of_the_land");
    assert!(!other.to_string().contains(&b.game.uid(target)));
    assert_eq!(other["reaction"]["source"], "nuvem_sa_law_of_the_land");
    assert!(other.get("promptMessage").is_none());
}
