//! Public replay facts are identical to the live projection after an
//! authenticated restart. Never use current card positions to identify
//! historical hand and pile movements.
use super::piles::witnessed;
use super::*;
use trace7_live::manual::{Location, Rule};

const SEATS: [&str; 4] = ["corp", "runner", "public", "omni"];
fn opening(p: Value, edit: impl FnOnce(&mut trace7_rules::Game)) -> Table {
    let mut g = Table::position(p).game.trusted_game().clone();
    edit(&mut g);
    Table::new(ManualMatch::opened(g))
}
fn play(t: &mut Table) {
    t.choose(|a| matches!(a, Action::Play { .. }));
}

#[test]
fn an_offset_addition_to_score_does_not_change_the_actual_score_count_or_points_awarded() {
    let mut p = setup(Corp);
    p["servers"] = json!([{"id":"remote1","root":[{"id":OFFICE,"counters":{"advancement":4}}]}]);
    p["rig"] = json!(["word_on_the_street"]);
    let mut t = opening(p, |g| {
        let turn = g.serial;
        g.server_mut("remote1").unwrap().root[0].installed = turn;
    });
    t.smart();
    t.choose(|a| matches!(a, Action::Score(_)));
    let g = t.game.trusted_game();
    assert!(g.this_turn.scored);
    assert_eq!(g.this_turn.scored_points, 2);
    assert_eq!(g.corp.points, 1);
    for seat in SEATS {
        let score = witnessed(&t, seat, "score");
        let offsets = witnessed(&t, seat, "addToScore");
        assert_eq!(offsets.len(), 1);
        assert_eq!(offsets[0]["id"], "word_on_the_street");
        assert_eq!(offsets[0]["points"], -1);
        assert_eq!(score.len(), 1);
        assert_eq!(score[0]["id"], OFFICE);
        assert_eq!(score[0]["points"], 2);
        let v = t.frames.last().unwrap().view(seat);
        assert_eq!(v["corp"]["points"], 1);
        assert!(
            cards(&v["resources"])
                .iter()
                .any(|r| r["sourceId"] == OFFICE && r["amount"] == 7)
        );
    }
}

#[test]
fn a_negative_award_exposes_its_original_rd_location_without_recording_a_steal() {
    let mut p = setup(Runner);
    let trap = "nightmare_archive";
    p["corp"]["deck"] = json!([trap]);
    let mut t = Table::position(p);
    assert!(!board::view(&t.game, Runner).to_string().contains(trap));
    t.step(Action::Run("rd".into()));
    until(&mut t, |t| {
        let g = t.game.trusted_game();
        !t.game.menu(g.side).contains(&Action::Continue)
    });
    let first = t.game.menu(Runner)[0].clone();
    t.apply(first);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.points, -1);
    assert!(!g.this_turn.stole);
    let scored = g.handle(&g.runner.scored[0]);
    for seat in SEATS {
        let awards = witnessed(&t, seat, "addToScore");
        assert_eq!(awards.len(), 1);
        let e = &awards[0];
        assert_eq!(e["id"], trap);
        assert_eq!(e["from"], "rd");
        assert_eq!(e["uid"], scored);
        assert_eq!(e["points"], -1);
        assert!(witnessed(&t, seat, "steal").is_empty());
    }
}

#[test]
fn an_artist_activation_uses_only_the_first_public_limit() {
    let mut p = setup(Runner);
    p["rig"] = json!(["the_artist"]);
    let mut t = Table::position(p);
    let limits = |v: &Value| {
        cards(&v["rig"][0]["turnLimits"])
            .iter()
            .map(|r| r["used"].as_bool().unwrap())
            .collect::<Vec<_>>()
    };
    for seat in SIDES {
        assert_eq!(limits(&board::view(&t.game, seat)), [false, false]);
    }
    t.choose(|a| matches!(a, Action::Ability { .. }));
    for seat in t.last() {
        assert_eq!(limits(seat), [true, false]);
    }
}

#[test]
fn the_temporary_identity_suppression_remains_during_the_optional_shuffle_after_the_run() {
    let mut p = setup(Runner);
    p["corp"]["identity"] = "haas_bioroid_precision_design".into();
    p["runner"]["identity"] = "virtual_intelligence_p_i_you_can_call_me_vic".into();
    p["runner"]["hand"] = json!(["direct_access"]);
    p["servers"] = json!([{"id":"hq","ice":["palisade"]}]);
    let mut t = Table::position(p);
    let g = t.game.trusted_game();
    let identity = g.handle(&g.corp.identity);
    let verify = |v: &Value, suppressed: bool| {
        for side in ["corp", "runner"] {
            let card = &v[side]["identity"];
            if suppressed {
                assert_eq!(
                    card["suppressed"],
                    json!({"source":"direct_access","until":"event"})
                );
            } else {
                assert!(card.get("suppressed").is_none());
            }
        }
        assert_eq!(v["corp"]["handSize"], if suppressed { 5 } else { 6 });
        assert_eq!(
            cards(&v["corp"]["handSizeSources"])
                .iter()
                .any(|p| p["uid"] == identity
                    && p["id"] == "haas_bioroid_precision_design"
                    && p["amount"] == 1),
            !suppressed
        );
    };
    for side in SIDES {
        verify(&board::view(&t.game, side), false);
    }
    let check = |t: &Table, suppressed| {
        for v in t.last() {
            verify(v, suppressed);
        }
    };
    play(&mut t);
    check(&t, true);
    choose(&mut t, |a| a["mode"] == "hq");
    check(&t, true);
    until(&mut t, |t| t.game.trusted_game().run.is_none());
    assert!(t.last().iter().all(|v| v.get("run").is_none()));
    check(&t, true);
    t.step(Action::Answer(true));
    check(&t, false);
}

#[test]
fn hidden_and_faceup_rd_losses_retain_their_original_orientation_after_another_reveal() {
    let mut p = setup(Runner);
    p["corp"]["deck"] = json!(["nico_campaign", "palisade", "palisade"]);
    let t = Table::position(p);
    let mut g = t.game.trusted_game().clone();
    let entries = g.corp.deck.iter().enumerate().map(|(index, p)| {
        (
            Cause::Rule(Rule::Setup),
            Fact::Trash {
                card: Source::from(p),
                from: Location::Deck,
                by: Some(Runner),
                faceup: index != 0,
                prevented_draw: false,
                payment: None,
                into_deck: false,
            },
        )
    });
    let journal = gain_audit::journal(entries);
    // The current pile is already faceup when the previous losses are projected.
    for mut p in g.corp.deck.drain(..) {
        p.faceup = true;
        g.corp.discard.push(p);
    }
    let v = gain_audit::project(&t, g, &journal);
    for seat in SEATS {
        let view = v.view(seat);
        let rows = cards(&view["events"]);
        assert_eq!(rows.len(), 3);
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row["kind"], "trash");
            assert_eq!(row["zone"], "deck");
            assert!(row.get("uid").is_none());
            if matches!(seat, "corp" | "omni") {
                assert_eq!(row["facedown"], i == 0, "{row}");
            } else {
                assert!(row.get("facedown").is_none(), "{seat}: {row}");
            }
            if i != 0 {
                assert_eq!(row["id"], "palisade");
            } else if matches!(seat, "runner" | "public") {
                assert!(row.get("id").is_none(), "{row}");
            } else {
                assert_eq!(row["id"], "nico_campaign");
            }
        }
    }
}

#[test]
fn sabotage_projects_the_actual_hq_rd_split_once_and_keeps_both_duplicate_prints_private() {
    let mut p = setup(Runner);
    p["corp"]["deck"] = json!(["palisade", "nico_campaign"]);
    p["corp"]["hand"] = json!(["nico_campaign"]);
    let t = Table::position(p);
    let mut g = t.game.trusted_game().clone();
    let mut trash = std::mem::take(&mut g.corp.hand);
    trash.append(&mut g.corp.deck);
    let cards_lost = trash.iter().map(|p| p.id).collect();
    g.corp.discard = trash;
    let history = gain_audit::journal([(
        Cause::Rule(Rule::Setup),
        Fact::Sabotage {
            source: None,
            hq: 1,
            cards: cards_lost,
        },
    )]);
    let v = gain_audit::project(&t, g, &history);
    for seat in SEATS {
        let view = v.view(seat);
        let events = cards(&view["events"]);
        assert_eq!(events.len(), 1);
        let e = &events[0];
        assert_eq!(e["kind"], "sabotage");
        assert_eq!(e["hq"], 1);
        assert_eq!(e["rd"], 2);
        if matches!(seat, "corp" | "omni") {
            assert_eq!(
                e["ids"],
                json!(["nico_campaign", "palisade", "nico_campaign"])
            );
        } else {
            assert!(e.get("ids").is_none());
        }
    }
}

#[test]
fn a_random_rez_payment_keeps_the_hq_copy_private_in_restored_history() {
    let mut p = setup(Runner);
    p["runner"]["hand"] = json!(["hacktivist_meeting"]);
    p["corp"]["hand"] = json!(["bellona"]);
    p["servers"] = json!([{"id":"remote1","root":[{"id":"pad_campaign","rezzed":false}]}]);
    let mut t = Table::position(p);
    play(&mut t);
    t.step(Action::Run("hq".into()));
    t.choose(|a| matches!(a, Action::Rez { .. }));

    for seat in SEATS {
        let payments = witnessed(&t, seat, "trash");
        assert_eq!(payments.len(), 1);
        let paid = &payments[0];
        assert_eq!(paid["zone"], "hand");
        let v = t.frames.last().unwrap().view(seat);
        if matches!(seat, "corp" | "omni") {
            assert_eq!(v["corp"]["discard"][0]["id"], "bellona");
        } else {
            assert!(paid.get("id").is_none() && paid.get("uid").is_none());
            assert!(!v.to_string().contains("bellona"), "{seat}");
        }
    }
}

#[test]
fn a_shuffle_from_hq_links_the_original_play_but_never_identifies_either_hidden_card() {
    let mut p = setup(Corp);
    p["corp"]["hand"] = json!(["sprint", "bellona", OFFICE]);
    let mut t = Table::position(p);
    let g = t.game.trusted_game();
    let uid = g.handle(&g.corp.hand[0]);
    let selections = [g.corp.hand[1].uid, g.corp.hand[2].uid];
    play(&mut t);
    for uid in selections {
        t.step(Action::Select(uid));
    }
    for viewer in ["runner", "public"] {
        let played = witnessed(&t, viewer, "play");
        let shuffles = witnessed(&t, viewer, "shuffle");
        assert_eq!(shuffles.len(), 1);
        let e = &shuffles[0];
        assert_eq!(played[0]["action"]["uid"], uid);
        assert_eq!(e["action"], played[0]["action"]);
        assert_eq!(e["source"], "sprint");
        assert_eq!(e["from"], "hand");
        assert_eq!(e["count"], 2);
        assert!(e.get("ids").is_none());
        assert!(!e.to_string().contains("bellona"));
    }
}

#[test]
fn returning_a_program_after_the_first_f2p_subroutine_names_only_its_new_private_copy() {
    let mut p = setup(Runner);
    p["servers"] = json!([{"id":"hq","ice":["f2p"]}]);
    p["runner"]["hand"] = json!(["conduit"]);
    p["rig"] = json!(["conduit"]);
    let mut t = Table::position(p);
    let g = t.game.trusted_game();
    let original = g.handle(&g.rig[0]);
    let twin = g.handle(&g.runner.hand[0]);
    let selected = g.rig[0].uid;
    t.step(Action::Run("hq".into()));
    // The only eligible program resolves automatically.
    until(&mut t, |t| t.game.trusted_game().rig.is_empty());
    let g = t.game.trusted_game();
    let hand = g.handle(g.runner.hand.iter().find(|p| p.uid == selected).unwrap());
    assert_ne!(hand, twin);
    for seat in SEATS {
        let returns = witnessed(&t, seat, "return");
        assert_eq!(returns.len(), 1);
        let e = &returns[0];
        assert_eq!(e["uid"], original);
        assert_eq!(e["source"], "f2p");
        if matches!(seat, "runner" | "omni") {
            assert_eq!(e["handUid"], hand);
        } else {
            assert!(e.get("handUid").is_none());
        }
    }
}

#[test]
fn ezam_reorders_two_same_server_slots_without_disclosing_the_advanced_inner_face() {
    let mut p = setup(Corp);
    p["servers"] = json!([{"id":"rd","ice":["ezam",{"id":"akhet","rezzed":false,"counters":{"advancement":2}}]}]);
    let mut t = Table::position(p);
    let g = t.game.trusted_game();
    let ice = &g.server("rd").unwrap().ice;
    let ezam = g.handle(&ice[0]);
    let target = g.handle(&ice[1]);
    t.choose(|a| matches!(a, Action::Ability { .. }));
    choose(&mut t, |a| a["card"] == target);
    for seat in ["runner", "public"] {
        let v = t.frames.last().unwrap().view(seat);
        let ice = &v["servers"][1]["ice"];
        assert_eq!(v["corp"]["clicks"], 2);
        assert_eq!(ice[0]["uid"], target);
        assert_eq!(ice[1]["uid"], ezam);
        assert_eq!(ice[0]["counters"]["advancement"], 2);
        assert!(ice[0].get("id").is_none());
        let changes = witnessed(&t, seat, "iceSwap");
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0]["first"], ezam);
        assert_eq!(changes[0]["second"], target);
    }
}

#[test]
fn purge_keeps_ice_and_installed_virus_as_distinct_sources_and_leaves_power_intact() {
    let mut p = setup(Corp);
    p["servers"] =
        json!([{"id":"hq","ice":[{"id":"palisade","rezzed":true,"counters":{"virus":2}}]}]);
    p["rig"] =
        json!([{"id":"botulus","counters":{"virus":3}},{"id":"revolver","counters":{"power":6}}]);
    let mut t = opening(p, |g| {
        g.rig[0].host = Some(g.server("hq").unwrap().ice[0].uid)
    });
    let g = t.game.trusted_game();
    let ice = g.handle(&g.server("hq").unwrap().ice[0]);
    let bot = g.handle(&g.rig[0]);
    t.step(Action::Purge);
    assert_eq!(t.game.trusted_game().rig[1].power, 6);
    for seat in SEATS {
        let events = witnessed(&t, seat, "purge");
        let purged = cards(&events[0]["removed"]);
        assert_eq!(purged.len(), 2);
        for (copy, n) in [(&ice, 2), (&bot, 3)] {
            assert!(
                purged.iter().any(|p| p["uid"] == *copy && p["amount"] == n),
                "{purged:?}"
            );
        }
    }
}

#[test]
fn paper_tripping_removes_all_tags_in_one_restored_receipt() {
    // A whole-pile removal can exceed both a byte and a signed short.
    let mut p = setup(Runner);
    p["runner"]["hand"] = json!(["paper_tripping"]);
    let mut t = opening(p, |g| g.runner.tags = 40_000);
    t.smart();
    play(&mut t);
    assert_eq!(t.game.trusted_game().runner.tags, 0);
    for seat in SEATS {
        let v = t.frames.last().unwrap().view(seat);
        assert_eq!(v["runner"]["tags"], 0);
        let mut changes = cards(&v["resources"])
            .iter()
            .filter(|r| r["kind"] == "tags");
        let change = changes.next().unwrap();
        assert_eq!(change["sourceId"], "paper_tripping");
        assert_eq!(change["amount"], -40_000);
        assert!(changes.next().is_none());
        let line = cards(&v["logMessages"])
            .iter()
            .find(|r| r["tagChange"] == "loss")
            .unwrap();
        assert_eq!(
            line["message"]["args"]["1"]["args"]["tags"]["args"]["n"],
            40_000
        );
    }
}

#[test]
fn the_asset_gives_and_clears_both_statuses_under_one_public_handle() {
    for (before, after) in [(0, 1), (1, 0), (255, 256), (256, 255)] {
        let clear = before > after;
        let mut p = setup(if clear { Runner } else { Corp });
        p["servers"] = json!([{"id":"remote1","root":[{"id":"nihilo_agent","rezzed":true,"counters":{"power":3}}]}]);
        let mut t = opening(p, |g| {
            g.bad_pub = u8::from(clear);
            g.runner.tags = before;
            g.runner.clicks = 0;
            g.corp.clicks = 0;
            g.objective = None;
        });
        let g = t.game.trusted_game();
        let uid = g.handle(&g.server("remote1").unwrap().root[0]);
        t.smart();
        t.step(Action::EndTurn);
        let amount = if clear { -1 } else { 1 };
        for seat in SEATS {
            let v = t.frames.last().unwrap().view(seat);
            assert_eq!(v["runner"]["tags"], after);
            for kind in ["tags", "badPub"] {
                let change = cards(&v["resources"])
                    .iter()
                    .find(|r| r["kind"] == kind)
                    .unwrap_or_else(|| panic!("{kind} {seat} {:?}", v["resources"]));
                assert_eq!(change["sourceId"], "nihilo_agent");
                assert_eq!(change["sourceUid"], uid);
                assert_eq!(change["amount"], amount);
            }
        }
    }
}

#[test]
fn the_action_click_precedes_the_three_new_clicks_even_from_the_other_seat() {
    let mut p = setup(Runner);
    p["runner"]["hand"] = json!(["running_hot", "diesel", "diesel"]);
    let mut t = Table::position(p);
    let g = t.game.trusted_game();
    let uid = g.handle(&g.runner.hand[0]);
    play(&mut t);
    for seat in SEATS {
        let v = t.frames.last().unwrap().view(seat);
        assert_eq!(v["runner"]["clicks"], 6);
        assert_eq!(
            v["clickChanges"],
            json!([
                {"side":"runner","before":4,"amount":-1},
                {"side":"runner","before":3,"amount":3,"source":{"id":"running_hot","uid":uid}}
            ])
        );
    }
}

#[test]
fn the_boosts_name_the_second_copy_and_last_only_through_the_encounter() {
    let mut p = setup(Runner);
    p["rig"] = json!(["marjanah", "marjanah"]);
    p["servers"] =
        json!([{"id":"remote1","ice":["palisade"],"root":[{"id":"nico_campaign","rezzed":false}]}]);
    let mut t = Table::position(p);
    t.step(Action::Run("remote1".into()));
    let g = t.game.trusted_game();
    let tool = g.handle(&g.rig[1]);
    let ice = g.handle(&g.server("remote1").unwrap().ice[0]);
    choose(&mut t, |a| {
        a["card"] == tool && a["dynamic"] == "auto-pump-and-break"
    });
    t.smart();
    until(&mut t, |t| {
        t.game.trusted_game().phase_name() != "encounter-ice"
    });
    for seat in SEATS {
        let boosts = witnessed(&t, seat, "run")
            .into_iter()
            .filter_map(|e| e.get("boost").cloned())
            .collect::<Vec<_>>();
        let expected = (1..=3)
            .map(|from| {
                let mut boost = json!({"source":tool,"ice":ice,"from":from,"to":from+1});
                if from == 3 {
                    boost["matched"] = 4.into();
                }
                boost
            })
            .collect::<Vec<_>>();
        assert_eq!(boosts, expected);
        let v = t.frames.last().unwrap().view(seat);
        assert_eq!(
            cards(&v["rig"]).iter().find(|p| p["uid"] == tool).unwrap()["strength"],
            1
        );
    }
}

#[test]
fn the_search_reveals_the_new_copy_and_never_links_its_twin_in_hand() {
    let mut p = setup(Runner);
    p["runner"]["hand"] = json!(["cleaver", "mutual_favor"]);
    p["runner"]["deck"] = json!(["cleaver", "diesel", "diesel"]);
    let mut t = Table::position(p);
    play(&mut t);
    let g = t.game.trusted_game();
    let twin = g.handle(&g.runner.hand[0]);
    choose(&mut t, |a| a["id"] == "cleaver");
    let g = t.game.trusted_game();
    let new = g.handle(g.runner.hand.last().unwrap());
    assert_ne!(new, twin);
    for seat in SEATS {
        assert_eq!(witnessed(&t, seat, "shuffle").len(), 1);
        let moves = witnessed(&t, seat, "transfer");
        let reveals = witnessed(&t, seat, "reveal");
        assert_eq!(reveals.len(), 1, "{seat}: {reveals:?}");
        assert_eq!(moves.len(), 1, "{seat}: {moves:?}");
        assert_eq!(moves[0]["from"], "deck");
        assert_eq!(moves[0]["destination"], "hand");
        if matches!(seat, "runner" | "omni") {
            assert_eq!(moves[0]["handUid"], new);
        } else {
            assert!(moves[0].get("handUid").is_none());
        }
        assert!(reveals[0].to_string().contains("cleaver"));
    }
}

#[test]
fn preventing_the_encounter_ability_precedes_two_separate_damage_shields() {
    let mut p = setup(Runner);
    p["servers"] = json!([{"id":"rd","ice":["saisentan"]}]);
    p["rig"] = json!([{"id":"airbladex_jsrf_ed","counters":{"power":3}}]);
    let mut t = Table::position(p);
    t.step(Action::Run("rd".into()));
    t.step(Action::Answer(true));
    let first = t.frames.last().unwrap();
    for seat in SEATS {
        let v = first.view(seat);
        assert!(v.get("cascades").is_none());
        let prevent = witnessed(&t, seat, "prevent");
        assert_eq!(prevent.len(), 1);
        assert_eq!(prevent[0]["intercept"], "encounter");
        assert_eq!(prevent[0]["id"], "airbladex_jsrf_ed");
        assert_eq!(
            prevent[0]["effectMessage"]["key"],
            "Prevented encounter ability on {card}"
        );
    }
    for _ in 0..2 {
        choose(&mut t, |a| a["mode"] == 1);
    }
    assert!(
        t.game
            .trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.id.name() == "airbladex_jsrf_ed")
    );
    until(&mut t, |t| {
        !t.last()[1]["cascades"][0]["rows"][2]["effects"].is_null()
    });
    for seat in SEATS {
        let prevent = witnessed(&t, seat, "prevent");
        assert_eq!(prevent.len(), 3);
        for e in &prevent[1..] {
            assert!(e.get("intercept").is_none());
            assert_eq!(
                e["damage"],
                json!({"type":"net","prevented":1,"remaining":0})
            );
        }
        let v = t.frames.last().unwrap().view(seat);
        let cascade = &v["cascades"][0];
        assert!(cascade["owner"].is_number());
        let rows = cards(&cascade["rows"]);
        assert_eq!(rows.len(), 3);
        let blocked =
            json!([{"kind":"damage","source":"airbladex_jsrf_ed","type":"net","amount":1}]);
        for row in &rows[..2] {
            assert_eq!(row["prevented"], blocked, "{row}");
            assert!(row.get("effects").is_none());
        }
        assert!(rows[2].get("prevented").is_none());
        assert_eq!(
            rows[2]["effects"],
            json!([{"kind":"damage","type":"net","amount":1}])
        );
    }
}

#[test]
fn switching_a_breach_discloses_the_total_only_after_the_bonus_was_chosen() {
    let mut p = setup(Runner);
    let id = "beatriz_friere_gonzalez";
    p["rig"] = json!(["wake_implant_v2a_jrj", id]);
    p["corp"]["deck"] = json!(["hedge_fund", "palisade", "hedge_fund"]);
    let mut t = Table::position(p);
    let g = t.game.trusted_game();
    let uid = g.rig[1].uid;
    let route = json!({"server":"hq","target":"rd","source":{"id":id,"uid":g.uid(uid)}});
    t.choose(|a| matches!(a,Action::Ability{uid:u,..} if *u==uid));
    until(&mut t, |t| menu(t).iter().any(|a| a["mode"] == 1));
    for seat in SEATS {
        let v = t.frames.last().unwrap().view(seat);
        assert_eq!(v["run"]["replacement"], route);
        assert_eq!(
            witnessed(&t, seat, "successfulRun")[0]["outcome"]["server"],
            "hq"
        );
    }
    choose(&mut t, |a| a["mode"] == 1);
    let mut paid = route.clone();
    paid["total"] = 3.into();
    for (n, print) in ["hedge_fund", "palisade"].iter().enumerate() {
        if n != 0 {
            t.step(Action::Encounter(RunChoice::Leave));
        }
        until(&mut t, |t| {
            t.game
                .menu(Runner)
                .contains(&Action::Encounter(RunChoice::Leave))
        });
        for seat in ["corp", "runner"] {
            let v = t.frames.last().unwrap().view(seat);
            assert_eq!(v["run"]["replacement"], paid);
            assert_eq!(v["run"]["server"], "hq");
            let events = witnessed(&t, seat, "run");
            let sources = events
                .iter()
                .filter_map(|e| e.get("replacement"))
                .collect::<Vec<_>>();
            assert_eq!(sources, [&route]);
            assert!(!events.iter().any(|e| e.get("redirect").is_some()));
            let accesses = events
                .iter()
                .filter_map(|e| e.get("access"))
                .collect::<Vec<_>>();
            if seat == "runner" {
                let expected = json!({"id":print,"from":"rd","index":n+1,"total":3});
                assert_eq!(v["accessing"], expected);
                assert_eq!(accesses.len(), n + 1);
                assert_eq!(accesses[n], &expected);
            } else {
                assert!(v.get("accessing").is_none());
                assert!(accesses.is_empty());
            }
        }
    }
}

#[test]
fn immediate_completion_of_an_empty_breach_preserves_the_redirect_inside_ice() {
    let mut p = setup(Runner);
    p["runner"]["hand"] = json!(["maintenance_access"]);
    p["servers"] = json!([{"id":"hq","ice":["palisade"]}]);
    let mut t = Table::position(p);
    play(&mut t);
    assert_eq!(t.last()[1]["run"]["server"], "archives");
    until(&mut t, |t| t.game.trusted_game().run.is_none());
    for seat in SEATS {
        let v = t.frames.last().unwrap().view(seat);
        assert!(v.get("run").is_none());
        let redirected = witnessed(&t, seat, "run")
            .into_iter()
            .filter_map(|e| e.get("redirect").cloned())
            .collect::<Vec<_>>();
        assert_eq!(
            redirected,
            [json!({"from":"archives","fromIceAhead":0,"server":"hq","iceAhead":0})]
        );
        assert_eq!(
            witnessed(&t, seat, "successfulRun")[0]["outcome"]["server"],
            "hq"
        );
    }
}

#[test]
fn the_event_bypassing_the_first_encounter_marks_only_its_own_first_run_limit() {
    let mut p = setup(Runner);
    p["runner"]["hand"] = json!(["s_dobrado"]);
    p["servers"] = json!([{"id":"hq","ice":["palisade"]}]);
    let mut t = opening(p, |g| {
        g.serial = 2;
        g.runner.points = 4;
    });
    play(&mut t);
    let g = t.game.trusted_game();
    assert!(g.run.is_none());
    let ice = g.handle(&g.server("hq").unwrap().ice[0]);
    choose(&mut t, |a| a["mode"] == "hq");
    until(&mut t, |t| {
        t.last()[1]["run"]["traversal"]["bypassed"] == ice
    });
    let v = &t.last()[1];
    let tool = cards(&v["runner"]["other"])
        .iter()
        .find(|p| p["id"] == "s_dobrado")
        .unwrap();
    let used = cards(&tool["runLimits"])
        .iter()
        .map(|r| r["used"].clone())
        .collect::<Vec<_>>();
    assert_eq!(used, json!([true, false]).as_array().unwrap().clone());
}

#[test]
fn restored_lethal_damage_and_its_cause_remain_visible_across_audience_changes() {
    let mut p = setup(Runner);
    p["runner"]["hand"] = json!([]);
    p["servers"] = json!([{"id":"hq","ice":["karuna"]}]);
    let mut t = opening(p, |g| g.objective = None);
    t.step(Action::Run("hq".into()));
    until(&mut t, |t| t.game.trusted_game().is_finished());
    for seat in SEATS {
        let v = t.frames.last().unwrap().view(seat);
        assert_eq!(v["winner"], "corp");
        assert_eq!(v["winCondition"], "flatline");
        let cause = &v["resultCause"]["event"];
        assert!(cause.is_string());
        assert!(
            witnessed(&t, seat, "damage")
                .iter()
                .any(|e| e["eventId"] == *cause)
        );
    }
}

#[test]
fn picking_two_identical_grip_copies_keeps_their_order_without_a_second_discard_on_install() {
    let mut p = setup(Runner);
    p["runner"]["identity"] = "magdalene_keino_chemutai_cryptarchitect".into();
    p["runner"]["hand"] = json!([
        "cezve", "diesel", "diesel", "cezve", "diesel", "diesel", "diesel"
    ]);
    let mut t = opening(p, |g| {
        g.objective = None;
        g.runner.clicks = 0;
        g.phase = trace7_live::manual::Phase::Action;
    });
    let g = t.game.trusted_game();
    let [a, b] = [g.runner.hand[3].uid, g.runner.hand[0].uid];
    let chosen = [g.uid(a), g.uid(b)];
    t.step(Action::EndTurn);
    t.step(Action::Discard(a));
    t.step(Action::Discard(b));
    for seat in SEATS {
        let discards = witnessed(&t, seat, "transfer");
        assert_eq!(discards.len(), 2);
        for (event, id) in discards.iter().zip(&chosen) {
            assert_eq!(event["from"], "hand");
            assert_eq!(event["destination"], "discard");
            assert_eq!(event["id"], "cezve");
            if matches!(seat, "runner" | "omni") {
                assert_eq!(event["handUid"], *id);
            } else {
                assert!(event.get("handUid").is_none());
            }
        }
    }
    t.step(Action::Runner(trace7_rules::runner::Choice::Pick(b)));
    assert!(t.game.trusted_game().rig.iter().any(|p| p.uid == b));
    for seat in SEATS {
        let drops = witnessed(&t, seat, "discard");
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0]["count"], 2);
        assert_eq!(witnessed(&t, seat, "transfer").len(), 2);
        assert_eq!(witnessed(&t, seat, "install").len(), 1);
    }
}
