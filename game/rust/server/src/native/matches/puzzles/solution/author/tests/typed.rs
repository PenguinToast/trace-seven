//! Simulate a browser that rearranged its buttons or changed locale after
//! receiving the menu. Only a key and the submitted plan return to the editor.
use super::super::super::menu::Menu;
use super::*;
use trace7_live::manual::observation::PickPurpose;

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
    assert!(menu.represents(&step, offered.index(menu.game).unwrap(), index));
    let mut result = json!(step);
    board::omit_nulls(&mut result);
    Some(result)
}

#[test]
fn a_placement_records_its_rule_even_when_the_view_omits_the_hint() {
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
    editor
        .apply(
            Side::Corp,
            BoardChoice::single(&editor.game, Side::Corp, play).unwrap(),
        )
        .unwrap();
    let menu = Menu::new(&editor.game, Side::Corp).unwrap();
    let v = seat(&editor.game, Side::Corp, &editor.timing).unwrap();
    assert!(menu.seat.offers.len() > 1);
    for (i, option) in menu.seat.offers.iter().enumerate() {
        assert!(option.advances_target());
        assert_eq!(option.pick_purpose, Some(PickPurpose::Advance));
        assert!(v["actions"][i].get("pickPurpose").is_none());
        let recorded = menu.record(i).unwrap();
        assert_eq!(json!(recorded)["purpose"], "advance");
        assert_eq!(
            recorded.offered(&menu).unwrap().index(menu.game).unwrap(),
            i
        );
    }
}

// A solution exercises only the winning action. The editor must also be
// able to save every alternative the player could have taken at that point.
fn check_offers(game: &ManualMatch, side: Side) {
    let menu = Menu::new(game, side).unwrap();
    let mut unique = std::collections::HashSet::new();
    for (i, key) in menu.offer_keys().iter().enumerate() {
        assert_eq!(menu.key_index(key), Some(i));
        let step = menu.record(i).unwrap_or_else(|| {
            panic!(
                "offered action must be recordable: {:?}",
                menu.seat.offers[i]
            )
        });
        let bytes = serde_json::to_vec(&step).unwrap();
        let restored = serde_json::from_slice::<Step>(&bytes).unwrap();
        assert_eq!(menu.index(&restored), Some(i));
        assert!(unique.insert(bytes), "ambiguous portable command");
    }
}

#[test]
fn published_decisions_keep_every_offered_alternative_after_serialization() {
    let request = Input::deserialize(&json!({"mode":"record"})).unwrap();
    for def in super::super::super::books::books() {
        let side = Side::deserialize(&def["side"]).unwrap();
        for line in lines(&def) {
            let mut editor = Editor::open(&def, line, side).unwrap();
            let moves = std::mem::take(&mut editor.moves);
            for movement in moves {
                editor.play(&request).unwrap();
                check_offers(&editor.game, side);
                editor.moves.push(movement);
            }
        }
    }
}

#[test]
fn a_reversed_partition_cannot_be_saved_as_the_original_group_labels() {
    let mut def = opponent_opening();
    def.as_object_mut().unwrap().remove("active");
    let print = "reboot_psychomagnetic_pulse";
    let required = trace7_live::manual::id(print)
        .unwrap()
        .card()
        .advancement
        .unwrap();
    def["clicks"] = 3.into();
    def["corp"]["identity"] = "the_syndicate_profit_over_principle".into();
    def["rig"] = json!(["cleaver"]);
    def["servers"] =
        json!([{"id":"remote1","root":[{"id":print,"counters":{"advancement":required}}]}]);
    let mut editor = Editor::open(&def, &def, Side::Corp).unwrap();
    for kind in ["credit", "score"] {
        let menu = Menu::new(&editor.game, Side::Corp).unwrap();
        let i = menu
            .seat
            .offers
            .iter()
            .position(|o| o.kind == kind)
            .unwrap();
        editor
            .apply(
                Side::Corp,
                BoardChoice::single(&editor.game, Side::Corp, i).unwrap(),
            )
            .unwrap();
    }
    check_offers(&editor.game, Side::Corp);
    let menu = Menu::new(&editor.game, Side::Corp).unwrap();
    let reverse = json!({"reverseGroups":true});
    assert_eq!(menu.seat.offers.len(), 7);
    for key in menu.offer_keys() {
        assert!(super::super::recording(&menu, key, reverse.as_object().unwrap()).is_none());
    }
}
