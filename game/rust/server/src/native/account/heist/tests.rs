use super::*;

fn first() -> Value {
    json!({"attempt":1,"edition":EDITION,"signature":"docklands_pass","security":1,"job":"warehouse"})
}

#[test]
fn first_raid_owns_the_deal_and_limits_the_players_pinned_opener() {
    let mut p = first();
    let start = entry(&p, None, "private").unwrap();
    assert_eq!(start.loadout.runner, Runner::Criminal);
    assert_eq!(start.loadout.kit_count, 1);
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
    assert_eq!(chosen.loadout.kit_count, 4);
    assert_eq!(chosen.loadout.runner, Runner::Anarch);
    assert_ne!(chosen.opponent.corp, Faction::Weyland);
    assert_ne!(json!(chosen.opponent.division), json!(chosen.opponent.corp));
    p["attempt"] = json!(7);
    assert_eq!(entry(&p, None, "secret").unwrap_err(), COLLECTION);
}
