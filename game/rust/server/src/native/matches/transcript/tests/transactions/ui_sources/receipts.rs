use super::*;

#[test]
fn the_final_payout_identifies_the_trash_and_its_draw_separately_from_the_turn_draw() {
    let mut t = table(
        "runner",
        json!({"deck":["hedge_fund","hedge_fund","hedge_fund"]}),
        json!({}),
        json!([{"id":"remote1","root":[{"id":"nico_campaign","rezzed":true,"counters":{"credit":3}}]}]),
    );
    edit(&mut t, |g| g.runner.clicks = 0);
    t.step(Action::EndTurn);
    for _ in 0..16 {
        if events(&t, "public", "draw").len() == 2 {
            break;
        }
        t.step(Action::Continue);
    }
    let g = t.game.trusted_game();
    assert_eq!(g.corp.hand.len(), 2);
    let cards = g.corp.hand.iter().map(|p| g.handle(p)).collect::<Vec<_>>();
    assert_ne!(cards[0], cards[1]);
    for viewer in AUDIENCES {
        let trash = events(&t, viewer, "trash");
        let draws = events(&t, viewer, "draw");
        assert_eq!(trash.len(), 1, "{viewer} {trash:?}");
        assert_eq!(trash[0]["id"], "nico_campaign");
        assert_eq!(draws.len(), 2, "{viewer} {draws:?}");
        assert_ne!(draws[0]["eventId"], draws[1]["eventId"]);
        assert_eq!(draws[0]["cause"]["id"], "nico_campaign", "{draws:?}");
        assert_ne!(draws[1]["cause"]["id"], "nico_campaign");
        assert_eq!(draws[0]["action"], trash[0]["action"]);
        assert!(trash[0]["at"].as_u64().unwrap() < draws[0]["at"].as_u64().unwrap());
        assert!(draws[0]["at"].as_u64().unwrap() < draws[1]["at"].as_u64().unwrap());
        for (draw, uid) in draws.iter().zip(&cards) {
            assert_eq!(draw["count"], 1);
            if matches!(viewer, "corp" | "omni") {
                assert_eq!(draw["uids"], json!([uid]));
            } else {
                assert!(draw.get("uids").is_none());
            }
        }
    }
}

#[test]
fn spending_then_gaining_under_one_event_keeps_the_destination_on_the_correct_copy() {
    let mut t = table(
        "runner",
        json!({}),
        json!({"hand":["sure_gamble","sure_gamble"],"credits":5}),
        json!([]),
    );
    let first = t.game.trusted_game().runner.hand[0].uid;
    t.choose(|a| matches!(a,Action::Play{uid,..} if *uid==first));
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, 9);
    assert_eq!(g.runner.discard[0].uid, first);
    for viewer in AUDIENCES {
        let plays = events(&t, viewer, "play");
        let moves = events(&t, viewer, "resolve");
        assert_eq!(plays.len(), 1);
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0]["uid"], plays[0]["uid"]);
        assert_eq!(moves[0]["destination"], "discard", "{viewer} {moves:?}");
        assert_eq!(
            moves[0]["cause"]["playEvent"], plays[0]["eventId"],
            "{viewer} {moves:?}"
        );
    }
}

#[test]
fn a_lost_card_surviving_draw_and_recovery_of_the_same_title_have_distinct_private_handles() {
    use trace7_rules::cards::selection::ToGrip;
    let mut t = table(
        "runner",
        json!({}),
        json!({
            "discard":["sure_gamble"],
            "deck":["sure_gamble","sure_gamble"],
            "rig":["daily_casts"]
        }),
        json!([]),
    );
    let copy = t.game.trusted_game().runner.discard[0].uid;
    edit(&mut t, |g| {
        g.effects(
            Runner,
            g.rig[0].uid,
            &[
                Effect::Draw(1),
                Effect::Damage(DamageType::Net, 1),
                Effect::Draw(1),
                Effect::ToGrip(ToGrip::Heap { first_virus: None }),
            ],
        )
        .unwrap();
    });
    t.apply(Action::Continue);
    t.step(Action::Select(copy));
    let g = t.game.trusted_game();
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.hand.len(), 2);
    assert_eq!(g.runner.hand[1].uid, copy);
    let lost = g.handle(&g.runner.discard[0]);
    let drawn = g.handle(&g.runner.hand[0]);
    let recovered = g.handle(&g.runner.hand[1]);
    assert_ne!(lost, drawn);
    assert_ne!(drawn, recovered);
    for seat in AUDIENCES {
        let draws = events(&t, seat, "draw");
        let damage = events(&t, seat, "damage");
        let transfers = events(&t, seat, "recover");
        assert_eq!(draws.len(), 2, "{seat} {draws:?}");
        assert_eq!(damage.len(), 1);
        assert_eq!(transfers.len(), 1);
        let positions =
            [&draws[0], &damage[0], &draws[1], &transfers[0]].map(|v| v["at"].as_u64().unwrap());
        assert!(positions.windows(2).all(|p| p[0] < p[1]), "{positions:?}");
        if matches!(seat, "runner" | "omni") {
            assert_eq!(draws[1]["uids"], json!([drawn]));
            assert_eq!(transfers[0]["handUid"], recovered);
        } else {
            assert!(draws.iter().all(|d| d.get("uids").is_none()));
            assert!(transfers[0].get("handUid").is_none());
        }
    }
}

#[test]
fn two_redeals_and_the_first_mandatory_draw_have_independent_seat_scoped_records() {
    let seed = "opening-hands";
    let mut t = Table::new(fixed_game(seed, "starter"));
    let handles = |g: &Game, seat| {
        g.player(seat)
            .hand
            .iter()
            .map(|p| g.handle(p))
            .collect::<Vec<_>>()
    };
    let prior = SIDES.map(|s| handles(t.game.trusted_game(), s));
    for n in 0..12 {
        if events(&t, "corp", "draw").len() == 3 {
            break;
        }
        t.apply_in(
            if n < 2 {
                Action::Mulligan
            } else {
                Action::Continue
            },
            Binding {
                seed,
                formats: ["starter"; 2],
                ..binding(&t.game)
            },
        );
    }
    let now = SIDES.map(|s| handles(t.game.trusted_game(), s));
    for (old, fresh) in prior.iter().zip(&now) {
        assert!(fresh[..5].iter().all(|h| !old.contains(h)));
    }
    for viewer in AUDIENCES {
        let rows = events(&t, viewer, "draw");
        assert_eq!(rows.len(), 3, "{viewer} {rows:?}");
        for (row, (actor, expected)) in rows.iter().zip([
            ("corp", &now[0][..5]),
            ("runner", &now[1][..5]),
            ("corp", &now[0][5..6]),
        ]) {
            assert_eq!(row["side"], actor);
            assert_eq!(row["count"], expected.len());
            if viewer == actor || viewer == "omni" {
                assert_eq!(row["uids"], json!(expected));
            } else {
                assert!(row.get("uids").is_none());
            }
        }
    }
}

#[test]
fn power_and_trash_breaks_keep_their_own_interface_while_strength_and_counters_change() {
    use crate::native::matches::hints;
    for (power, stages) in [
        (6, &[Some("trash"), None][..]),
        (1, &[None, Some("power")][..]),
    ] {
        let mut t = table(
            "runner",
            json!({}),
            json!({"rig":[{"id":"revolver","counters":{"power":power}}]}),
            json!([{"id":"hq","ice":[{"id":"karuna","rezzed":true}]}]),
        );
        t.step(Action::Run("hq".into()));
        for (i, &blocked) in stages.iter().enumerate() {
            for _ in 0..16 {
                let g = t.game.trusted_game();
                if g.phase_name() == "encounter-ice" && g.side == Runner {
                    break;
                }
                t.apply(Action::Continue);
            }
            if i == 0 && power == 1 {
                choose(&mut t, |a| a["dynamic"] == "pump");
            }
            let g = t.game.trusted_game();
            let uid = g.handle(&g.rig[0]);
            let view = t.game.view(Runner).unwrap();
            let unavailable = hints::explain(&view, g).unwrap_or_default();
            let legal = t.game.menu(Runner);
            let offers = legal.iter().map(|a| view::action(g, a)).collect::<Vec<_>>();
            for (idx, mode) in ["power", "trash"].into_iter().enumerate() {
                let active = offers.iter().find(|a| {
                    a["card"] == uid
                        && ((a["dynamic"] == "auto-pump-and-break" && a["breakMode"] == mode)
                            || (a["abilityMode"] == mode
                                && (a["breakQuote"].is_object() || mode == "trash")))
                });
                let inactive = unavailable[&uid]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|a| a["abilityMode"] == mode);
                assert_eq!(
                    // A valid boosted plan takes precedence over a blocked direct interface.
                    inactive.is_some() && active.is_none(),
                    blocked == Some(mode),
                    "{mode} {blocked:?} {unavailable:?}"
                );
                assert_eq!(
                    active.is_some(),
                    blocked != Some(mode),
                    "{mode} {blocked:?} {offers:?}"
                );
                let entry = active.or(inactive).unwrap();
                if entry["dynamic"] != "auto-pump-and-break" {
                    assert_eq!(entry["abilityOrder"], idx, "{entry}");
                }
            }
            match blocked {
                Some("trash") => choose(&mut t, |a| a["dynamic"] == "pump"),
                None if power > 1 => {}
                None => {
                    let run = g.run.as_ref().unwrap();
                    let ice = g.uid(run.ice.unwrap());
                    let ids = [g.row_handle(run.row_id(0).unwrap())];
                    let i = offers
                        .iter()
                        .position(|a| a["abilityMode"] == "power" && a["breakQuote"].is_object())
                        .unwrap();
                    t.submit(legal[i].clone(), binding(&t.game), Some((&ice, &ids)));
                }
                _ => assert_eq!(g.rig[0].power, 0),
            }
        }
    }
}

#[test]
fn spending_the_last_shared_virus_exposes_the_empty_local_requirement() {
    use crate::native::matches::hints;
    let mut t = table(
        "runner",
        json!({}),
        json!({"rig":["cache",{"id":"hivemind","counters":{"virus":1}}]}),
        json!([]),
    );
    let id = t.game.trusted_game().rig[0].uid;
    let before = t.game.trusted_game().runner.credits;
    choose_card(&mut t, id);
    for _ in 0..8 {
        let g = t.game.trusted_game();
        if g.phase_name() == "action" && g.side == Runner {
            break;
        }
        t.apply(Action::Continue);
    }
    let g = t.game.trusted_game();
    assert_eq!(g.runner.credits, before + 1);
    assert_eq!(g.rig[1].virus, 0);
    let slot = g.uid(id);
    let v = t.game.view(Runner).unwrap();
    let blocked = hints::explain(&v, g).unwrap_or_default();
    assert!(blocked[&slot][0]["reason"].is_object(), "{blocked}");
    assert!(
        v["actions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a["card"] != slot)
    );
}
