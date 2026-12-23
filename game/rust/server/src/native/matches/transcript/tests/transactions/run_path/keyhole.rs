//! The Runner's inspected prints remain separate from selectable copy
//! handles, and each choice remains opaque after an authenticated restore.
use super::*;
use crate::native::{
    KEY,
    matches::{Match, test_seats},
};
use trace7_live::manual::id;

#[test]
fn keyhole_chooses_the_agenda_without_disclosing_siblings_or_handles() {
    const AGENDA: &str = "reboot_napd_contract";
    const HIDDEN: &str = "reboot_guard";
    let mut data = position(json!([]), json!(["keyhole"]));
    data["corp"]["deck"] = json!([HIDDEN, AGENDA, "hedge_fund", "hedge_fund", "hedge_fund"]);
    let mut t = Table::position(data);
    let deck = &t.game.trusted_game().corp.deck;
    let copy = |name: &str| deck.iter().find(|p| p.id.name() == name).unwrap().uid;
    let (agenda, hidden) = (copy(AGENDA), copy(HIDDEN));
    t.step(Action::Credit);
    t.choose(|a| matches!(a, Action::Ability { .. }));
    for _ in 0..16 {
        let menu = t.game.menu(Runner);
        if menu.len() == 3 && menu.iter().all(|a| matches!(a, Action::Select(_))) {
            break;
        }
        t.apply(Action::Continue);
    }

    KEY.get_or_init(|| [42; 32]);
    let m: Match = serde_json::from_value(json!({
        "id":"quoted","title":"Test","seed":"seed","at":10,
        "revision":5,"branch":0,"head":5,"score":{},"seats":test_seats()
    }))
    .unwrap();
    let menu = board::menu(&m, &t.game, Runner);
    let mut ids = menu
        .iter()
        .map(|x| x["id"].as_str().unwrap())
        .collect::<Vec<_>>();
    ids.sort_unstable();
    assert_eq!(ids, ["hedge_fund", HIDDEN, AGENDA]);
    assert!(
        menu.iter()
            .all(|x| x["card"].is_null() && !x["key"].as_str().unwrap().contains(AGENDA))
    );
    for viewer in ["corp", "public"] {
        let v = t.frames.last().unwrap().view(viewer);
        assert_eq!(v["actions"], json!([]));
        assert!(!v.to_string().contains(HIDDEN));
    }
    let list: trace7_ai::List = [("hedge_fund", 3), (AGENDA, 1), (HIDDEN, 1)]
        .into_iter()
        .map(|(name, n)| (id(name).unwrap(), n))
        .collect();
    let v = t.game.observation(Runner).unwrap();
    let decision = trace7_ai::decide(
        &v,
        &Default::default(),
        trace7_ai::Context {
            level: 2,
            practice: true,
            opponent: Some(&list),
            own: None,
            roll: None,
        },
    )
    .unwrap();
    let key = menu[decision.index]["key"].as_str().unwrap();
    let signed = board::SignedMenu::new(&m, &t.game, Runner);
    let i = signed.authorize(key).unwrap();
    t.apply(t.game.menu(Runner)[i].clone());
    let g = t.game.trusted_game();
    assert!(g.corp.discard.iter().any(|p| p.uid == agenda && p.faceup));
    assert!(g.corp.deck.iter().any(|p| p.uid == hidden));
    assert!(
        !t.frames
            .last()
            .unwrap()
            .view("public")
            .to_string()
            .contains(HIDDEN)
    );
}
