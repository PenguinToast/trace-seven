use super::*;

// runTraversal:242
#[test]
fn the_last_counter_commits_a_public_replacement_only_on_acceptance() {
    let mut t = Table::position(position(
        json!([]),
        json!([{"id":"cataloguer","counters":{"power":1}},"stargate"]),
    ));
    let g = t.game.trusted_game();
    let cataloguer = g.rig[0].uid;
    let route = json!({"server":"rd","source":{"id":"cataloguer","uid":g.uid(cataloguer)}});
    let gate = g.uid(g.rig[1].uid);
    activate(&mut t, "stargate");
    t.choose(|a| matches!(a,Action::Encounter(RunChoice::Order(uid))|Action::Select(uid)|Action::Runner(RunnerChoice::Order(uid)) if *uid==cataloguer));
    for seat in BOTH {
        let view = t.frames.last().unwrap().view(seat);
        assert!(view["run"].get("replacement").is_none());
        assert!(events(&t, seat, "replacement").is_empty());
    }
    t.step(Action::Answer(true));
    assert!(
        t.game
            .trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.uid == cataloguer)
    );
    for seat in BOTH {
        let view = t.frames.last().unwrap().view(seat);
        assert_eq!(view["runSource"]["uid"], gate);
        assert_eq!(view["run"]["replacement"], route);
        assert_eq!(
            events(&t, seat, "replacement"),
            std::slice::from_ref(&route)
        );
        assert!(view.get("accessing").is_none());
    }
}

// runTraversal:267
#[test]
fn declining_then_breaching_separately_creates_no_replacement() {
    let mut t = Table::position(position(
        json!([]),
        json!([{"id":"cataloguer","counters":{"power":2}}]),
    ));
    t.step(Action::Run("rd".into()));
    t.step(Action::Answer(false));
    for normal in [true, false] {
        if !normal {
            activate(&mut t, "cataloguer");
        }
        let view = &t.last()[Runner as usize];
        if normal {
            assert_eq!(view["run"]["traversal"]["reached"], true);
        } else {
            assert_eq!(view["run"].get("traversal"), Some(&Value::Null));
        }
        assert_eq!(view["accessing"]["from"], "rd");
        for seat in BOTH {
            assert!(
                t.frames.last().unwrap().view(seat)["run"]
                    .get("replacement")
                    .is_none()
            );
            assert!(events(&t, seat, "replacement").is_empty());
        }
        if normal {
            t.step(Action::Encounter(RunChoice::Leave));
        }
    }
}
