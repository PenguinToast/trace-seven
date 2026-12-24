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

#[test]
fn cataloguer_trash_payment_replays_without_identifying_a_private_rd_access() {
    use crate::native::matches::playback;

    let mut start = position(
        json!([]),
        json!([{"id":"cataloguer","counters":{"power":2}}]),
    );
    start["corp"]["deck"] = json!(["nico_campaign", "hedge_fund"]);
    let mut t = Table::position(start);
    t.step(Action::Run("rd".into()));
    t.step(Action::Answer(false));
    t.step(Action::Encounter(RunChoice::Leave));
    activate(&mut t, "cataloguer");
    t.step(Action::Encounter(RunChoice::Trash(2)));
    for seat in ALL {
        let v = t.frames.last().unwrap().view(seat);
        let mut replay = playback::compact(v.clone()).unwrap();
        playback::messages::expand(&mut replay).unwrap();
        for key in ["logMessages", "events", "resources"] {
            assert_eq!(replay[key], v[key], "{seat} {key}");
        }
        let debit = &v["resources"][0];
        let payment = super::super::ledger::owner(&v, debit);
        assert_eq!(payment["type"], "payment");
        assert_eq!(debit["amount"], -2);
        if matches!(seat, "corp" | "public") {
            assert_eq!(payment["cause"], json!({"kind":"hidden"}));
            assert!(payment.get("action").is_none(), "{seat} {payment}");
            assert!(debit.get("sourceId").is_none());
            assert!(debit.get("action").is_none());
        } else {
            assert_eq!(
                payment["cause"],
                json!({"kind":"card","id":"nico_campaign"})
            );
            assert_eq!(debit["sourceId"], "nico_campaign");
            assert_eq!(payment["action"]["id"], "cataloguer");
        }
    }
}
