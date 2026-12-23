use super::*;

fn server<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == name)
        .unwrap()
}

fn attach(t: &mut Table, host: Uid) {
    t.choose(|a| matches!(a, Action::Install { .. }));
    t.choose(|a|matches!(a,Action::Runner(Choice::Host(uid)|Choice::Pick(uid))|Action::Select(uid) if *uid==host));
    until_action(t);
}

#[test]
fn the_first_virus_receipt_preserves_the_facedown_host_in_its_original_slot_after_a_swap() {
    let mut t = table(
        "runner",
        json!({}),
        json!({"identity":"tao_salonga_telepresence_magician","hand":["botulus","botulus"]}),
        json!([
            {"id":"rd","ice":[{"id":"whitespace","rezzed":false},{"id":"vertigo","rezzed":false}]},
            {"id":"hq","ice":[{"id":"palisade","rezzed":false}]},
            {"id":"remote1","root":["send_a_message"]}
        ]),
    );
    let g = t.game.trusted_game();
    let host = g.server("rd").unwrap().ice[1].uid;
    let other = g.server("hq").unwrap().ice[0].uid;
    let handle = g.uid(host);
    attach(&mut t, host);
    t.step(Action::Run("remote1".into()));
    t.step(Action::Encounter(RunChoice::Steal));
    for _ in 0..16 {
        let g = t.game.trusted_game();
        if g.server("hq").unwrap().ice[0].uid == host && g.piece(host).unwrap().rezzed {
            break;
        }
        let menu = t.game.menu(g.side);
        let pick = [host, other]
            .into_iter()
            .flat_map(|uid| [Action::Select(uid), Action::Runner(Choice::Pick(uid))])
            .chain([Action::Continue, Action::Answer(true)])
            .find(|a| menu.contains(a))
            .unwrap_or_else(|| panic!("{menu:?}"));
        t.apply(pick);
    }
    until_action(&mut t);
    attach(&mut t, host);
    for seat in AUDIENCES {
        let mut installs = Vec::new();
        for frame in &t.frames {
            let v = frame.view(seat);
            for event in v["events"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|e| e["kind"] == "install" && e["id"] == "botulus")
            {
                let initial = installs.is_empty();
                let ice = if initial {
                    &server(&v, "rd")["ice"][1]
                } else {
                    &server(&v, "hq")["ice"][0]
                };
                assert_eq!(event["host"], handle);
                assert_eq!(ice["uid"], handle);
                assert_eq!(
                    ice["id"].as_str(),
                    (!initial || matches!(seat, "corp" | "omni")).then_some("vertigo")
                );
                if initial && matches!(seat, "runner" | "public") {
                    assert!(!v.to_string().to_lowercase().contains("vertigo"));
                }
                installs.push(event["uid"].clone());
            }
        }
        assert_eq!(installs.len(), 2);
        assert_ne!(installs[0], installs[1]);
    }
}
