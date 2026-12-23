//! Exercise every legal partition via authenticated live-key resolution.
//! A menu reorder must bind each key to the same subset on either side.
use super::*;
use trace7_rules::corp_extra::orders::Choice::{ChooseGroup, Partition};

fn pulse(faceup: bool) -> (ManualMatch, u32) {
    let print = "reboot_psychomagnetic_pulse";
    let n = trace7_rules::id(print).unwrap().card().advancement.unwrap();
    let mut g = position(
        Corp,
        json!({}),
        json!({"hand":vec!["sure_gamble";5]}),
        json!(["cleaver"]),
        json!([{"id":"remote1","root":[{"id":print,"counters":{"advancement":n}}]}]),
    );
    let mut state = g.trusted_game().clone();
    state.rig[0].faceup = faceup;
    let program = state.rig[0].uid;
    let uid = state
        .servers
        .iter()
        .flat_map(|s| &s.root)
        .find(|p| p.id.name() == print)
        .unwrap()
        .uid;
    g = ManualMatch::opened(state);
    step(&mut g, Action::Credit);
    step(&mut g, Action::Score(uid));
    (g, program)
}
fn apply(m: &Match, g: &mut ManualMatch, side: Side, row: &Value, flip: bool) -> Result<()> {
    let key = row["key"].as_str().unwrap();
    let request = if flip {
        json!({"key":format!("reverse-groups/{key}"),"reverseGroups":true})
    } else {
        json!({"key":key})
    };
    Request::parse(side, &request)?
        .resolve(m, g, side)?
        .apply(g, side)
}
fn masks(rows: &[Value]) -> Vec<u8> {
    rows.iter()
        .map(|r| u8::try_from(r["splitMask"].as_u64().unwrap()).unwrap())
        .collect()
}
fn stable(m: &Match, g: &ManualMatch, owner: Side, row: &Value, choice: Action) {
    let mut reverse = g.menu(owner).to_vec();
    reverse.reverse();
    let signed = SignedMenu::sign(m, g, owner, &reverse);
    let i = signed.authorize(row["key"].as_str().unwrap()).unwrap();
    assert_eq!(reverse[i], choice);
}
fn contains(label: &Value, text: &str) -> bool {
    match label {
        Value::String(s) => s == text,
        Value::Object(m) => m.values().any(|v| contains(v, text)),
        Value::Array(a) => a.iter().any(|v| contains(v, text)),
        _ => false,
    }
}

#[test]
fn every_signed_partition_and_assignment_restores_exactly_the_selected_effects() {
    let m = fixture();
    let (g, program) = pulse(true);
    let corp = trace7_live::manual::board(&g, Corp);
    let effects = [
        "Trash 1 installed program",
        "1 core damage",
        "2 net damage",
        "−2[click] next turn",
    ];
    assert_eq!(
        corp["splitEffects"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["key"].as_str().unwrap())
            .collect::<Vec<_>>(),
        effects
    );
    assert!(corp.get("splitGroupA").is_none());
    let offers = board::menu(&m, &g, Corp);
    let masks_corp = masks(&offers);
    assert_eq!(masks_corp, [1, 3, 5, 7, 9, 11, 13]);
    let grip = g.trusted_game().runner.hand.len();
    for (offer, mask) in offers.iter().zip(masks_corp) {
        stable(&m, &g, Corp, offer, Action::CorpChoice(Partition(mask)));
        for reverse in [false, true] {
            let mut split = restore(&g);
            assert_eq!(
                trace7_live::manual::board(&split, Corp)["splitEffects"],
                corp["splitEffects"]
            );
            apply(&m, &mut split, Corp, offer, reverse).unwrap();
            let groups = if reverse {
                [mask ^ 15, mask]
            } else {
                [mask, mask ^ 15]
            };
            let choices = board::menu(&m, &split, Runner);
            assert_eq!(masks(&choices), groups);
            for (i, selected) in groups.into_iter().enumerate() {
                let mut branch = restore(&split);
                let v = trace7_live::manual::board(&branch, Runner);
                assert_eq!(v["splitEffects"], corp["splitEffects"]);
                assert_eq!(v["splitGroupA"], groups[0]);
                assert_eq!(board::menu(&m, &branch, Runner), choices);
                stable(
                    &m,
                    &branch,
                    Runner,
                    &choices[i],
                    Action::CorpChoice(ChooseGroup(selected)),
                );
                let label = &choices[i]["labelMessage"];
                assert!(contains(label, ["A", "B"][i]), "{label:?}");
                for (bit, effect) in effects.iter().enumerate() {
                    assert_eq!(
                        contains(label, effect),
                        selected & (1 << bit) != 0,
                        "{label:?}"
                    );
                }
                let before = frame(&branch);
                assert!(apply(&m, &mut branch, Runner, &choices[i], true).is_err());
                assert_eq!(frame(&branch), before);
                apply(&m, &mut branch, Runner, &choices[i], false).unwrap();
                if selected & 1 != 0 && branch.menu(Runner) == [Action::Select(program)] {
                    step(&mut branch, Action::Select(program));
                }
                let state = branch.trusted_game();
                let core = u8::from(selected & 2 != 0);
                let net = if selected & 4 != 0 { 2 } else { 0 };
                assert_eq!(
                    state.runner.discard.iter().any(|p| p.uid == program),
                    selected & 1 != 0
                );
                assert_eq!(state.runner.core, core);
                assert_eq!(state.runner.hand.len(), grip - usize::from(core) - net);
                assert_eq!(state.next_clicks, if selected & 8 != 0 { -2 } else { 0 });
                assert_eq!(state.side, Corp);
            }
        }
    }
}
#[test]
fn the_program_only_group_remains_available_when_the_only_program_is_facedown() {
    let m = fixture();
    let (mut g, program) = pulse(false);
    let offers = board::menu(&m, &g, Corp);
    assert_eq!(offers.len(), 7);
    assert_eq!(
        trace7_live::manual::board(&g, Corp)["splitEffects"][0]["key"],
        "Nothing to trash"
    );
    apply(&m, &mut g, Corp, &offers[0], false).unwrap();
    let grip = g.trusted_game().runner.hand.len();
    let choices = board::menu(&m, &g, Runner);
    apply(&m, &mut g, Runner, &choices[0], false).unwrap();
    let state = g.trusted_game();
    assert!(state.rig.iter().any(|p| p.uid == program && !p.faceup));
    assert_eq!(state.runner.hand.len(), grip);
    assert_eq!(
        (state.runner.core, state.next_clicks, state.side),
        (0, 0, Corp)
    );
}

#[test]
fn reversed_groups_bind_the_request_to_this_partition_and_its_private_caption() {
    use crate::native::matches::puzzles::solver_options;
    let m = fixture();
    let (mut g, _) = pulse(true);
    let views = [Corp, Runner].map(|side| board::view(&g, side));
    let private = |views: &[Value; 2], who: Side| {
        for v in [
            views[who as usize].clone(),
            perspective::project(views, "public").unwrap(),
            perspective::project(views, "omni").unwrap(),
        ] {
            assert!(v.get("splitEffects").is_none() && v.get("splitGroupA").is_none());
            assert!(
                v["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|a| a.get("splitMask").is_none())
            );
        }
    };
    private(&views, Runner);
    let offers = board::menu(&m, &g, Corp);
    let key = offers[0]["key"].as_str().unwrap();
    let wire = format!("reverse-groups/{key}");
    let request = json!({"key":wire,"reverseGroups":true});
    let parsed = Request::parse(Corp, &request).unwrap();
    assert_eq!(parsed.key, key);
    assert!(Request::parse(Runner, &request).is_err());
    for invalid in [
        json!({"key":key,"reverseGroups":true}),
        json!({"key":wire}),
        json!({"key":wire,"reverseGroups":false}),
        json!({"key":wire,"reverseGroups":true,"trashInstalled":[]}),
        json!({"key":wire,"reverseGroups":true,"pickKeys":[key]}),
        json!({"key":"reverse-groups/concede","reverseGroups":true}),
    ] {
        assert!(Request::parse(Corp, &invalid).is_err(), "{invalid}");
    }
    let mut earlier = position(Corp, json!({}), json!({}), json!([]), json!([]));
    step(&mut earlier, Action::Credit);
    let previous = board::menu(&m, &earlier, Corp).remove(0);
    let prior_state = frame(&earlier);
    assert!(apply(&m, &mut earlier, Corp, &previous, true).is_err());
    assert_eq!(frame(&earlier), prior_state);
    assert!(apply(&m, &mut g, Corp, &previous, true).is_err());
    let v = &views[Corp as usize];
    let mut legacy = v.clone();
    legacy.as_object_mut().unwrap().remove("splitEffects");
    for a in legacy["actions"].as_array_mut().unwrap() {
        a.as_object_mut().unwrap().remove("splitMask");
    }
    let options = solver_options(v);
    assert_eq!(options, solver_options(&legacy));
    assert!(options.iter().all(|m| m.get("amount").is_none()));
    let choice = parsed.resolve(&m, &g, Corp).unwrap();
    let selected = choice.selected(&g.menu(Corp)[choice.index]).unwrap();
    let state = g.trusted_game();
    let label =
        trace7_live::manual::view::action(state, &selected.presentation(state))["labelMessage"]
            .clone();
    choice.apply(&mut g, Corp).unwrap();
    let views = [Corp, Runner].map(|side| board::view(&g, side));
    private(&views, Corp);
    let runner = board::menu(&m, &g, Runner);
    assert_eq!(
        label,
        json!({"key":"{effect} · {detail}","args":{"effect":runner[0]["labelMessage"],"detail":runner[1]["labelMessage"]}})
    );
    let choice = Request::parse(Runner, &json!({"key":runner[1]["key"]}))
        .unwrap()
        .resolve(&m, &g, Runner)
        .unwrap();
    let answer = &g.menu(Runner)[choice.index];
    let selected = choice.selected(answer).unwrap();
    assert_eq!(selected.presentation(g.trusted_game()).as_ref(), answer);
}
