use super::*;
use trace7_rules::corp_extra::orders::Choice as Order;

fn turns(case: &mut Value, repeat: bool) {
    case["corp"]["scored"] = json!([{"id":"proprionegation","counters":{"agenda":1}}]);
    if repeat {
        case["corp"]["scored"]
            .as_array_mut()
            .unwrap()
            .push(json!("sisyphus_protocol"));
    }
}

// runTraversal:171
#[test]
fn returning_to_the_same_server_reapproaches_the_outermost_ice() {
    let mut case = position(
        json!([{"id":"archives","ice":[{"id":"palisade","rezzed":false}]}]),
        json!([]),
    );
    turns(&mut case, false);
    let mut t = Table::position(case);
    let source = t.game.trusted_game().corp.scored[0].uid;
    t.step(Action::Run("archives".into()));
    let mut approaches = 0;
    let mut redirected = false;
    play(&mut t, |t, menu| {
        let g = t.game.trusted_game();
        match (g.side, g.window()) {
            (Corp, Some("approach-ice")) => approaches += 1,
            (Corp, Some("approach-server"))
                if let Some(answer) = menu
                    .iter()
                    .find(|a| matches!(a,Action::Ability{uid,..} if *uid==source)) =>
            {
                assert!(!redirected);
                redirected = true;
                return Some(answer.clone());
            }
            _ => (),
        }
        None
    });
    assert_eq!(approaches, 2);
    assert!(redirected);
    assert_eq!(t.game.trusted_game().piece(source).unwrap().agenda, 0);
    for viewer in ["runner", "corp", "public"] {
        assert_eq!(events(&t, viewer, "start"), [json!({"server":"archives"})]);
        assert_eq!(
            events(&t, viewer, "redirect"),
            [json!({"from":"archives","fromIceAhead":0,"server":"archives","iceAhead":1})]
        );
        assert!(
            t.lines(viewer).iter().any(
                |s| s == "Runner moves to the outermost position of Archives · Proprionegation"
            )
        );
    }
}

// runTraversal:195
#[test]
fn a_forced_reencounter_does_not_change_the_pass_position_or_lose_a_redirect() {
    let mut case = position(
        json!([
            {"id":"rd","ice":[{"id":"palisade","rezzed":false},"tithe"]},
            {"id":"archives","ice":[{"id":"whitespace","rezzed":false},{"id":"whitespace","rezzed":false}]}
        ]),
        json!([]),
    );
    turns(&mut case, true);
    case["corp"]["discard"] = json!([{"id":"offworld_office","faceup":true}]);
    let mut t = Table::position(case);
    let g = t.game.trusted_game();
    let source = g.corp.scored[0].uid;
    let outer = g.uid(g.server("rd").unwrap().ice[1].uid);
    t.step(Action::Run("rd".into()));
    let mut encounters = vec![];
    let mut gaps = vec![];
    let mut reached = false;
    play(&mut t, |t, menu| {
        let g = t.game.trusted_game();
        let r = &t.last()[Runner as usize]["run"];
        let step = &r["traversal"];
        assert_eq!(step, &t.last()[Corp as usize]["run"]["traversal"]);
        let run = g.run.as_ref()?;
        let ahead = step["iceAhead"]
            .as_u64()
            .unwrap_or_else(|| panic!("missing traversal {r:?} {menu:?}"));
        if menu.contains(&Action::Encounter(RunChoice::Steal)) {
            assert_eq!(r["server"], "archives");
            assert_eq!(step, &json!({"iceAhead":0,"reached":true}));
            assert_eq!(
                events(t, "runner", "outcome"),
                [json!({"kind":"success","server":"archives","iceAhead":0})]
            );
            reached = true;
        } else if !reached && !run.successful {
            assert_eq!(step["reached"], false);
        }
        if g.window() == Some("encounter-ice") && g.side == Runner {
            assert_eq!(r["ice"], outer);
            encounters.push((r["server"].as_str().unwrap().to_owned(), ahead));
        }
        if g.side == Runner && matches!(g.window(), Some("movement" | "inward")) {
            gaps.push(ahead);
        }
        menu.iter()
            .find(|a| {
                matches!(a, Action::CorpChoice(Order::Pay(1)))
                    || (encounters.len() == 2
                        && g.window() == Some("encounter-ice")
                        && matches!(a,Action::Ability{uid,..} if *uid==source))
            })
            .cloned()
    });
    assert_eq!(
        encounters,
        [("rd".into(), 2), ("rd".into(), 1), ("archives".into(), 2)]
    );
    assert_eq!(
        events(&t, "runner", "redirect"),
        [json!({"from":"rd","fromIceAhead":1,"server":"archives","iceAhead":2})]
    );
    assert_eq!(
        t.lines("runner")
            .iter()
            .filter(|s| s.starts_with("Encounter ") || s.starts_with("Run redirected"))
            .cloned()
            .collect::<Vec<_>>(),
        [
            "Encounter Tithe",
            "Encounter Tithe · Sisyphus Protocol",
            "Run redirected to Archives · Proprionegation"
        ]
    );
    assert_eq!(gaps, [1, 1, 0]);
    assert!(reached);
    assert!(t.game.trusted_game().run.is_none());
    assert_eq!(events(&t, "runner", "start"), [json!({"server":"rd"})]);
}
