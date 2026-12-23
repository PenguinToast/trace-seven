use super::*;

fn first() -> Value {
    json!({"attempt":1,"edition":EDITION,"signature":"docklands_pass","security":1,"job":"warehouse"})
}

#[test]
fn first_raid_owns_the_deal_and_limits_the_players_pinned_opener() {
    let mut p = first();
    let start = entry(&p, None, "private").unwrap();
    assert_eq!(start.loadout.runner, Runner::Criminal);
    assert_eq!(start.loadout.kit_count, Some(1));
    let mut opener = start.loadout.preset(Job::Warehouse).unwrap();
    p["sideboard"] = json!(opener);
    assert_eq!(
        entry(&p, None, "private").unwrap().loadout.sideboard,
        Some(opener)
    );
    opener[2] = opener[0];
    p["sideboard"] = json!(opener);
    assert_eq!(entry(&p, None, "private").unwrap_err(), SIDEBOARD);

    for (key, value) in [
        ("security", json!(5)),
        ("lead", json!("swift")),
        ("runner", json!("loup")),
        ("signature", json!("chisel")),
        ("corp", json!("hb")),
        ("division", json!("au")),
        ("lender", json!("courier")),
        ("kitCount", json!(4)),
        ("guests", json!([])),
        ("gear", json!(null)),
        ("suppliers", json!(["fence"])),
        ("job", json!("hq")),
    ] {
        let mut request = first();
        request[key] = value;
        assert!(entry(&request, None, "seed").is_err(), "accepted {key}");
    }
}

#[test]
fn mastery_is_faction_bound_and_counts_different_corps() {
    let mut c = json!({"edition":3,"attempts":7,"unlocked":SIGNATURES, "clears":{},"perfect":[],
        "records":{"criminal/hb":4,"criminal/jinteki":1,"loup/hb":2,"loup/nbn":3,
            "tao/hb":1,"tao/nbn":2, "shaper/hb":4,"shaper/nbn":2}});
    let saved = Collection::checked(&c).unwrap();
    assert_eq!(saved.stock(), 12);
    assert!(saved.signature(Runner::Sable, "pan_weave"));
    assert!(!saved.signature(Runner::Shaper, "pan_weave"));
    assert!(saved.signature(Runner::Lat, "sipa"));
    assert_eq!(
        saved.mastered,
        [Runner::Criminal, Runner::Loup, Runner::Shaper, Runner::Tao]
    );
    c["records"]
        .as_object_mut()
        .unwrap()
        .remove("criminal/jinteki");
    let saved = Collection::checked(&c).unwrap();
    assert_eq!(saved.stock(), 11);
    assert!(!saved.signature(Runner::Criminal, "pan_weave"));
}

#[test]
fn zero_favor_is_earned_but_only_an_outpost_lends_on_another_route() {
    let mut c = json!({"edition":3,"attempts":3,"unlocked":["docklands_pass","jeitinho"],"clears":{},"perfect":[],
        "crews":{"courier":["criminal"]},"favors":{"courier":0,"journalist":0}});
    let saved = Collection::checked(&c).unwrap();
    let suppliers = saved.suppliers();
    assert_eq!(suppliers, [Contact::Courier, Contact::Journalist]);
    assert_eq!(
        saved
            .lender(Some(Contact::Courier), None, &suppliers)
            .unwrap(),
        Some(Contact::Courier)
    );
    let ask = json!("courier");
    assert_eq!(
        saved.lender(None, Some(&ask), &suppliers).unwrap_err(),
        LOAN
    );
    c["crews"]["courier"] = json!(["criminal", "loup"]);
    let saved = Collection::checked(&c).unwrap();
    assert_eq!(
        saved.lender(None, Some(&ask), &suppliers).unwrap(),
        Some(Contact::Courier)
    );
    c["crews"]["courier"] = json!(["criminal", "criminal"]);
    assert!(Collection::checked(&c).is_err());
}

#[test]
fn collection_controls_opposition_route_and_frozen_legacy_unlocks() {
    for id in Runner::ALL {
        assert_eq!(json!(id), name(id));
    }
    let mut p = first();
    p["attempt"] = json!(6);
    p["collection"] = json!({"edition":3,"attempts":5,"unlocked":["docklands_pass","jeitinho"],
        "clears":{},"perfect":[],"citySeed":42,"legacy":{"crew":["anarch"],"stock":4},
        "opposition":{"hb":0,"jinteki":0,"nbn":0,"weyland":0}});
    p["runner"] = json!("anarch");
    let chosen = [
        "warehouse",
        "relay",
        "evidence",
        "lab",
        "vault",
        "exchange",
        "skyhook",
        "sluice",
        "switchyard",
    ]
    .into_iter()
    .find_map(|job| {
        p["job"] = json!(job);
        entry(&p, Some(Faction::Weyland), "secret").ok()
    })
    .expect("a legal entrance");
    assert_eq!(chosen.loadout.kit_count, Some(4));
    assert_eq!(chosen.loadout.runner, Runner::Anarch);
    assert_ne!(chosen.opponent.corp, Faction::Weyland);
    assert_ne!(json!(chosen.opponent.division), json!(chosen.opponent.corp));
    p["attempt"] = json!(7);
    assert_eq!(entry(&p, None, "secret").unwrap_err(), COLLECTION);
}

#[test]
fn a_pre_draft_edition_cannot_open_a_new_trial() {
    let mut request = first();
    request["attempt"] = json!(5);
    request["job"] = json!("evidence");
    request["edition"] = json!(22);
    assert_eq!(
        entry(&request, None, "secret").unwrap_err(),
        "Reload Trace Seven to use the updated heist decks."
    );
    // The edition is the gate, not a locked kit or an unreachable job.
    request["edition"] = json!(EDITION);
    let mut current = entry(&request, None, "secret").unwrap();
    current.offer_trial("no trial");
    assert!(current.route.current().unwrap().trial.is_some());
}

#[test]
fn debrief_accepts_three_raid_credits_and_a_mastery_clear_but_no_trial_as_a_starter() {
    // Browser-owned collection after the three successful raids and HQ at
    // security 2. A first win over one Corp does not itself unlock mastery.
    for runner in Runner::ALL {
        let id = name(runner);
        let faction = ["criminal", "anarch", "shaper"][runner.faction()];
        let personal = roster::mastery(id).unwrap();
        for signature in SIGNATURES.into_iter().chain([personal]) {
            let mut after = json!({
                "edition":3,"attempts":10,"unlocked":SIGNATURES,"perfect":[],
                "clears":{(signature):2},"records":{(format!("{id}/jinteki")):2},
                "opposition":{"jinteki":2},"raids":{(faction):3}
            });
            let collection = Collection::checked(&after).unwrap();
            assert_eq!(collection.stock(), 8);
            assert!(!collection.signature(runner, personal));
            assert!(SIGNATURES.iter().all(|s| collection.signature(runner, s)));
            after["unlocked"]
                .as_array_mut()
                .unwrap()
                .push(json!(personal));
            assert_eq!(
                Collection::checked(&after).err().as_deref(),
                Some(COLLECTION)
            );
        }
    }
}

mod progression;
