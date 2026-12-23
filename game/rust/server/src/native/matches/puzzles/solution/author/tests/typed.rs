//! Simulate a browser that rearranged its buttons or changed locale after
//! receiving the menu. Only a key and the submitted plan return to the editor.
use super::super::super::menu::Menu;
use super::*;

#[track_caller]
pub(super) fn capture(def: &Value, view: &Value, index: usize, plan: &Value) -> Option<Value> {
    // Only opponent scripts use capture mode. A solver edits the ordinary
    // line after replaying it to the same decision.
    let side = Side::deserialize(&def["side"]).unwrap();
    let mut editor = Editor::open(def, def, side).unwrap();
    let request = json!({"mode":"record","capture":view["side"]!=side.name()});
    editor.play(&Input::deserialize(&request).unwrap()).unwrap();
    let actor = editor.game.trusted_game().side;
    let menu = Menu::new(&editor.game, actor).unwrap();
    let mut actions = view["actions"].as_array().unwrap().clone();
    actions.reverse();
    for action in &mut actions {
        *action = json!({"key":action["key"],"labelMessage":{"key":"New caption"},"mode":"different","creditCost":999});
    }
    let key = actions[actions.len() - 1 - index]["key"].as_str().unwrap();
    assert_eq!(menu.key_index(key), Some(index));
    assert!(menu.key_index(&format!("{key}x")).is_none());
    let step = super::super::recording(&menu, key, plan.as_object().unwrap())?;
    let offered = step.offered(&menu).ok()?;
    assert_eq!(offered.index, index);
    let mut result = json!(step);
    board::omit_nulls(&mut result);
    Some(result)
}

#[test]
fn a_generic_placement_keeps_its_effect_without_inventing_a_script_purpose() {
    let mut def = opponent_opening();
    def.as_object_mut().unwrap().remove("active");
    def["clicks"] = 3.into();
    def["corp"]["hand"] = json!(["shipment_from_tennin"]);
    let mut editor = Editor::open(&def, &def, Side::Corp).unwrap();
    let play = editor
        .game
        .menu(Side::Corp)
        .iter()
        .position(|a| matches!(a, trace7_live::manual::Action::Play { .. }))
        .unwrap();
    editor.apply(Side::Corp, play.into()).unwrap();
    let menu = Menu::new(&editor.game, Side::Corp).unwrap();
    let v = seat(&editor.game, Side::Corp, &editor.timing).unwrap();
    assert!(menu.seat.offers.len() > 1);
    for (i, option) in menu.seat.offers.iter().enumerate() {
        assert!(option.advances_target());
        assert_eq!(option.pick_purpose, None);
        assert!(v["actions"][i].get("pickPurpose").is_none());
        let recorded = menu.record(i).unwrap();
        assert!(json!(recorded)["purpose"].is_null());
        assert_eq!(recorded.offered(&menu).unwrap().index, i);
    }
}
