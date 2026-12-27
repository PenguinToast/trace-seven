use super::*;

fn contest(deck: &[&str], discard: &[&str], hand: &[&str], scored: &[&str]) -> Table {
    fixture(
        json!({"identity":"the_syndicate_profit_over_principle","credits":5,"hand":hand,"deck":deck,"discard":discard}),
        json!({"identity":"the_catalyst_convention_breaker","credits":5,"scored":scored,"deck":["sure_gamble"]}),
        json!([]),
        "runner",
    )
}

fn awards(t: &Table, seat: usize) -> Vec<Value> {
    rows(t, seat, "events")
        .filter(|e| matches!(e["kind"].as_str(), Some("score" | "steal")))
        .map(|e| json!([e["kind"], e["uid"], e["from"], e["points"]]))
        .collect()
}

fn next_turn(t: &mut Table) {
    while t.game.trusted_game().winner.is_none()
        && t.game
            .trusted_game()
            .player(t.game.trusted_game().active)
            .clicks
            > 0
    {
        t.step(Action::Credit);
    }
    t.step(Action::EndTurn);
    until_action(t);
}

#[test]
fn the_steal_reports_zero_until_the_fourth_turn_but_archives_awards_all_three_immediately() {
    ruling!(
        [424, 425],
        "delayed agenda points do not award an early win"
    );
    const PROJECT: &str = "project_vacheron";
    let mut deck = vec![PROJECT];
    deck.extend(["hedge_fund"; 6]);
    let mut t = contest(&deck, &[], &[], &["offworld_office"; 2]);
    t.step(Action::Run("rd".into()));
    t.step(Action::Encounter(RunChoice::Steal));
    until_action(&mut t);
    let g = t.game.trusted_game();
    let project = g
        .runner
        .scored
        .iter()
        .find(|p| p.id.name() == PROJECT)
        .unwrap();
    let uid = g.uid(project.uid);
    assert_eq!((g.runner.points, project.agenda), (4, 4));
    assert_eq!(awards(&t, 0), [json!(["steal", uid, "rd", 0])]);
    for _ in 0..4 {
        assert_eq!(t.game.trusted_game().winner, None);
        assert_eq!(t.game.trusted_game().runner.points, 4);
        next_turn(&mut t);
        next_turn(&mut t);
    }
    assert_eq!(t.game.trusted_game().winner, Some(Runner));
    assert_eq!(t.game.trusted_game().runner.points, 7);
    let title = view::printed_title(id(PROJECT).unwrap());
    let unit = json!({"key":"{n} agenda counter","args":{"n":1}});
    for side in 0..2 {
        let messages = rows(&t, side, "logMessages")
            .filter(|m| has_message(m, &title) && has_message(m, &unit))
            .collect::<Vec<_>>();
        assert_eq!(messages.len(), 4, "{messages:?}");
        for (message, remaining) in messages.iter().zip((0..4).rev()) {
            assert!(
                has_message(
                    message,
                    &json!({"key":"{counter} ({n} total)","args":{"counter":{"key":"−{0}","args":{"0":unit}},"n":remaining}})
                ),
                "{message:?}"
            );
        }
        assert_eq!(awards(&t, side), [json!(["steal", uid, "rd", 0])]);
    }
    let mut t = contest(&["hedge_fund"], &[PROJECT], &[], &[]);
    t.step(Action::Run("archives".into()));
    t.step(Action::Encounter(RunChoice::Steal));
    until_action(&mut t);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.points, 3);
    let immediate = g.uid(g.runner.scored[0].uid);
    assert_eq!(awards(&t, 1), [json!(["steal", immediate, "archives", 3])]);
    assert!(!rows(&t, 1, "logMessages").any(|m| m.to_string().contains("agenda counter")));
}

#[test]
fn a_declined_steal_keeps_the_optional_click_and_the_print_secret() {
    ruling!(
        [1331],
        "an optional agenda cost preserves the R&D secret on decline"
    );
    let print = "melies_city_luxury_line";
    let mut t = contest(&[print], &[], &[], &[]);
    let mut game = t.game.trusted_game().clone();
    game.runner.clicks = 1;
    for pay in [false, true] {
        trace7_rules::run::start(&mut game, "rd", None, trace7_live::manual::cards::Run::ANY)
            .unwrap();
        game.generation = 0;
        t = Table::new(ManualMatch::opened(game));
        t.step(Action::Encounter(if pay {
            RunChoice::Steal
        } else {
            RunChoice::Leave
        }));
        until_action(&mut t);
        game = t.game.trusted_game().clone();
        if !pay {
            assert!(
                !rows(&t, 0, "logMessages")
                    .any(|m| has_message(m, &view::printed_title(id(print).unwrap())))
            );
            assert!(awards(&t, 0).is_empty());
            assert_eq!(game.runner.clicks, 1);
        }
    }
    assert_eq!((game.runner.clicks, game.runner.points), (0, 3));
}

#[test]
fn reduced_hq_points_are_public_without_disclosing_the_other_copy() {
    let mut t = contest(
        &["hedge_fund"],
        &[],
        &["offworld_office", "let_them_dream"],
        &[],
    );
    let mut g = t.game.trusted_game().clone();
    let hidden = g.uid(g.corp.hand[0].uid);
    let target = g.corp.hand[1].uid;
    trace7_rules::run::start(&mut g, "hq", None, trace7_live::manual::cards::Run::ANY).unwrap();
    g.run.as_mut().unwrap().first_hq = Some(target);
    g.generation = 0;
    t = Table::new(ManualMatch::opened(g));
    t.step(Action::Encounter(RunChoice::Steal));
    until_action(&mut t);
    for side in 0..2 {
        let v = &t.last()[side];
        assert_eq!(v["runner"]["points"], 1);
        assert_eq!(
            awards(&t, side),
            [json!(["steal", v["runner"]["scored"][0]["uid"], "hq", 1])]
        );
        assert!(rows(&t,side,"logMessages").any(|m|has_message(m,&json!({"key":"Runner steals {card}","args":{"card":view::printed_title(id("let_them_dream").unwrap())}}))&&has_message(m,&json!({"key":"{n} point","args":{"n":1}}))));
    }
    assert!(!rows(&t, 1, "events").any(|e| has_message(e, &json!(hidden))));
    assert!(
        !t.last()[1]["corp"]["hand"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["uid"] == hidden)
    );
}

#[test]
fn each_copy_reports_its_actual_remote_and_only_the_nonwinning_score_pays() {
    let mut t = fixture(
        json!({"identity":"the_syndicate_profit_over_principle","credits":5,"scored":["priority_requisition"],"deck":["hedge_fund"]}),
        json!({"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]}),
        json!([{"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":4}}]},{"id":"remote2","root":[{"id":"offworld_office","counters":{"advancement":4}}]}]),
        "corp",
    );
    let copies: Vec<_> = t
        .game
        .trusted_game()
        .servers
        .iter()
        .flat_map(|s| s.root.iter().map(|p| (p.uid, s.id.clone())))
        .collect();
    assert_eq!(copies.len(), 2);
    for (uid, _) in &copies {
        t.step(Action::Score(*uid));
    }
    let g = t.game.trusted_game();
    assert_eq!(g.winner, Some(Corp));
    assert_eq!((g.corp.points, g.corp.credits), (7, 12));
    for side in 0..2 {
        let scored = t.last()[side]["corp"]["scored"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["id"] == "offworld_office")
            .collect::<Vec<_>>();
        assert_eq!(scored.len(), 2);
        assert_ne!(scored[0]["uid"], scored[1]["uid"]);
        assert_eq!(
            awards(&t, side),
            scored
                .iter()
                .zip(&copies)
                .map(|(c, (_, server))| json!(["score", c["uid"], server, 2]))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn eminent_domain_reveals_an_unrezzable_agenda_or_ice_from_either_origin() {
    ruling!(
        [1042, 1043],
        "reveal an unrezzable agenda or ice installed through Eminent Domain"
    );
    let n = id("eminent_domain").unwrap().card().advancement.unwrap();
    for (print, scoring) in [("greenmail", true), ("biawak", false)] {
        let mut t = fixture(
            json!({"identity":"the_syndicate_profit_over_principle","credits":5,"hand":["eminent_domain","biawak"],"deck":["greenmail"]}),
            json!({"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]}),
            json!([{"id":"remote1","root":[{"id":"eminent_domain","counters":{"advancement":n}}]}]),
            "corp",
        );
        let g = t.game.trusted_game();
        let target = g
            .corp
            .deck
            .iter()
            .chain(&g.corp.hand)
            .find(|p| p.id.name() == print)
            .unwrap()
            .uid;
        if scoring {
            let source = g
                .installed()
                .find(|p| p.id.name() == "eminent_domain")
                .unwrap()
                .uid;
            t.step(Action::Score(source));
            t.step(Action::Answer(true));
        } else {
            choose(&mut t, |a| a["kind"] == "expend");
        }
        if t.game.menu(Corp).contains(&Action::Select(target)) {
            t.apply(Action::Select(target));
        }
        if !t.game.trusted_game().installed().any(|p| p.uid == target) {
            let destination = if scoring { "new" } else { "rd" };
            t.choose(|a|matches!(a,Action::Install{uid,server:Some(server),..} if *uid==target&&server==destination));
        }
        until_action(&mut t);
        let p = t
            .game
            .trusted_game()
            .installed()
            .find(|p| p.uid == target)
            .unwrap();
        assert!(!p.rezzed);
        let events = rows(&t, 1, "events")
            .filter(|e| e["kind"] == "reveal" && e["ids"] == json!([print]))
            .collect::<Vec<_>>();
        assert_eq!(
            events.len(),
            1,
            "{print} {:?}",
            rows(&t, 1, "events").collect::<Vec<_>>()
        );
        assert_eq!(events[0]["side"], "corp");
        assert!(rows(&t, 1, "logMessages").any(|m| (has_message(
            m,
            &json!("Corp reveals {card}")
        ) || has_message(
            m,
            &json!("{card} reveals {card2}")
        )) && has_message(
            m,
            &view::printed_title(id(print).unwrap())
        )));
    }
}

#[test]
fn the_greenhouse_facility_and_five_counter_effect_are_corp_only_until_the_flip() {
    use trace7_rules::{Deck, Game, corp_extra::orders::Choice};
    let identity = "reboot_jinteki_biotech_life_imagined";
    let format = "history:reboot-new_normal:";
    let deck = |print: &str, card: &str| Deck {
        identity: id(print).unwrap(),
        copies: vec![id(card).unwrap(); 12],
        format: format.into(),
    };
    let g = Game::new(
        "biotech",
        [
            deck(identity, "ice_wall"),
            deck("the_catalyst_convention_breaker", "sure_gamble"),
        ],
    )
    .unwrap();
    let mut t = Table::new(ManualMatch::opened(g));
    for action in [
        Action::Keep,
        Action::Keep,
        Action::CorpChoice(Choice::Amount(3)),
    ] {
        let mut at = binding(&t.game);
        at.formats = [format; 2];
        at.seed = "biotech";
        t.apply_in(action, at);
    }
    let frame = t.frames.last().unwrap();
    for viewer in ["corp", "runner", "public"] {
        let board = frame.view(viewer);
        let choice = board["choices"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|row| row["id"] == identity);
        if viewer == "corp" {
            let effect = &choice.unwrap()["effectMessage"];
            assert_eq!(effect["key"], "Place {0} advancement counters");
            assert_eq!(effect["args"]["0"], 5);
        } else {
            assert!(choice.is_none());
            assert!(board["corp"]["identity"]["face"].is_null());
        }
    }
}
