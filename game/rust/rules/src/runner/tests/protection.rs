use super::*;
use crate::Side::Corp;
use serde_json::json;

fn pick(uid: Uid) -> Action {
    Action::Runner(Choice::Pick(uid))
}

const PASS: Action = Action::Runner(Choice::Pass);

#[test]
fn old_saves_keep_physical_bindings_and_print_wide_declines() {
    let mut g = table();
    let source = install(&mut g, "dummy_box");
    let target = install(&mut g, "daily_casts");
    g.rig[0].incarnation = 2;
    g.rig[1].incarnation = 4;
    g.runner.hand[0].id = id("telework_contract").unwrap();
    g.trash_by(Corp, target).unwrap();
    g.settle().unwrap();
    let mut legacy = serde_json::to_value(&g.runner_pending).unwrap();
    legacy["Protection"]["source"] = source.into();
    legacy["Protection"]["batch"]["targets"] = json!([target]);
    legacy["Protection"]["batch"]["skipped"] = json!(["fall_guy"]);
    g.runner_pending = serde_json::from_value(legacy.clone()).unwrap();
    install(&mut g, "fall_guy");
    install(&mut g, "fall_guy");
    let mut g = restore(&g);
    assert_eq!(serde_json::to_value(&g.runner_pending).unwrap(), legacy);
    assert_eq!(g.actions(), [pick(target), PASS]);
    assert!(!g.has_bound_protection());
    g.apply(PASS).unwrap();
    assert!(g.runner_pending.is_none());
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.discard[0].uid, target);
}

#[test]
fn a_reopened_source_choice_can_decline_just_the_hosted_copy() {
    let mut g = table();
    let host = install(&mut g, "off_campus_apartment");
    let hosted = install(&mut g, "fall_guy");
    g.rig.last_mut().unwrap().host = Some(host);
    let loose = install(&mut g, "fall_guy");
    let target = install(&mut g, "daily_casts");
    g.trash_by(Corp, target).unwrap();
    g.settle().unwrap();
    let saved = serde_json::to_value(&g.runner_pending).unwrap();
    let offer = saved.get("Protection").unwrap_or(&saved["ProtectWith"]);
    let mut batch = offer["batch"].clone();
    let id = |uid| g.piece(uid).unwrap().installation_id();
    batch["targets"] = json!([{"installation":id(target)}]);
    g.runner_pending = serde_json::from_value(json!({"ProtectWith":{
        "batch":batch,"resume":offer["resume"],
        "eligible":[[id(hosted),"SelfTrash"],[id(loose),"SelfTrash"]]
    }}))
    .unwrap();
    let mut g = restore(&g);
    assert!(g.has_bound_protection());
    assert!(g.actions().contains(&pick(hosted)));
    g.apply(pick(hosted)).unwrap();
    g.apply(PASS).unwrap();
    let mut g = restore(&g);
    assert!(g.has_bound_protection());
    g.apply(pick(target)).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == target));
    assert!(g.rig.iter().any(|p| p.uid == hosted));
    assert!(g.runner.discard.iter().any(|p| p.uid == loose));
}
