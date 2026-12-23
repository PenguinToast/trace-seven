use super::*;
use serde_json::{from_str, json, to_value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const REBOOT: &str = "history:reboot-new_normal:";

#[test]
fn published_pool_matches_all_non_scenario_prints_and_their_defense_windows() {
    // Freeze the publication itself, including its menu order. The compiler
    // indexes prints alphabetically, independently of this manifest.
    let manifest = include_str!("../../../engine/cardPool2026.json").replace("\r\n", "\n");
    assert_eq!(
        format!("{:x}", Sha256::digest(manifest)),
        "1a342aaec793d4a4306a0ffce20cf391a57737f685fb791da1386eff8ee3dd38",
        "Append a new pool instead of rewriting existing menus",
    );
    let all = Scope::new(CURRENT_CARD_POOL, None).unwrap();
    let reboot = data::CATALOG
        .reboot
        .iter()
        .copied()
        .map(PrintId)
        .collect::<BTreeSet<_>>();
    let standard = prints()
        .filter(|p| p.card().set != "heist" && !reboot.contains(p))
        .collect::<BTreeSet<_>>();
    assert_eq!(all.all().iter().copied().collect::<BTreeSet<_>>(), standard);
    let mut types = BTreeSet::new();
    let corp = id("haas_bioroid_precision_design").unwrap();
    for p in standard {
        types.extend(p.card().subtypes.iter().map(String::as_str));
        for format in &p.card().formats {
            let pool = Scope::new(CURRENT_CARD_POOL, Some(format)).unwrap();
            assert!(pool.defense(p, corp), "{p} in {format}");
        }
    }
    assert_eq!(all.subtypes(), types.into_iter().collect::<Vec<_>>());
}

#[test]
fn print_names_round_trip_in_archives_and_registration_keys() {
    let prints = prints().collect::<Vec<_>>();
    assert!(prints.windows(2).all(|p| p[0].name() < p[1].name()));
    let saved = to_value(&prints).unwrap();
    for (&print, name) in prints.iter().zip(saved.as_array().unwrap()) {
        assert_eq!(name.as_str(), Some(print.name()));
    }
    assert_eq!(
        serde_json::from_value::<Vec<PrintId>>(saved).unwrap(),
        prints
    );
    let registration =
        from_str::<BTreeMap<PrintId, u8>>(r#"{"tithe":1,"15_minutes":2,"hedge_fund":3}"#).unwrap();
    assert_eq!(
        registration.keys().map(|p| p.name()).collect::<Vec<_>>(),
        ["15_minutes", "hedge_fund", "tithe"]
    );
    assert!(from_str::<PrintId>("1").is_err());
    assert!(from_str::<PrintId>(r#""unknown_print""#).is_err());
}

#[test]
fn old_names_and_defense_windows_use_the_publication_at_deal_time() {
    let first = Scope::new(LAST_UNVERSIONED_POOL, None).unwrap();
    assert_eq!(first.all().len(), 613);
    assert!(
        first
            .nameable(false)
            .iter()
            .all(|p| p.card().side == Side::Runner && p.card().kind != Kind::Identity)
    );
    assert!(!first.has(id("15_minutes").unwrap()));
    // Menus introduced later still cannot add prints absent at deal time.
    assert!(
        !first
            .current_names(true)
            .contains(&id("15_minutes").unwrap())
    );
    assert!(
        first
            .current_names(true)
            .contains(&id("hedge_fund").unwrap())
    );
    let later = Scope::new(4, Some("unlimited")).unwrap();
    assert_eq!(later.all()[613].name(), "15_minutes");
    assert_eq!(later.ice_subtypes().len(), 11);
    assert_eq!(Scope::new(5, None).unwrap().ice_subtypes().len(), 21);
    let modern = Scope::new(6, None).unwrap();
    let corp = id("haas_bioroid_precision_design").unwrap();
    let starter = id("the_syndicate_profit_over_principle").unwrap();
    assert!(modern.nameable(false).contains(&corp));
    let historical = id("15_minutes").unwrap();
    assert!(!modern.nameable(false).contains(&historical));
    assert!(modern.nameable(true).contains(&historical));
    assert!(later.defense(historical, corp));
    assert!(!later.defense(historical, starter));
    assert!(!modern.defense(historical, corp));
}

#[test]
fn shared_edition_and_mixed_reboot_menus_are_distinct_and_pinned() {
    let shared = Scope::solo(8, REBOOT, REBOOT).unwrap();
    let mixed = Scope::solo(8, "standard", REBOOT).unwrap();
    assert_eq!(shared.format(), Some(REBOOT));
    let names = shared
        .public_prints()
        .iter()
        .map(|p| p.name())
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(
        format!("{:x}", Sha256::digest(names)),
        "f7599166fe4676a667226f2304d94435be0c677a81877ace3337f1c8b6e440c7"
    );
    let siphon = id("account_siphon").unwrap();
    let variant = id("reboot_account_siphon").unwrap();
    assert!(shared.has(variant) && !shared.has(siphon));
    assert!(!shared.has(id("reboot_blaze").unwrap()));
    let grid = id("reboot_hokusai_grid").unwrap();
    assert!(shared.defense(grid, id("haas_bioroid_precision_design").unwrap()));
    assert!(!Scope::new(8, None).unwrap().has(grid));
    assert_eq!(
        Scope::solo(8, REBOOT, "standard").unwrap().format(),
        mixed.format()
    );
    assert!(mixed.has(siphon) && mixed.has(variant));
    assert!(!mixed.has(id("reboot_consolidation").unwrap()));
    assert_eq!(mixed.format(), Some("mixed:history:reboot-new_normal:"));
    assert!(shared.all().iter().all(|&p| mixed.has(p)));
    assert!(!shared.has(id("a_teia_ip_recovery").unwrap()));
    assert!(mixed.has(id("a_teia_ip_recovery").unwrap()));
    assert_eq!(
        mixed.nameable(false).last().unwrap().name(),
        "reboot_crunch_time"
    );
    assert_eq!(
        to_value(&mixed).unwrap(),
        json!({"cardPoolVersion":8,"publicFormat":"mixed:history:reboot-new_normal:"})
    );
    assert!(Scope::new(7, Some(REBOOT)).is_err());
    assert!(Scope::new(9, Some("mixed:history:standard-elevation:")).is_err());
    assert!(Scope::new(0, None).is_err());
}

#[test]
fn scenario_pieces_are_resolvable_but_never_public_naming_choices() {
    let prize = id("heist_agenda_salvage").unwrap();
    assert_eq!(prize.card().points, Some(1));
    assert!(prize.requires_card_id());
    assert!(id("salvage").unwrap().requires_card_id());
    assert!(!id("hedge_fund").unwrap().requires_card_id());
    assert!(prize.card().formats.is_empty());
    for f in [
        None,
        Some("unlimited"),
        Some("mixed:history:reboot-new_normal:"),
    ] {
        let scope = Scope::new(CURRENT_CARD_POOL, f).unwrap();
        assert!(!scope.has(prize));
        assert!(!scope.agendas().contains(&prize));
    }
}

#[test]
fn compiled_prints_preserve_face_and_faction_metadata_on_the_wire() {
    // Missing fields still have a slot in the binary image. The public
    // card representation only includes them when explicitly printed.
    let print = |name| to_value(id(name).unwrap().card()).unwrap();
    let station = print("earth_station_sea_headquarters");
    assert!(station.get("collaboration").is_none());
    assert!(station["faces"][0].get("subtypes").is_none());
    let echo = print("reboot_echo_memvaults_reality_reimagined");
    assert_eq!(echo["faces"][0]["subtypes"], json!(["division", "digital"]));
    let operation = print("reboot_power_grid_reroute");
    assert_eq!(
        operation["collaboration"],
        json!(["haas_bioroid", "weyland_consortium"])
    );
}

/// A new print must be reviewed before it can appear in a recording. Old
/// identifiers still have to resolve to the same printed design.
#[test]
fn every_recorded_print_keeps_its_identity_and_display_metadata() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/server/printIds.json");
    let baseline: BTreeMap<String, String> =
        from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for (name, code) in &baseline {
        let card = id(name)
            .unwrap_or_else(|_| panic!("lost print {name}"))
            .card();
        assert_eq!(&card.id, name);
        assert_eq!(&card.code, code, "{name} was reassigned");
        // Side and card type must decode as concrete enum variants.
        assert!(!card.title.is_empty() && !card.art.is_empty(), "{name}");
    }
    for print in prints() {
        assert!(
            baseline.contains_key(print.name()),
            "record new print {print}"
        );
    }
}
