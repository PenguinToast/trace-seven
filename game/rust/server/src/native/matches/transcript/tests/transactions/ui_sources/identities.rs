use super::*;

#[test]
fn reminders_receive_every_public_identity_face_but_only_owners_get_button_terms() {
    let t = table("corp", json!({}), json!({}), json!([]));
    for print in
        trace7_catalog::prints().filter(|id| id.card().kind == trace7_rules::Kind::Identity)
    {
        let owner = print.card().side;
        let side = if owner == Corp { "corp" } else { "runner" };
        for face in 0..=print.card().faces.len() {
            let mut g = t.game.trusted_game().clone();
            let id = &mut g.player_mut(owner).identity;
            id.id = print;
            id.face = face as u8;
            let m = ManualMatch::opened(g);
            for seat in SIDES {
                let view = board::view(&m, seat);
                let p = &view[side]["identity"];
                assert_eq!(p["id"], print.name(), "{print:?} {face} {seat:?}");
                assert_eq!(p["face"].as_u64().unwrap_or(0), face as u64);
                if face > 0 {
                    assert_eq!(p["title"], print.card().faces[face - 1].title);
                }
                if seat != owner {
                    assert!(view[side].get("identityAbility").is_none());
                }
            }
        }
    }
}

#[test]
fn the_first_advance_pays_the_identity_and_keeps_the_target_facedown() {
    let identity = "weyland_consortium_built_to_last";
    let mut t = table(
        "corp",
        json!({"identity":identity}),
        json!({}),
        json!([{"id":"remote1","root":["offworld_office"]}]),
    );
    let uid = t.game.trusted_game().server("remote1").unwrap().root[0].uid;
    t.step(Action::Advance(uid));
    let after_first = t.frames.len();
    t.step(Action::Advance(uid));
    for viewer in AUDIENCES {
        let mut credits = vec![];
        for (i, frame) in t.frames.iter().enumerate() {
            let v = frame.view(viewer);
            if matches!(viewer, "runner" | "public") {
                assert!(!v["events"].to_string().contains("offworld_office"));
            }
            for change in v["resources"].as_array().into_iter().flatten() {
                if change["identity"] == identity {
                    assert!(i < after_first);
                    credits.push(change["amount"].clone());
                }
            }
        }
        assert_eq!(credits, [json!(2)], "{viewer}");
    }
}

#[test]
fn vic_attributes_a_draw_and_only_actual_tag_removal_separately_from_payment() {
    let identity = "virtual_intelligence_p_i_you_can_call_me_vic";
    for tags in [0, 1] {
        let mut t = table(
            "runner",
            json!({}),
            json!({"identity":identity,"tags":tags}),
            json!([]),
        );
        let id = t.game.trusted_game().runner.identity.uid;
        t.choose(|a| matches!(a,Action::Ability{uid,..} if *uid==id));
        until_action(&mut t);
        assert_eq!(t.game.trusted_game().runner.tags, 0);
        for (i, viewer) in ["corp", "runner"].into_iter().enumerate() {
            let draw = events(&t, viewer, "draw");
            assert_eq!(draw.len(), 1);
            assert_eq!(draw[0]["count"], 1);
            assert_eq!(draw[0]["source"], identity);
            let changes = rows(&t, i, "resources").collect::<Vec<_>>();
            let cost = changes.iter().find(|r| r["reason"] == "paid").unwrap();
            assert_eq!(cost["amount"], -1);
            let removals = changes
                .iter()
                .filter(|r| r["kind"] == "tags" && r["identity"] == identity && r["amount"] == -1)
                .count();
            assert_eq!(removals, tags, "{changes:?}");
            assert!(t.lines(viewer).contains(&format!(
                "runner draws 1 card · {}",
                trace7_rules::id(identity).unwrap().card().title
            )));
        }
    }
}

#[test]
fn precision_design_recovery_links_only_the_authorized_archive_face_and_private_new_handle() {
    let identity = "haas_bioroid_precision_design";
    for choice in ["decline", "faceup", "facedown"] {
        let mut t = table(
            "corp",
            json!({"identity":identity,"discard":["hedge_fund"]}),
            json!({"identity":"virtual_intelligence_p_i_you_can_call_me_vic"}),
            json!([{"id":"remote1","root":[{"id":"project_ingatan","counters":{"advancement":4}}]}]),
        );
        edit(&mut t, |g| g.corp.discard[0].faceup = choice == "faceup");
        let g = t.game.trusted_game();
        let archive = g.corp.discard[0].uid;
        let prior = g.uid(archive);
        let source = g.uid(g.corp.identity.uid);
        let project = g.server("remote1").unwrap().root[0].uid;
        t.step(Action::Score(project));
        if choice == "decline" {
            t.choose(|a| {
                matches!(
                    a,
                    Action::Answer(false)
                        | Action::CorpChoice(trace7_rules::corp_extra::orders::Choice::Decline)
                )
            });
        } else {
            if t.game.menu(Corp).contains(&Action::Answer(true)) {
                t.apply(Action::Answer(true));
            }
            if !t.game.trusted_game().corp.discard.is_empty() {
                choose_card(&mut t, archive);
            }
        }
        until_action(&mut t);
        for seat in AUDIENCES {
            let returns = events(&t, seat, "recover");
            assert_eq!(
                returns.len(),
                usize::from(choice != "decline"),
                "{seat} {choice} {:?}",
                t.lines(seat)
            );
            if choice == "decline" {
                continue;
            }
            let e = &returns[0];
            assert_eq!(e["side"], "corp");
            assert_eq!(e["source"], identity);
            assert_eq!(
                e["cause"],
                json!({"kind":"card","id":identity,"uid":source})
            );
            assert_eq!(e["action"]["kind"], "ability");
            assert_eq!(e["action"]["uid"], source);
            let owns = matches!(seat, "corp" | "omni");
            let new = t.game.trusted_game().uid(archive);
            assert_ne!(new, prior);
            assert_eq!(e["handUid"].as_str(), owns.then_some(new.as_str()));
            let title = if owns || choice == "faceup" {
                "Hedge Fund"
            } else {
                "a facedown card"
            };
            let raw = format!(
                "{} · Returned {title} from Archives to HQ",
                trace7_rules::id(identity).unwrap().card().title
            );
            let v = t
                .frames
                .iter()
                .map(|f| f.view(seat))
                .find(|v| {
                    v["events"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|p| p["eventId"] == e["eventId"])
                })
                .unwrap();
            if seat == "runner" {
                assert!(v["runner"]["identityAbility"].is_object());
                assert!(v["corp"].get("identityAbility").is_none());
            }
            let lines = v["logMessages"].as_array().unwrap();
            let line = lines
                .iter()
                .find(|line| line["raw"] == raw)
                .unwrap_or_else(|| panic!("{seat} expected {raw} in {lines:?}"));
            assert_eq!(line["action"], e["action"]);
            assert_eq!(
                e["at"],
                v["logCount"].as_u64().unwrap() - lines.len() as u64 + 1
            );
        }
    }
}

#[test]
fn editorial_search_links_the_piles_without_a_private_slot_and_has_a_distinct_decline() {
    let identity = "editorial_division_ad_nihilum";
    for search in [true, false] {
        let mut t = table(
            "corp",
            json!({"identity":identity,"deck":["public_trail","hedge_fund"]}),
            json!({}),
            json!([]),
        );
        edit(&mut t, |g| {
            g.begin_recording();
            g.effects(Corp, g.corp.identity.uid, &[Effect::BadPublicity(1)])
                .unwrap();
        });
        let target = t.game.trusted_game().corp.deck[0].uid;
        t.apply(Action::Continue);
        t.step(Action::Answer(search));
        if search && t.game.trusted_game().corp.hand.is_empty() {
            choose_card(&mut t, target);
        }
        until_action(&mut t);
        assert_eq!(t.game.trusted_game().corp.hand.len(), usize::from(search));
        for seat in AUDIENCES {
            let transfer = events(&t, seat, "transfer");
            assert_eq!(
                transfer.len(),
                usize::from(search),
                "{seat} {:?}",
                t.lines(seat)
            );
            if search {
                let e = &transfer[0];
                assert_eq!(e["source"], identity);
                assert_eq!(e["from"], "deck");
                assert_eq!(e["destination"], "hand");
                if matches!(seat, "public" | "runner") {
                    assert!(e.get("handUid").is_none());
                }
            }
        }
    }
}

#[test]
fn esa_owns_the_sabotage_after_drawing_and_waiting_for_the_corp() {
    let identity = "esa_afontov_eco_insurrectionist";
    let mut t = table(
        "corp",
        json!({"hand":["ice_wall"],"deck":["hedge_fund","hedge_fund"]}),
        json!({"identity":identity,"hand":["mayfly"]}),
        json!([]),
    );
    edit(&mut t, |g| {
        g.begin_recording();
        g.effects(
            Corp,
            g.corp.identity.uid,
            &[Effect::Damage(DamageType::Core, 1)],
        )
        .unwrap();
    });
    t.apply(Action::Continue);
    t.step(Action::Runner(Choice::Resource(
        trace7_rules::runner::resource::Choice::Accept,
    )));
    assert_eq!(t.game.trusted_game().side, Corp);
    assert!(events(&t, "public", "sabotage").is_empty());
    let pick = t.game.menu(Corp)[0].clone();
    t.apply(pick);
    until_action(&mut t);
    for seat in AUDIENCES {
        let effect = events(&t, seat, "sabotage");
        assert_eq!(effect.len(), 1);
        assert_eq!(effect[0]["source"], identity);
        assert_eq!(
            effect[0]["hq"].as_u64().unwrap() + effect[0]["rd"].as_u64().unwrap(),
            2
        );
        let draw = events(&t, seat, "draw");
        assert_eq!(draw[0]["source"], identity);
        assert_eq!(draw[0]["action"], effect[0]["action"]);
        if matches!(seat, "runner" | "public") {
            assert!(effect[0].get("ids").is_none());
        }
    }
}

#[test]
fn flipping_earth_station_attributes_the_six_credit_toll_to_the_corp_identity() {
    let identity = "earth_station_sea_headquarters";
    let mut t = table(
        "corp",
        json!({"identity":identity}),
        json!({}),
        json!([{"id":"remote1","root":["nico_campaign"]}]),
    );
    let source = t.game.trusted_game().corp.identity.uid;
    t.choose(|a| matches!(a,Action::Ability{uid,..} if *uid==source));
    assert_eq!(t.last()[1]["corp"]["identity"]["face"], 1);
    while t.game.trusted_game().corp.clicks > 0 {
        t.step(Action::Credit);
    }
    t.step(Action::EndTurn);
    t.step(Action::Run("remote1".to_owned()));
    for side in 0..2 {
        let toll = rows(&t, side, "resources")
            .find(|row| row["amount"] == -6)
            .unwrap();
        assert_eq!(toll["side"], "runner");
        assert_eq!(toll["identity"], identity);
    }
}

#[test]
fn a_nested_install_names_the_public_identity_and_a_new_hidden_slot_only_once() {
    let identity = "poetri_luxury_brands_all_the_rage";
    let mut t = table(
        "corp",
        json!({"identity":identity,"deck":["hedge_fund","nico_campaign","palisade"],"hand":["spin_doctor"]}),
        json!({}),
        json!([{"id":"remote1","root":[{"id":"global_food_initiative","counters":{"advancement":6}}]}]),
    );
    let g = t.game.trusted_game();
    let target = g.corp.deck[1].uid;
    let project = g.server("remote1").unwrap().root[0].uid;
    t.step(Action::Score(project));
    for _ in 0..14 {
        let g = t.game.trusted_game();
        if g.installed().any(|p| p.uid == target) {
            break;
        }
        let menu = t.game.menu(g.side);
        let choice = menu
            .iter()
            .find(|a| {
                **a == Action::Select(target)
                    || matches!(a,Action::Install{uid,server:Some(s),..} if *uid==target&&s=="new")
            })
            .or_else(|| {
                menu.iter()
                    .find(|a| matches!(a, Action::Answer(true) | Action::Continue))
            })
            .unwrap_or_else(|| panic!("{menu:?}"))
            .clone();
        t.apply(choice);
    }
    until_action(&mut t);
    let installed = t.game.trusted_game().uid(target);
    t.choose(|a| matches!(a,Action::Install{server:Some(s),..} if s=="new"));
    for seat in ["runner", "public"] {
        let rows = events(&t, seat, "install");
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert_eq!(rows[0]["source"], identity);
        assert_eq!(rows[0]["uid"], installed);
        assert!(rows[1].get("source").is_none());
        for event in rows {
            assert!(event.get("id").is_none());
        }
    }
}
