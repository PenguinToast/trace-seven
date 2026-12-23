use super::*;
use trace7_heist::opponent::Faction;

const OWNER: &str = "runner";

fn keys(v: &Value) -> Vec<&str> {
    let mut keys = v
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect::<Vec<_>>();
    keys.sort_unstable();
    keys
}

fn carried(stage: &Stage, warehouse: &Stage, expected: &[&str]) {
    let h = stage.attempt();
    let (deck, _, _) = h.loadout.prepare(&h.route).unwrap();
    assert_eq!(stage.m.private_deal(), warehouse.m.private_deal());
    assert_eq!(h.opponent.corp, warehouse.attempt().opponent.corp);
    assert_eq!(h.opponent.division, warehouse.attempt().opponent.division);
    assert_eq!(h.loadout.signature.name(), "docklands_pass");
    assert_eq!(
        h.loadout.loot.iter().map(|c| c.name()).collect::<Vec<_>>(),
        expected
    );
    for id in &h.loadout.loot {
        assert!(deck.cards[id] >= 2);
    }
    let brief = stage.brief();
    assert!(brief.get("heistReveal").is_none());
    assert!(
        !brief
            .to_string()
            .contains(warehouse.m.private_deal().unwrap())
    );
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn four_raids_reload_scouting_rewards_and_pinned_hands_with_no_forgery_or_private_plan() {
    testdb::isolated(check_route).await;
}

async fn check_route(mut db: Client) {
    let plan = with(intro(), json!({"rule":"subsidy"}));
    let sideboard = json!([
        "bravado",
        "tailgate",
        "tread_lightly",
        "tread_lightly",
        "vrcation",
        "vrcation"
    ]);
    for pilot in ["shaper", "anarch", "sable"] {
        reject(&mut db, OWNER, &plan, json!({"runner":pilot}), "Zahya").await;
    }
    let mut unversioned = plan.clone();
    unversioned.as_object_mut().unwrap().remove("edition");
    reject(
        &mut db,
        OWNER,
        &unversioned,
        json!({}),
        "Reload Trace Seven",
    )
    .await;
    for (patch, expected) in [
        (json!({"lead":"swift"}), "starting signature leads"),
        (json!({"sideboard":sideboard}), "six cards"),
        (json!({"corp":"hb"}), "Corp is drawn"),
        (json!({"division":"au"}), "Corp identity is drawn"),
        (json!({"kitCount":5}), "come from your collection"),
        (json!({"guests":["loup"]}), "come from your collection"),
        (
            json!({"signature":"swift"}),
            "signature from your collection",
        ),
        (
            json!({"sideboard":["tailgate","tailgate","tailgate","tread_lightly","vrcation","vrcation"]}),
            "six cards",
        ),
    ] {
        reject(&mut db, OWNER, &plan, patch, expected).await;
    }
    let id = start(&mut db, OWNER, plan.clone()).await.unwrap();
    let opened = Stage::read(&mut db, OWNER, &id).await;
    let h = opened.attempt();
    assert_eq!(json!(h.opponent.corp), json!(h.opponent.division));
    let actual = opened.game.trusted_game().corp.identity.id;
    let expected = match h.opponent.corp {
        Faction::Jinteki => "jinteki_restoring_humanity",
        Faction::Weyland => "weyland_consortium_built_to_last",
        Faction::Nbn => "nbn_reality_plus",
        Faction::Hb => "haas_bioroid_precision_design",
    };
    assert_eq!(actual.name(), expected);
    reject(
        &mut db,
        OWNER,
        &plan,
        json!({}),
        "Finish your current heist",
    )
    .await;
    reject(
        &mut db,
        OWNER,
        &json!({"previous":id}),
        json!({}),
        "cannot advance",
    )
    .await;
    let warehouse = Stage::clear(&mut db, OWNER, &id, false).await;
    carried(&warehouse, &warehouse, &[]);
    assert_eq!(warehouse.brief()["shared"], false);
    assert_eq!(keys(&warehouse.brief()["heist"]["scouts"]), ["hq"]);
    let first = warehouse.attempt().route.current().unwrap().loot.name();
    let request = json!({"previous":id,"job":"lab","reward":first});
    reject(&mut db, "other", &request, json!({}), "latest job").await;
    for (patch, expected) in [
        (json!({"reward":"conduit"}), "Choose a reward"),
        (json!({"focus":"conduit"}), "Refit"),
        (json!({"signature":first}), "signature stays fixed"),
        (json!({"gear":["unity","cleaver"]}), "before headquarters"),
        (json!({"runner":"anarch"}), "Identities"),
        (json!({"corp":"weyland"}), "Identities"),
        (json!({"division":"thule"}), "Corp identity is drawn"),
        (json!({"contact":"dockworker"}), "contact"),
        (
            json!({"sideboard":["tailgate","tread_lightly","tread_lightly","vrcation","vrcation","ghosttongue"]}),
            "six cards",
        ),
    ] {
        reject(&mut db, OWNER, &request, patch, expected).await;
    }
    for bad in [
        json!("conduit"),
        json!("bravado"),
        json!("missing"),
        json!(["swift"]),
        Value::Null,
    ] {
        reject(
            &mut db,
            OWNER,
            &request,
            json!({"lead":bad}),
            "kit recovered",
        )
        .await;
    }
    for job in ["warehouse", "relay", "exchange", "hq"] {
        reject(
            &mut db,
            OWNER,
            &request,
            json!({"job":job}),
            "reachable site",
        )
        .await;
    }
    reject(
        &mut db,
        OWNER,
        &json!({"previous":id,"reward":first}),
        json!({}),
        "reachable site",
    )
    .await;
    let second = start(
        &mut db,
        OWNER,
        with(request.clone(), json!({"sideboard":sideboard,"lead":first})),
    )
    .await
    .unwrap();
    reject(&mut db, OWNER, &request, json!({}), "latest job").await;
    let offered = Stage::read(&mut db, OWNER, &second).await;
    carried(&offered, &warehouse, &[first]);
    let lab = offered.brief();
    assert_eq!(lab["heist"]["intel"], warehouse.brief()["heist"]["intel"]);
    assert_eq!(keys(&lab["heist"]["dossier"]), ["plan"]);
    assert_eq!(lab["heist"]["scouts"], warehouse.brief()["heist"]["scouts"]);
    assert_eq!(lab["heist"]["lead"], first);
    assert_eq!(offered.pins(), [first, "bravado"]);
    let redrawn = Stage::step(&mut db, OWNER, &second, Action::Mulligan).await;
    assert_eq!(redrawn.pins(), offered.pins());
    let recovered = Stage::read(&mut db, OWNER, &second).await;
    assert_eq!(
        recovered.view()["runner"]["hand"],
        redrawn.view()["runner"]["hand"]
    );
    assert_eq!(recovered.view()["phase"], "action");
    assert!(!recovered.game.menu(Runner).contains(&Action::Mulligan));
    let lab = Stage::clear(&mut db, OWNER, &second, true).await;
    let next = lab.attempt().route.current().unwrap().loot.name();
    let base = json!({"previous":second,"reward":next});
    reject(&mut db, OWNER, &base, json!({}), "reachable site").await;
    for job in ["warehouse", "lab", "evidence", "hq"] {
        reject(&mut db, OWNER, &base, json!({"job":job}), "reachable site").await;
    }
    let into = with(base, json!({"job":"relay"}));
    let gear = json!(["dreamnet", "sang_kancil"]);
    reject(
        &mut db,
        OWNER,
        &into,
        json!({"gear":gear}),
        "before headquarters",
    )
    .await;
    let third = start(&mut db, OWNER, into).await.unwrap();
    let relay = Stage::read(&mut db, OWNER, &third).await;
    carried(&relay, &warehouse, &[first, next]);
    let h = &relay.brief()["heist"];
    assert_eq!(h["job"], "relay");
    assert_eq!(h["stage"], 3);
    assert!(h.get("gear").is_none());
    assert_eq!(h["sideboard"], sideboard);
    assert_eq!(h["lead"], first);
    assert_eq!(relay.pins(), [first, "bravado"]);
    assert_eq!(keys(&h["dossier"]), ["ice", "plan"]);
    let relay = Stage::clear(&mut db, OWNER, &third, false).await;
    let last = relay.attempt().route.current().unwrap().loot.name();
    let hq = json!({"previous":third,"reward":last});
    reject(
        &mut db,
        OWNER,
        &hq,
        json!({"job":"evidence","gear":gear}),
        "fixed destination",
    )
    .await;
    reject(&mut db, OWNER, &hq, json!({}), "two different").await;
    for bad in [
        json!(["unity"]),
        json!(["unity", "unity"]),
        json!(["orca", "echelon"]),
        json!(["echelon", "dreamnet"]),
        json!(["unity", "cacophony"]),
        json!(["unity", "num"]),
        json!(["unity", "swift"]),
        json!(["unity", "azimat"]),
        json!(["cacophony", "dreamnet"]),
    ] {
        reject(&mut db, OWNER, &hq, json!({"gear":bad}), "two different").await;
    }
    reject(
        &mut db,
        OWNER,
        &hq,
        json!({"gear":gear,"lead":"pichacao"}),
        "kit recovered",
    )
    .await;
    let fourth = start(&mut db, OWNER, with(hq, json!({"gear":gear,"lead":next})))
        .await
        .unwrap();
    let finale = Stage::read(&mut db, OWNER, &fourth).await;
    carried(&finale, &warehouse, &[first, next, last]);
    let h = &finale.brief()["heist"];
    assert_eq!(h["job"], "hq");
    assert_eq!(h["stage"], 4);
    assert_eq!(
        h["sites"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["result"].is_null())
            .map(|s| s["job"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["evidence", "exchange"]
    );
    assert_eq!(h["runner"], "criminal");
    assert_eq!(h["sideboard"], sideboard);
    assert_eq!(h["lead"], next);
    assert_eq!(finale.pins(), [next, "bravado"]);
    let v = finale.view();
    let rig = v["rig"].as_array().unwrap();
    assert_eq!(rig.len(), 2);
    assert_eq!(h["gear"], json!(["sang_kancil", "dreamnet"]));
    assert!(rig.iter().any(|c| c["id"] == "sang_kancil"));
    assert_eq!(keys(&h["dossier"]), ["ice", "plan"]);
    assert!(v["heist"].get("pushDeadline").is_none());
    let mut finale = Stage::concede(&mut db, OWNER, &fourth).await;
    let result = finale.brief();
    assert!(result["heistReveal"]["ice"].is_string());
    for k in ["ice", "plan"] {
        assert_eq!(result["heistReveal"][k], result["heist"]["dossier"][k]);
    }
    assert!(
        !result
            .to_string()
            .contains(warehouse.m.private_deal().unwrap())
    );
    let tx = db.transaction().await.unwrap();
    assert!(
        finale
            .m
            .rewind(&tx, "rewind", Runner, &json!({"to":0}), &finale.point)
            .await
            .unwrap_err()
            .contains("final")
    );
    tx.commit().await.unwrap();
    let faction = h["corp"].as_str().unwrap();
    let c = json!({"edition":3,"attempts":1,"unlocked":["docklands_pass","swift"],"clears":{},"perfect":[],"opposition":{(faction):0}});
    let invitation = json!({"edition":EDITION,"runner":"criminal","signature":first,"security":1,"attempt":2,"job":"lab","contact":"dockworker","collection":c});
    reject(&mut db, OWNER, &invitation, json!({}), "unlocked contact").await;
    let mut available = c.clone();
    available["unlocked"]
        .as_array_mut()
        .unwrap()
        .push(json!("wake_implant_v2a_jrj"));
    let open = json!({"edition":EDITION,"runner":"criminal","signature":first,"security":1,"attempt":2,"job":"lab",
        "collection":available,"sideboard":["maintenance_access","bravado","concerto","concerto","vrcation","vrcation"]});
    reject(&mut db, OWNER, &open, json!({"collection":c}), "six cards").await;
    let mut supplied = open.clone();
    supplied.as_object_mut().unwrap().remove("collection");
    reject(
        &mut db,
        OWNER,
        &supplied,
        json!({"suppliers":["dockworker"]}),
        "come from your collection",
    )
    .await;
    let destination = Job::Lab;
    let stocked = start(
        &mut db,
        "open-route",
        with(open, json!({"job":destination})),
    )
    .await
    .unwrap();
    let stocked = Stage::read(&mut db, "open-route", &stocked).await;
    let h = &stocked.brief()["heist"];
    assert_eq!(h["suppliers"], json!(["dockworker"]));
    assert_eq!(h["kitCount"], 3);
    assert!(h.get("lender").is_none());
    assert_eq!(stocked.pins()[1], "maintenance_access");
    let loan = json!([
        "pennyshaver",
        "bravado",
        "concerto",
        "concerto",
        "vrcation",
        "vrcation"
    ]);
    reject(
        &mut db,
        OWNER,
        &invitation,
        json!({"collection":available,"sideboard":loan}),
        "six cards",
    )
    .await;
    let mut linked = with(
        available,
        json!({"favors":{"dockworker":0,"courier":0},"crews":{"courier":["criminal"]}}),
    );
    linked["unlocked"]
        .as_array_mut()
        .unwrap()
        .push(json!("jeitinho"));
    reject(
        &mut db,
        OWNER,
        &invitation,
        json!({"collection":linked,"lender":"courier"}),
        "outpost",
    )
    .await;
    linked["crews"]["courier"] = json!(["criminal", "anarch"]);
    let request = with(
        invitation,
        json!({"collection":linked,"lender":"courier","job":destination}),
    );
    reject(
        &mut db,
        OWNER,
        &request,
        json!({"sideboard":loan}),
        "six cards",
    )
    .await;
    let id = start(
        &mut db,
        OWNER,
        with(
            request,
            json!({"sideboard":["virtuoso","bravado","concerto","concerto","vrcation","vrcation"]}),
        ),
    )
    .await
    .unwrap();
    let opened = Stage::read(&mut db, OWNER, &id).await;
    let h = &opened.brief()["heist"];
    assert_ne!(h["corp"], faction);
    assert_eq!(h["lender"], "courier");
    assert_eq!(h["sideboard"][0], "virtuoso");
    let sites = h["sites"].as_array().unwrap();
    assert_eq!(
        sites.iter().find(|x| x["job"] == "relay").unwrap()["contract"],
        "dockworker"
    );
    let preview = trace7_heist::Route::deal(
        2,
        None,
        trace7_live::manual::id(first).unwrap(),
        Some(trace7_heist::Contact::Dockworker),
        destination,
    )
    .unwrap();
    assert_eq!(json!(preview.sites), h["sites"]);
    assert_eq!(sites.len(), 6);
    assert!(sites.iter().all(|s| s["result"].is_null()));
    assert_eq!(h["loot"], json!([]));
    assert_eq!(h["intel"], json!([]));
}
