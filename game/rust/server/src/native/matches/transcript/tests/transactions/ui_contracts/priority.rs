use super::*;

fn encounter(t: &mut Table, server: &str) {
    t.step(Action::Run(server.into()));
    until(t, |t| {
        let g = t.game.trusted_game();
        g.side == Runner && g.phase_name() == "encounter-ice"
    });
}

#[test]
fn the_runner_can_break_pass_and_jack_out_without_disclosing_an_inner_ice() {
    for inner in [None, Some(false), Some(true)] {
        let mut data = setup(Runner);
        let mut ice = vec![];
        if let Some(visible) = inner {
            ice.push(json!({"id":"diviner","rezzed":visible}));
        }
        ice.push(json!("palisade"));
        data["servers"] = json!([{"id":"hq","ice":ice}]);
        data["rig"] = json!(["cleaver"]);
        let mut t = Table::position(data);
        encounter(&mut t, "hq");
        let passing = &t.last()[1]["run"]["ice"];
        assert!(passing.is_string());
        let passing = passing.clone();
        choose(&mut t, |a| a["kind"] == "dynamic-ability");
        until(&mut t, |t| t.game.trusted_game().phase_name() == "movement");
        assert_eq!(t.last()[1]["run"]["ice"], passing);
        if let Some(visible) = inner {
            for (i, v) in t.last().iter().enumerate() {
                let ice = &v["servers"][0]["ice"];
                assert_eq!(ice[1]["uid"], passing);
                assert_eq!(ice[1]["id"], "palisade");
                assert_eq!(ice[0]["id"] == "diviner", i == 0 || visible);
            }
        }
        choose(&mut t, |a| a["kind"] == "jack-out");
        until(&mut t, |t| t.game.trusted_game().run.is_none());
        assert!(t.last().iter().all(|v| v.get("run").is_none()));
    }
}

#[test]
fn continuing_after_the_toll_is_a_deliberate_damage_choice() {
    let mut data = setup(Runner);
    data["runner"]["hand"] = json!(["sure_gamble", "sure_gamble", "diesel", "diesel", "diesel"]);
    data["servers"] = json!([{"id":"rd","ice":["lionsmane"]}]);
    let mut t = Table::position(data);
    encounter(&mut t, "rd");
    choose(&mut t, |a| a["mode"] == "pay");
    until(&mut t, |t| {
        menu(t).iter().any(|a| a["pickPurpose"] == "jackOut")
    });
    let options = menu(&t);
    assert_eq!(options.len(), 2);
    assert!(
        options
            .iter()
            .all(|a| a["pickPurpose"] == "jackOut" && a["kind"] != "continue")
    );
    let hand = t.game.trusted_game().runner.hand.len();
    choose(&mut t, |a| a["answer"] == false);
    assert_eq!(t.game.trusted_game().runner.hand.len(), hand - 2);
}

#[test]
fn a_second_wetwork_refit_inserts_the_first_row_without_exposing_grant_ids() {
    let check = |t: &Table, previous: Value, removed: usize, added: usize| {
        for seat in ["corp", "runner", "public", "omni"] {
            let view = t.frames.last().unwrap().view(seat);
            let change = cards(&view["statChanges"])
                .iter()
                .find(|c| c["stat"] == "subroutines")
                .unwrap();
            assert_eq!(change["previousRows"], previous, "{seat}: {change}");
            assert_eq!(
                &cards(&change["to"])[added..],
                &cards(&change["from"])[removed..]
            );
        }
    };
    let mut data = setup(Runner);
    data["active"] = "corp".into();
    data["clicks"] = 3.into();
    data["corp"]["hand"] = json!(["wetwork_refit", "wetwork_refit"]);
    data["runner"]["hand"] = json!(["hush"]);
    data["servers"] = json!([{"id":"hq","ice":[
        {"id":"eli_1_0","rezzed":true}, {"id":"viktor_1_0","rezzed":true}
    ]}]);
    let mut t = Table::position(data);
    for previous in [json!([null, 0, 1]), json!([null, 0, 1, 2])] {
        choose(&mut t, |a| {
            a["kind"] == "play" && a["id"] == "wetwork_refit"
        });
        choose(&mut t, |a| a["id"] == "eli_1_0");
        check(&t, previous, 0, 1);
    }
    t.step(Action::Credit);
    t.step(Action::EndTurn);
    choose(&mut t, |a| a["id"] == "hush");
    choose(&mut t, |a| a["id"] == "eli_1_0");
    check(&t, json!([2, 3]), 2, 0);
}

#[test]
fn the_encounter_row_survives_the_pass_and_matches_its_replacement_in_the_cascade() {
    use trace7_rules::runner::Choice;
    for bankhar in [true, false] {
        let mut data = setup(Runner);
        data["servers"] = json!([{"id":"hq","ice":["palisade"]}]);
        data["rig"] = if bankhar {
            json!(["tsakhia_bankhar_gantulga"])
        } else {
            json!(["banner"])
        };
        if bankhar {
            data["active"] = "corp".into();
            data["clicks"] = 1.into();
            // Both snapshots must show the ice to disclose the edit.
            data["servers"][0]["ice"][0] = json!({"id":"palisade","rezzed":true});
        }
        let mut t = Table::position(data);
        if bankhar {
            t.step(Action::Credit);
            t.step(Action::EndTurn);
            t.step(Action::Runner(Choice::Assign(Some("hq".into()))));
        }
        encounter(&mut t, "hq");
        if !bankhar {
            let g = t.game.trusted_game();
            let id = g.uid(g.rig[0].uid);
            choose(&mut t, |a| a["card"] == id);
        }
        let row = t.last()[1]["servers"][0]["ice"][0]["subs"][0].clone();
        assert_eq!(row, t.last()[0]["servers"][0]["ice"][0]["subs"][0]);
        assert!(row.get("labelMessage").is_some(), "{row}");
        assert!(row["subEffect"].get("end").is_none(), "{row}");
        if bankhar {
            assert_eq!(row["subEffect"]["damage"], 1);
            // A rewrite keeps the printed row, even when its instruction changes.
            let changed = t
                .frames
                .iter()
                .flat_map(|frame| cards(&frame.seats[1]["statChanges"]))
                .find(|c| c["stat"] == "subroutines")
                .unwrap();
            assert_eq!(changed["previousRows"], json!([0]));
            assert_ne!(changed["from"], changed["to"]);
        }
        let hand = t.game.trusted_game().runner.hand.len();
        until(&mut t, |t| t.game.trusted_game().phase_name() == "movement");
        for view in t.last() {
            assert_eq!(
                view["cascades"][0]["rows"][0]["labelMessage"],
                row["labelMessage"]
            );
            assert!(view.get("choices").is_none());
        }
        assert_eq!(
            t.game.trusted_game().runner.hand.len(),
            hand - usize::from(bankhar)
        );
    }
}
