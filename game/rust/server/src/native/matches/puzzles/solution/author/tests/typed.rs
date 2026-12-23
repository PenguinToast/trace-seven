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
