//! Safehouse progress is banked by the client. Exercise the server's
//! acceptance, recruitment and equipment checks on the resulting saves.
use super::*;

fn career(attempts: u64) -> Value {
    json!({"edition":3,"attempts":attempts,"unlocked":["docklands_pass"],"clears":{},"perfect":[]})
}

fn reject(c: &Value, field: &str, values: &[Value]) {
    for invalid in values {
        let mut bad = c.clone();
        bad[field] = invalid.clone();
        assert_eq!(
            Collection::checked(&bad).err().as_deref(),
            Some(COLLECTION),
            "{field}: {invalid}"
        );
    }
}

fn roster(c: &Value) -> Vec<&'static str> {
    Runner::ALL
        .into_iter()
        .map(name)
        .filter(|runner| roster::available(c, runner))
        .collect()
}

#[test]
fn perfect_three_opens_the_highest_security_without_forgetting_a_lower_grade() {
    for grade in [3, 4] {
        let mut c = career(9);
        c["unlocked"] = json!(["docklands_pass", "swift"]);
        c["clears"] = json!({"docklands_pass":grade});
        c["records"] = json!({"criminal/jinteki":grade});
        c["perfect"] = json!(["docklands_pass"]);
        assert!(Collection::checked(&c).is_ok());
        assert_eq!(roster::heist_progress(&json!({"heist":c})).0, 4);
        reject(&c, "records", &[json!({"criminal/invalid":2})]);
        reject(&c, "clears", &[json!({"docklands_pass":5})]);
    }
}

#[test]
fn both_the_old_career_and_its_converted_kits_are_accepted() {
    let old = json!({"attempts":8,"unlocked":["jailbreak","docklands_pass"],"clears":{"docklands_pass":3},"perfect":["docklands_pass"]});
    assert!(Collection::checked(&old).is_ok());
    let mut current = career(8);
    current["unlocked"] = json!(["docklands_pass", "wake_implant_v2a_jrj"]);
    current["perfect"] = json!(["wake_implant_v2a_jrj"]);
    current["clears"] = json!({"wake_implant_v2a_jrj":3});
    current["records"] = json!({"criminal/jinteki":3});
    let kits = Collection::checked(&current).unwrap();
    assert!(kits.has("docklands_pass") && kits.has("wake_implant_v2a_jrj"));
    current["unlocked"]
        .as_array_mut()
        .unwrap()
        .push("pichacao".into());
    current["clears"]["docklands_pass"] = 2.into();
    current["attempts"] = 9.into();
    assert!(Collection::checked(&current).unwrap().has("pichacao"));
    assert_eq!(roster::heist_progress(&json!({"heist":current})).0, 4);
}

#[test]
fn first_losses_can_recruit_only_after_play_and_never_credit_an_impossible_raid_count() {
    let mut c = career(0);
    assert_eq!(roster(&c), ["criminal"]);
    c["attempts"] = 1.into();
    c["raids"] = json!({"criminal":1});
    assert_eq!(roster(&c), ["criminal", "loup"]);
    c["attempts"] = 2.into();
    c["raids"] = json!({"criminal":4});
    Collection::checked(&c).unwrap();
    assert_eq!(roster(&c), ["criminal", "sable", "loup", "shaper"]);
    reject(
        &c,
        "raids",
        &[
            json!({"shaper":-1}),
            json!({"sable":1}),
            json!({"criminal":3.5}),
            json!({"criminal":4,"anarch":3}),
        ],
    );
}

#[test]
fn mastery_counts_distinct_factions_and_recruits_require_their_predecessor_and_raid_total() {
    for (faction, [first, second, third, last], kit) in [
        (
            "criminal",
            ["criminal", "sable", "muslihat", "mercury"],
            "masterwork_v37",
        ),
        (
            "anarch",
            ["loup", "hoshiko", "anarch", "topan"],
            "the_twinning",
        ),
        ("shaper", ["shaper", "lat", "tao", "arissana"], "world_tree"),
    ] {
        let mut c = career(5);
        c["raids"] = json!({(faction):4});
        assert!(roster::available(&c, second));
        assert!(!roster::available(&c, third));
        c["attempts"] = 6.into();
        c["records"] = json!({(format!("{second}/hb")):1});
        Collection::checked(&c).unwrap();
        assert!(!roster::available(&c, third));
        c["raids"][faction] = 10.into();
        assert!(roster::available(&c, third));
        c["attempts"] = 7.into();
        let current = Collection::checked(&c).unwrap();
        assert!(current.mastered.is_empty());
        c["attempts"] = 8.into();
        c["records"][format!("{second}/nbn")] = 1.into();
        let mastered = Collection::checked(&c).unwrap();
        for r in Runner::ALL {
            assert_eq!(
                mastered.signature(r, kit),
                [first, second, third, last].contains(&name(r)),
                "{r:?} {kit}"
            );
        }
        c["records"][format!("{first}/weyland")] = 1.into();
        c["clears"] = json!({(kit):1});
        c["attempts"] = 9.into();
        c["raids"][faction] = 18.into();
        assert_eq!(
            Collection::checked(&c).unwrap().unlocked,
            &[json!("docklands_pass")]
        );
        assert!(!roster::available(&c, last));
        c["records"][format!("{third}/jinteki")] = 1.into();
        c["attempts"] = 10.into();
        Collection::checked(&c).unwrap();
        c["raids"][faction] = 17.into();
        assert!(!roster::available(&c, last));
        c["raids"][faction] = 18.into();
        assert!(roster::available(&c, last));
        reject(&c, "raids", &[json!({(faction):19})]);
    }
}

#[test]
fn a_retained_crew_unlock_does_not_enable_the_prior_ladder_for_new_recruits() {
    let mut c = career(5);
    c["edition"] = 2.into();
    c["unlocked"] = json!(["docklands_pass", "swift"]);
    c["raids"] = json!({"criminal":4,"shaper":4});
    let before = roster(&c);
    assert!(before.contains(&"anarch") && before.contains(&"tao"));
    assert_eq!(Collection::checked(&c).unwrap().stock(), 4);
    c["legacy"] = json!({"crew":["criminal","sable","anarch","shaper","tao"],"stock":4});
    c["attempts"] = 6.into();
    c["edition"] = 3.into();
    c["records"] = json!({"sable/jinteki":1});
    let after = roster(&c);
    assert!(before.iter().all(|id| after.contains(id)));
    assert!(!after.contains(&"mercury") && !after.contains(&"muslihat"));
    assert_eq!(Collection::checked(&c).unwrap().stock(), 4);
    reject(
        &c,
        "legacy",
        &[
            json!({"crew":["sable","sable"],"stock":3}),
            json!({"crew":["unknown"],"stock":3}),
            json!({"crew":["topan"],"stock":3}),
            json!({"crew":c["legacy"]["crew"],"stock":6}),
        ],
    );
    c["unlocked"].as_array_mut().unwrap().push("conduit".into());
    assert_eq!(Collection::checked(&c).unwrap().stock(), 4);
}

#[test]
fn lost_opponents_are_valid_but_two_divisions_from_the_same_faction_do_not_grant_mastery() {
    let mut c = career(1);
    c["opposition"] = json!({"jinteki":0});
    Collection::checked(&c).unwrap();
    reject(
        &c,
        "opposition",
        &[
            json!({"unknown":0}),
            json!({"au":-1}),
            json!({"au":5}),
            json!({"au":"0"}),
            json!({"au":1,"jinteki":0}),
        ],
    );
    c["attempts"] = 5.into();
    c["opposition"] = json!({"jinteki":0,"au":1,"untaian":2});
    c["records"] = json!({"criminal/jinteki":2});
    let known = Collection::checked(&c).unwrap();
    assert_eq!(known.opposition().unwrap().len(), 3);
    assert!(!known.signature(Runner::Criminal, "pan_weave"));
    c["records"]["criminal/hb"] = 2.into();
    c["attempts"] = 6.into();
    assert!(
        Collection::checked(&c)
            .unwrap()
            .signature(Runner::Criminal, "pan_weave")
    );
}

#[test]
fn ordinary_suppliers_require_both_signatures_and_a_loan_requires_a_favor() {
    use Contact::*;
    let empty = career(0);
    assert_eq!(Collection::checked(&empty).unwrap().stock(), 1);
    for (contact, key, a, b) in [
        (Courier, "courier", "docklands_pass", "jeitinho"),
        (
            Technician,
            "technician",
            "tsakhia_bankhar_gantulga",
            "conduit",
        ),
        (Dockworker, "dockworker", "wake_implant_v2a_jrj", "swift"),
        (Fence, "fence", "pichacao", "chisel"),
    ] {
        let mut c = career(6);
        if a != "docklands_pass" {
            c["unlocked"].as_array_mut().unwrap().push(a.into());
        }
        assert!(
            !Collection::checked(&c)
                .unwrap()
                .suppliers()
                .contains(&contact)
        );
        c["unlocked"].as_array_mut().unwrap().push(b.into());
        let checked = Collection::checked(&c).unwrap();
        let suppliers = checked.suppliers();
        assert!(suppliers.contains(&contact));
        if contact == Courier {
            assert_eq!(checked.stock(), 2);
            assert_eq!(suppliers, [Courier]);
        }
        assert_eq!(
            checked.lender(Some(contact), None, &suppliers).unwrap(),
            None
        );
        for grade in [0, 3] {
            c["favors"] = json!({(key):grade});
            let saved = Collection::checked(&c).unwrap();
            assert_eq!(
                saved
                    .lender(Some(contact), None, &saved.suppliers())
                    .unwrap(),
                Some(contact)
            );
            assert_eq!(
                saved
                    .lender(None, Some(&json!(key)), &saved.suppliers())
                    .unwrap_err(),
                LOAN
            );
        }
    }
}

#[test]
fn journalist_invites_depend_on_publication_and_only_valid_contacts_can_have_favors() {
    let mut c = career(6);
    assert!(
        !Collection::checked(&c)
            .unwrap()
            .suppliers()
            .contains(&Contact::Journalist)
    );
    c["favors"] = json!({"journalist":0});
    assert!(
        Collection::checked(&c)
            .unwrap()
            .suppliers()
            .contains(&Contact::Journalist)
    );
    reject(&c, "favors", &[json!({"journalist":8}), json!({"fake":0})]);
}

#[test]
fn only_distinct_recruits_with_favor_open_cross_route_loans() {
    use Contact::*;
    let mut c = career(4);
    c["unlocked"] = json!(SIGNATURES);
    c["favors"] = json!({"courier":0});
    c["crews"] = json!({"courier":["anarch"]});
    let lender = |c: &Value, contact, requested: Option<&str>| {
        let saved = Collection::checked(c).unwrap();
        saved.lender(
            contact,
            requested.map(|s| json!(s)).as_ref(),
            &saved.suppliers(),
        )
    };
    assert_eq!(lender(&c, Some(Courier), None).unwrap(), Some(Courier));
    assert_eq!(lender(&c, Some(Fence), Some("courier")).unwrap_err(), LOAN);
    reject(
        &c,
        "crews",
        &[
            json!({"courier":["anarch","anarch"]}),
            json!({"unknown":["criminal"]}),
            json!({"courier":["invalid"]}),
            json!({"fence":["criminal"]}),
            json!({"courier":[]}),
        ],
    );
    c["crews"] = json!({"courier":["anarch","shaper"]});
    assert_eq!(lender(&c, None, Some("courier")).unwrap(), Some(Courier));
    c["favors"]["fence"] = 0.into();
    assert_eq!(lender(&c, Some(Fence), None).unwrap(), Some(Fence));
    assert_eq!(
        lender(&c, Some(Fence), Some("courier")).unwrap(),
        Some(Courier)
    );
    assert_eq!(lender(&c, None, Some("fence")).unwrap_err(), LOAN);
}

#[test]
fn only_a_completed_debrief_can_pin_a_valid_city_and_the_draw_survives_reload() {
    let mut c = career(0);
    reject(&c, "citySeed", &[json!(7)]);
    c["attempts"] = 1.into();
    c["citySeed"] = 7.into();
    Collection::checked(&c).unwrap();
    reject(
        &c,
        "citySeed",
        &[
            Value::Null,
            json!("invalid"),
            json!(-1),
            json!(0.25),
            json!(0x100000000u64),
        ],
    );
    let route = |v: &Value, signature: &str| {
        let seed = v["citySeed"].as_u64().unwrap() as u32;
        [
            Job::Warehouse,
            Job::Lab,
            Job::Relay,
            Job::Evidence,
            Job::Exchange,
            Job::Vault,
        ]
        .into_iter()
        .find_map(|job| {
            Route::deal(
                2,
                Some(seed),
                parse(&json!(signature), SIGNATURE).unwrap(),
                None,
                job,
            )
            .ok()
        })
        .unwrap()
        .sites
    };
    let first = route(&c, "docklands_pass");
    let restored: Value = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    assert_eq!(first, route(&restored, "docklands_pass"));
    for signature in SIGNATURES {
        for (actual, prior) in route(&restored, signature).iter().zip(&first) {
            assert_eq!(
                (actual.job, actual.grid, actual.system),
                (prior.job, prior.grid, prior.system)
            );
            assert!(
                actual.loot == prior.loot
                    || prior.loot.name() == signature
                    || actual.loot.name() == "docklands_pass"
            );
        }
    }
    c["citySeed"] = 123456.into();
    assert_ne!(first, route(&c, "docklands_pass"));
}

#[tokio::test]
#[ignore = "requires checkout-local PostgreSQL"]
async fn a_profile_update_omitting_the_safehouse_keeps_the_first_banked_reward() {
    use crate::native::{account::profile, testdb};
    testdb::isolated(|mut db| async move {
        let tx = db.transaction().await.unwrap();
        for corp in ["jinteki", "nbn", "weyland", "hb"] {
            let mut c = career(1);
            c["unlocked"] = json!(["docklands_pass", "swift"]);
            c["opposition"] = json!({(corp): 0});
            let submitted = json!({"heist":c});
            let (validated, sharing) = profile::validate(&tx, "runner", &submitted, None, false)
                .await
                .ok()
                .unwrap();
            let prior = serde_json::from_str(&profile::encode(&validated).ok().unwrap()).unwrap();
            let (next, _) =
                profile::validate(&tx, "runner", &json!({}), Some((&prior, sharing)), false)
                    .await
                    .ok()
                    .unwrap();
            let saved: Value = serde_json::from_str(&profile::encode(&next).ok().unwrap()).unwrap();
            assert_eq!(saved["heist"], c);
        }
    })
    .await;
}
