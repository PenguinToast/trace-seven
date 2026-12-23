use serde_json::{Value, json, to_vec};
use trace7_formats::Registration;

fn valid(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Registration>(bytes).is_ok()
}

fn published(deck: &Value) {
    let bytes = to_vec(deck).unwrap();
    assert!(valid(&bytes), "{} in {}", deck["name"], deck["format"]);
    // Structural legality is separate from executable card support.
    let registration = serde_json::from_slice::<Registration>(&bytes)
        .unwrap()
        .into_deck();
    assert_eq!(registration.format.as_ref(), deck["format"]);
    assert_eq!(registration.identity.as_ref(), deck["identity"]);
}

#[test]
fn archived_edition_and_reboot_lists_keep_their_exact_printings() {
    let historic: Value =
        serde_json::from_str(include_str!("../../../data/historicalStandard.json")).unwrap();
    for (format, lists) in historic.as_object().unwrap() {
        // Matchup suggestions may span multiple pools. The deck itself pins
        // one exact registration, even after a list has been superseded.
        for side in ["runner", "corp"] {
            let row = &lists[side];
            published(&json!({
                "format":format,
                "side":side, "name":row["name"], "identity":row["identity"], "cards":row["cards"]
            }));
        }
    }
    let eternal: Value =
        serde_json::from_str(include_str!("../../../data/eternalSparring.json")).unwrap();
    for deck in eternal.as_object().unwrap().values() {
        published(deck);
    }
    let mut reboot: Value =
        serde_json::from_str(include_str!("../../../data/rebootPreconstructed.json")).unwrap();
    for deck in reboot.as_object_mut().unwrap().values_mut() {
        deck.as_object_mut().unwrap().remove("complexity");
        published(deck);
    }
    let kate = &mut reboot["reboot-precon-5"];
    kate["identity"] = json!("kate_mac_mccaffrey_digital_tinker");
    assert!(!valid(&to_vec(kate).unwrap()));
}

#[test]
fn alliance_discount_uses_the_total_number_of_ice_in_the_submitted_list() {
    let decks: Value = serde_json::from_str(include_str!("../../../data/decks.json")).unwrap();
    let mut deck = decks["built"].clone();
    deck["format"] = json!("unlimited");
    // Fourteen printed influence and sixteen pieces of ice. Mumba Temple
    // would add two influence unless we cut a piece of in-faction ice.
    deck["cards"]["mumba_temple"] = json!(1);
    assert!(!valid(&to_vec(&deck).unwrap()));
    deck["cards"]["ballista"] = json!(2);
    published(&deck);
}

#[test]
fn influence_limit_floor_and_universal_influence_apply_even_to_free_programs() {
    let mut deck = json!({
        "name":"Professor", "side":"runner",
        "identity":"the_professor_keeper_of_knowledge",
        "format":"history:standard-station_one:napd_mwl_1_1",
        "cards":{
            "self_modifying_code":3,"diesel":3,"modded":3,"the_makers_eye":3,
            "tinkering":3,"akamatsu_mem_chip":3,"rabbit_hole":3,"the_personal_touch":3,
            "the_toolbox":3,"battering_ram":3,"gordian_blade":3,"magnum_opus":3,
            "net_shield":3,"pipeline":3,"clone_chip":3,"rebirth":1,"faust":1
        }
    });
    // MWL 1.1 can only lower the limit to one. The Professor imports one
    // Faust for free, reserving that influence for Rebirth.
    published(&deck);
    deck["cards"]["faust"] = json!(2);
    assert!(!valid(&to_vec(&deck).unwrap()));
    deck["cards"]["faust"] = json!(1);
    deck["format"] = json!("history:standard-station_one:napd_mwl_1_2");
    assert!(!valid(&to_vec(&deck).unwrap()));
    deck["format"] = json!("history:standard-station_one:");
    published(&deck);
    // Crimson Dust never paired with 1.1, though the same cards are in its pool.
    deck["format"] = json!("history:standard-crimson_dust:");
    published(&deck);
    deck["format"] = json!("history:standard-crimson_dust:napd_mwl_1_1");
    assert!(!valid(&to_vec(&deck).unwrap()));
}
