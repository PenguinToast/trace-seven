use super::*;
use crate::native::matches::plan::Request;
use trace7_rules::corp_extra::orders::Choice as CorpChoice;

fn play(mut data: Value, side: Side, id: &str) -> Table {
    data[side.name()]["hand"] = json!([id]);
    let mut t = Table::position(data);
    let uid = t.game.trusted_game().player(side).hand[0].uid;
    t.choose(|a| matches!(a,Action::Play{uid:u,..} if *u==uid));
    t
}
fn group(t: &mut Table, keys: Vec<&str>) {
    let frame = json!({"key":format!("pick/{}",keys[0]),"pickKeys":keys});
    let actor = t.game.trusted_game().side;
    let plan = Request::parse(actor, &frame)
        .unwrap()
        .resolve(&signed(t), &t.game, actor)
        .unwrap();
    let i = board::SignedMenu::new(&signed(t), &t.game, actor)
        .authorize(keys[0])
        .unwrap();
    let action = t.game.menu(actor)[i].clone();
    t.commit(action, binding(&t.game), |g, side, _| {
        plan.apply(g, side).unwrap()
    });
}

#[test]
fn mutual_favor_private_search_keeps_exact_copy_selection_and_rotates_hidden_handles_on_decline() {
    for decline in [false, true] {
        let mut p = setup(Runner);
        p["runner"]["deck"] = json!(["cleaver", "buzzsaw", "cleaver", "cleaver"]);
        let mut t = play(p, Runner, "mutual_favor");
        let offers = menu(&t);
        let picks: Vec<_> = offers.iter().filter(|a| a["id"] == "cleaver").collect();
        assert_eq!(picks.len(), 3, "{offers:?}");
        assert_eq!(offers.iter().filter(|a| a["id"] == "buzzsaw").count(), 1);
        assert!(offers.iter().all(|a| a.get("deckPosition").is_none()));
        assert!(board::menu(&signed(&t), &t.game, Corp).is_empty());
        assert!(cards(&t.frames.last().unwrap().view("public")["actions"]).is_empty());
        let g = t.game.trusted_game();
        let prior: Vec<_> = g.runner.deck.iter().map(|p| g.handle(p)).collect();
        if decline {
            choose(&mut t, |a| a["mode"] == "decline");
            let g = t.game.trusted_game();
            assert_eq!(g.runner.deck.len(), 4);
            assert!(g.runner.deck.iter().all(|p| !prior.contains(&g.handle(p))));
        } else {
            let chosen = g
                .runner
                .deck
                .iter()
                .find(|p| g.handle(p) == picks[1]["card"])
                .unwrap()
                .uid;
            choose(&mut t, |a| a["key"] == picks[1]["key"]);
            let g = t.game.trusted_game();
            assert!(g.runner.hand.iter().any(|p| p.uid == chosen));
            assert_eq!(
                g.runner
                    .deck
                    .iter()
                    .filter(|p| p.id.name() == "cleaver")
                    .count(),
                2
            );
        }
    }
}

#[test]
fn touch_ups_can_return_two_copies_without_revealing_a_grip_handle() {
    let mut p = setup(Corp);
    p["servers"] = json!([{"id":"remote1","root":[OFFICE]}]);
    p["runner"]["hand"] = json!(["cleaver", "cleaver", "cleaver"]);
    let mut t = play(p, Corp, "touch_ups");
    if let [Action::Select(uid)] = t.game.menu(Corp) {
        t.apply(Action::Select(*uid));
    }
    t.step(Action::CorpChoice(CorpChoice::Type(
        trace7_catalog::Kind::Program,
    )));
    for count in [3, 2] {
        let offers = menu(&t);
        let eligible = offers
            .iter()
            .filter(|a| a["id"] == "cleaver")
            .collect::<Vec<_>>();
        assert_eq!(eligible.len(), count, "{offers:?}");
        assert!(eligible.iter().all(|a| a.get("card").is_none()));
        assert!(offers.iter().any(|a| a["mode"] == "decline"));
        choose(&mut t, |a| a["id"] == "cleaver");
    }
    let g = t.game.trusted_game();
    assert_eq!(
        g.runner
            .deck
            .iter()
            .filter(|p| p.id.name() == "cleaver")
            .count(),
        2
    );
    assert_eq!(g.runner.hand.len(), 1);
}

#[test]
fn harmony_sends_the_selected_copy_back_and_leaves_the_other_in_the_heap() {
    let mut p = setup(Runner);
    p["runner"]["discard"] = json!(["cleaver", "cleaver", "unity"]);
    let mut t = play(p, Runner, "harmony_ar_therapy");
    let g = t.game.trusted_game();
    let [a, b] = [g.runner.discard[0].uid, g.runner.discard[1].uid];
    let offers = menu(&t);
    let picked = offers.iter().find(|o| o["card"] == g.uid(a)).unwrap();
    group(&mut t, vec![picked["key"].as_str().unwrap()]);
    let g = t.game.trusted_game();
    assert!(g.runner.deck.iter().any(|p| p.uid == a));
    assert!(g.runner.discard.iter().any(|p| p.uid == b));
}

#[test]
fn gachapon_distinguishes_the_installed_copy_from_the_two_shuffled_back() {
    let mut p = setup(Runner);
    p["rig"] = json!(["gachapon"]);
    p["runner"]["deck"] = json!([
        "sure_gamble",
        "jailbreak",
        "unity",
        "cleaver",
        "cleaver",
        "cleaver"
    ]);
    let mut t = Table::position(p);
    let ids = t
        .game
        .trusted_game()
        .runner
        .deck
        .iter()
        .map(|p| p.uid)
        .collect::<Vec<_>>();
    t.choose(|a| matches!(a, Action::Ability { .. }));
    let offers = menu(&t);
    let choices = offers
        .iter()
        .filter(|a| a["id"] == "cleaver")
        .collect::<Vec<_>>();
    assert_eq!(choices.len(), 3, "{offers:?}");
    assert!(choices.iter().all(|a| a["installCost"] == 1), "{choices:?}");
    let handle = t.game.trusted_game().uid(ids[5]);
    choose(&mut t, |a| a["card"] == handle);
    let shuffle = menu(&t);
    let keys = shuffle
        .iter()
        .filter(|a| a["id"] == "cleaver" || a["id"] == "unity")
        .map(|a| a["key"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(keys.len(), 3, "{shuffle:?}");
    group(&mut t, keys);
    let g = t.game.trusted_game();
    for uid in &ids[..2] {
        assert!(g.runner.removed.iter().any(|p| p.uid == *uid));
    }
    for uid in &ids[2..5] {
        assert!(g.runner.deck.iter().any(|p| p.uid == *uid));
    }
    assert!(g.rig.iter().any(|p| p.uid == ids[5]));
}

#[test]
fn retirement_plan_installs_the_faceup_duplicate_and_leaves_both_hidden_cards() {
    let mut p = setup(Corp);
    p["corp"]["discard"] = json!(["nico_campaign",{"id":"nico_campaign","faceup":false},{"id":"nico_campaign","faceup":false}]);
    let mut t = play(p, Corp, "retirement_plan");
    let g = t.game.trusted_game();
    let [shown, hidden, other] = [
        g.corp.discard[0].uid,
        g.corp.discard[1].uid,
        g.corp.discard[2].uid,
    ];
    assert!(g.corp.discard[0].faceup);
    assert!(g.corp.discard[1..3].iter().all(|p| !p.faceup));
    let visible = g.uid(shown);
    choose(&mut t, |a| a["card"] == visible);
    let g = t.game.trusted_game();
    assert!(
        g.servers
            .iter()
            .any(|s| s.root.iter().any(|p| p.uid == shown))
    );
    for uid in [hidden, other] {
        assert!(g.corp.discard.iter().any(|p| p.uid == uid));
    }
}

#[test]
fn archives_exposes_identical_offices_one_at_a_time_and_counts_each_score() {
    let mut p = setup(Runner);
    p["corp"]["discard"] = json!([{"id":OFFICE,"faceup":false},{"id":OFFICE,"faceup":false}]);
    let mut t = Table::position(p);
    let agendas = t
        .game
        .trusted_game()
        .corp
        .discard
        .iter()
        .map(|c| c.uid)
        .collect::<Vec<_>>();
    t.step(Action::Run("archives".into()));
    until(&mut t, |t| {
        menu(t).iter().filter(|a| a["id"] == OFFICE).count() == 2
    });
    choose(&mut t, |a| a["id"] == OFFICE);
    for i in 1..=2 {
        let access = &t.last()[1]["accessing"];
        assert_eq!(access["index"], i, "{access}");
        assert_eq!(access["total"], 2);
        t.step(Action::Encounter(RunChoice::Steal));
        assert_eq!(t.last()[1]["runner"]["points"], 2 * i);
    }
    let g = t.game.trusted_game();
    assert!(
        agendas
            .iter()
            .all(|uid| g.runner.scored.iter().any(|a| a.uid == *uid))
    );
}

#[test]
fn information_sifting_can_commit_two_of_five_cards_in_one_request() {
    ruling!(
        [182],
        "Information Sifting accepts an intermediate pile size in one selection"
    );
    let mut p = setup(Runner);
    p["corp"]["hand"] = json!([
        "hedge_fund",
        "hedge_fund",
        "hedge_fund",
        "tithe",
        "palisade"
    ]);
    let mut t = play(p, Runner, "information_sifting");
    until(&mut t, |t| {
        t.game.trusted_game().side == Corp
            && menu(t).iter().filter(|a| a["kind"] == "select").count() == 5
    });
    let mut rejected = t.game.trusted_game().clone();
    let duplicate = rejected.corp.hand[0].uid;
    let generation = rejected.generation;
    let before = rejected.actions();
    assert!(rejected.apply_picks(vec![duplicate, duplicate]).is_err());
    assert_eq!(rejected.generation, generation);
    assert_eq!(rejected.actions(), before);
    assert_eq!(rejected.side, Corp);
    assert!(rejected.selected.is_empty());

    let offers = menu(&t);
    let keys = offers
        .iter()
        .filter(|a| a["kind"] == "select")
        .take(2)
        .map(|a| a["key"].as_str().unwrap())
        .collect();
    group(&mut t, keys);
    let choices = menu(&t);
    assert_eq!(t.game.trusted_game().side, Runner);
    for (pile, count) in [(1, 2), (2, 3)] {
        assert!(
            choices.iter().any(|a| a["labelMessage"]
                == json!({"key":"Pile {0} · {1} cards","args":{"0":pile,"1":count}})),
            "{choices:?}"
        );
    }
}
