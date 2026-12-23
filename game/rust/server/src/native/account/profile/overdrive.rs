use super::*;
use trace7_heist::System::{self, *};

fn style_id(system: System) -> String {
    format!("overdrive_{}", system.key())
}

#[test]
fn overdrive_unlocks_can_be_equipped_one_at_a_time_without_losing_other_prints() {
    let ids = [
        Switchboard,
        Index,
        Voltage,
        Salvage,
        Express,
        Perimeter,
        Backup,
        Probe,
        Slipstream,
        Workbench,
        Haven,
        Capacitor,
        Crosslink,
        Afterimage,
    ]
    .map(style_id);
    let awards = ids.iter().cloned().collect();
    let mut owned = json!({"unlocked":ids,"equipped":[]});
    card_styles(&mut owned, &Value::Null, &awards, false).unwrap();
    let prior = owned.clone();
    card_styles(&mut owned, &prior, &awards, false).unwrap();
    assert_eq!(owned, prior);
    assert_eq!(owned["equipped"], json!([]));
    for id in &ids {
        let mut active = json!({"unlocked":ids,"equipped":[id]});
        card_styles(&mut active, &owned, &HashSet::new(), false).unwrap();
        assert_eq!(active["equipped"], json!([id]));
        let mut reset = json!({"unlocked":ids,"equipped":[]});
        card_styles(&mut reset, &active, &awards, false).unwrap();
        assert_eq!(reset, owned);
        assert!(card_styles(&mut active, &Value::Null, &HashSet::new(), false).is_err());
    }
}

#[test]
fn resetting_one_print_preserves_a_second_earned_print_but_cannot_equip_an_unearned_one() {
    let (a, b) = (style_id(Switchboard), style_id(Index));
    let there = json!({"unlocked":[a,b],"equipped":[a,b]});
    let mut reset = json!({"unlocked":[a],"equipped":[]});
    card_styles(&mut reset, &there, &HashSet::new(), false).unwrap();
    assert_eq!(reset["unlocked"], json!([a, b]));
    let mut merged = json!({"unlocked":[a,b],"equipped":[b]});
    card_styles(&mut merged, &there, &HashSet::new(), false).unwrap();
    assert_eq!(merged, json!({"unlocked":[a,b],"equipped":[b]}));
    let mut forged = json!({"unlocked":[a],"equipped":[b]});
    assert!(card_styles(&mut forged, &Value::Null, &HashSet::from([a]), false).is_err());
}
