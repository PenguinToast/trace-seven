use super::*;
use serde_json::{from_str, json, to_value};
use std::collections::BTreeMap;

const REBOOT: &str = "history:reboot-new_normal:";

#[test]
fn print_names_round_trip_in_archives_and_registration_keys() {
    let prints = prints().collect::<Vec<_>>();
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
