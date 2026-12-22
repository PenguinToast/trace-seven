use super::*;
use crate::{
    id,
    test_support::{install, restore, table},
    view::view,
};

#[test]
fn replacement_restores_the_physical_slot_and_keeps_the_hq_hint_private() {
    let mut g = table();
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("project_yagi_uda").unwrap();
    agenda.agenda = 1;
    let uid = agenda.uid;
    g.corp.scored.push(agenda);
    install(&mut g, "malapert_data_vault");
    let old = install(&mut g, "spin_doctor");
    g.piece_mut(old).unwrap().rezzed = false;
    g.ensure_server("remote6").unwrap();
    let root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
    g.server_mut("remote6").unwrap().root = root;
    g.corp.hand[0].id = id("regolith_mining_license").unwrap();
    let next = g.corp.hand[0].uid;
    g.apply(Action::Run("remote6".into())).unwrap();
    for _ in 0..8 {
        if g.actions().contains(&Action::Ability { uid, index: 0 }) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    g.apply(Action::Select(old)).unwrap();
    let mut g = restore(&g);
    assert_eq!(
        view(&g, Corp, &g.actions())["pickHint"],
        "Replace Spin Doctor in Server 6 · root 2."
    );
    assert!(view(&g, Runner, &[])["pickHint"].is_null());
    g.apply(Action::Select(next)).unwrap();
    assert_eq!(g.server("remote6").unwrap().root[1].uid, next);
    let mut restored = restore(&g);
    // A later redirect cannot change where the swap took place.
    restored.run.as_mut().unwrap().server = "rd".into();
    let prompt = "Corp replaced root 2 in Server 6. Jack out?";
    assert_eq!(
        view(&restored, Runner, &restored.actions())["prompt"],
        prompt
    );
    restored.apply(Action::Answer(false)).unwrap();
    assert!(restored.run.is_some());

    g.apply(Action::Answer(true)).unwrap();
    assert!(g.run.is_none());
}
