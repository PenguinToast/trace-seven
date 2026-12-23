use super::*;
use crate::view::view;

fn run_hq(g: &mut Game) {
    g.apply(Action::Run("hq".into())).unwrap();
}

#[test]
fn the_trace_winner_controls_access_to_hq_and_every_other_root_card() {
    let mut g = table();
    let ash = install(&mut g, "ash_2x3zb9cy");
    install(&mut g, "red_herrings");
    run_hq(&mut g);
    for _ in 0..10 {
        if g.actions().contains(&Action::Bid(0)) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.side, Corp);
    g.apply(Action::Bid(0)).unwrap();
    let mut tie = restore(&g);
    tie.apply(Action::Bid(4)).unwrap();
    assert!(tie.actions().contains(&Encounter(Choice::Central)));

    g.apply(Action::Bid(0)).unwrap();
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().access, Some(ash));
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
}

#[test]
fn trashing_upgrades_does_not_remove_combined_costs_or_charge_for_the_next_run() {
    let mut g = table();
    for p in &mut g.corp.hand {
        p.id = id("offworld_office").unwrap();
    }
    let taxes = ["red_herrings", "strongbox", "ben_musashi"];
    let upgrades = taxes.map(|name| install(&mut g, name));
    g.runner.credits = 40;
    run_hq(&mut g);
    pass(&mut g, Window::SelectAccess);
    for uid in upgrades {
        g.apply(Encounter(Choice::Root(uid))).unwrap();
        let trash = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Trash(_))))
            .unwrap();
        g.apply(trash).unwrap();
    }

    let mut g = restore(&g);
    let server = view(&g, Runner, &g.actions());
    let hq = server["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "hq")
        .unwrap();
    assert_eq!(hq["persistentUpgrades"], serde_json::json!(taxes));
    let mut poor = restore(&g);
    poor.runner.credits = 4;
    assert_eq!(poor.actions(), [Encounter(Choice::Leave)]);
    let before = (g.runner.credits, g.runner.hand.len(), g.runner.clicks);
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.runner.credits, before.0 - 5);
    assert_eq!(g.runner.hand.len(), before.1 - 2);
    assert_eq!(g.runner.clicks, before.2 - 1);
    while g.phase == Phase::Response {
        g.apply(Continue).unwrap();
    }
    run_hq(&mut g);
    pass(&mut g, Window::Access);
    assert_eq!(g.actions(), [Encounter(Choice::Steal)]);
}

#[test]
fn an_access_purge_is_optional_and_leaves_the_runner_trash_decision_intact() {
    let mut g = table();
    let virus = install(&mut g, "fermenter");
    g.piece_mut(virus).unwrap().virus = 3;
    g.corp.deck[0].id = id("cyberdex_virus_suite").unwrap();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.side, Corp);
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.piece(virus).unwrap().virus, 3);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(virus).unwrap().virus, 0);
    assert!(
        g.actions()
            .iter()
            .any(|a| matches!(a, Encounter(Choice::Trash(_))))
    );
}

#[test]
fn only_installed_copies_in_the_same_server_receive_price_and_score_modifiers() {
    let mut g = table();
    let [discount, agenda] = roots::remote(
        &mut g,
        "remote1",
        &[("sansan_city_grid", true), ("offworld_office", false)],
    )[..] else {
        unreachable!()
    };
    let price = install(&mut g, "oaktown_grid");
    let target = install(&mut g, "cyberdex_virus_suite");
    let mut other = g.corp.hand[0].clone();
    other.id = g.piece(agenda).unwrap().id;
    assert_eq!(
        g.requirement(g.piece(agenda).unwrap()),
        g.requirement(&other) - 1
    );
    g.trash(discount).unwrap();
    assert_eq!(
        g.requirement(g.piece(agenda).unwrap()),
        g.requirement(&other)
    );
    other.id = g.piece(target).unwrap().id;
    assert_eq!(
        g.trash_cost(g.piece(target).unwrap()).unwrap(),
        g.trash_cost(&other).unwrap() + 3
    );
    g.trash(price).unwrap();
    assert_eq!(g.trash_cost(g.piece(target).unwrap()), g.trash_cost(&other));
}
