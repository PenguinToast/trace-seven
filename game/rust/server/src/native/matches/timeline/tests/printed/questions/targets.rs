use super::*;

fn target(t: &Table, uid: u32) -> Value {
    let slot = t.game.trusted_game().uid(uid);
    t.offer(|a| a["kind"] == "select" && a["card"] == slot)
}

fn queue(t: &mut Table, print: &str, uid: u32) {
    let seat = t.side();
    let other = if seat == Runner { Corp } else { Runner };
    assert_eq!(
        t.view(seat)["earlyChoice"]["id"],
        print,
        "{print} {:?}",
        t.menu()
    );
    let select = target(t, uid);
    let mut pass = t.fork();
    pass.act("continue");
    t.apply(&select);
    assert_eq!(t.view(seat)["earlyChoice"]["state"], "queued", "{print}");
    assert_eq!(t.side(), other);
    same_hidden(t, &pass, other, print);
}

fn grid(print: &str, multiple: bool) -> (Table, u32) {
    let mut site = json!({"id":"remote1","root":[{"id":print,"rezzed":true}]});
    if print == "cayambe_grid" {
        site["ice"] = json!(vec![
            json!({"id":"palisade","rezzed":false});
            if multiple { 2 } else { 1 }
        ]);
    } else if multiple {
        site["root"]
            .as_array_mut()
            .unwrap()
            .push("offworld_office".into());
    }
    let mut t = last_click(Runner, json!({"servers":[site]}));
    let remote = t.game.trusted_game().server("remote1").unwrap();
    let uid = if print == "cayambe_grid" {
        remote.ice.last()
    } else {
        remote.root.last()
    }
    .unwrap()
    .uid;
    if multiple {
        stop(&mut t, Runner, "start-window");
    }
    close(&mut t);
    (t, uid)
}

#[test]
fn hidden_grid_targets_stay_private_until_the_same_exact_copy_advances() {
    for print in ["la_costa_grid", "cayambe_grid"] {
        let (mut t, uid) = grid(print, true);
        queue(&mut t, print, uid);
        if print == "cayambe_grid" {
            let text = &t.view(Corp)["earlyChoice"]["answer"];
            assert!(text.to_string().contains("2"), "{text:?}");
        }
        assert_eq!(t.game.trusted_game().piece(uid).unwrap().advancement, 0);
        let reopened = t.fork();
        for mut branch in [t, reopened] {
            branch.act("continue");
            let g = branch.game.trusted_game();
            let advanced = g
                .installed()
                .filter(|p| p.advancement > 0)
                .map(|p| p.uid)
                .collect::<Vec<_>>();
            assert_eq!(advanced, [uid]);
            let view = branch.view(Runner);
            let remote = view["servers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == "remote1")
                .unwrap();
            let card = ["root", "ice"]
                .into_iter()
                .flat_map(|zone| remote[zone].as_array().unwrap())
                .find(|p| p["uid"] == g.uid(uid))
                .unwrap();
            assert!(card.get("id").is_none());
        }
    }
}

#[test]
fn restored_approach_declines_keep_the_same_terms_and_current_start_options() {
    // The timing version of an authored opening is metadata. Both restored
    // heads resume under today's rules and keep the already submitted pass.
    let mut t = Table::open(
        Runner,
        json!({
            "solutionPool":1,"solutionVersion":4,"clicks":2,
            "servers":[{"id":"rd","root":[{"id":"cayambe_grid","rezzed":true}],
                "ice":[{"id":"palisade","rezzed":false,"counters":{"advancement":1}},{"id":"palisade","rezzed":false}]}]
        }),
    );
    let outer = t.game.trusted_game().server("rd").unwrap().ice[1].uid;
    stop(&mut t, Corp, "approach-server");
    t.act("credit");
    t.take(|a| a["kind"] == "run" && a["server"] == "rd");
    for _ in 0..2 {
        assert_eq!(t.side(), Corp);
        assert_eq!(t.game.trusted_game().window(), Some("approach-ice"));
        t.act("continue");
        assert_eq!(t.side(), Runner);
        assert_eq!(t.game.trusted_game().window(), Some("movement"));
        t.act("continue");
    }
    assert_eq!(t.side(), Runner);
    let decline = t.offer(|a| a["answer"] == false);
    assert_eq!(t.view(Runner)["earlyChoice"]["id"], "cayambe_grid");
    t.apply(&decline);
    let mut restored = t.fork();
    let mut playing = t.fork();
    playing.timing.resume_pending(&mut playing.game).unwrap();
    for side in [Corp, Runner] {
        assert_eq!(playing.view(side), restored.view(side));
    }
    for branch in [&mut playing, &mut restored] {
        branch.act("continue");
        assert!(branch.game.trusted_game().run.is_none());
        branch.act("end-turn");
        assert_eq!(branch.view(Corp)["earlyChoice"]["id"], "cayambe_grid");
        let mut seat = branch.view(Corp);
        branch.timing.expose(Corp, &mut seat);
        assert_eq!(seat["stops"]["approach-server"], "always");
        let select = target(branch, outer);
        branch.apply(&select);
        assert_eq!(
            branch.game.trusted_game().piece(outer).unwrap().advancement,
            1
        );
    }
}

#[test]
fn excavator_can_wait_for_a_rez_and_reconsider_after_an_opponent_ability() {
    let print = "svyatogor_excavator";
    let mut t = last_click(
        Runner,
        json!({
            "rig":["no_free_lunch"],
            // Spin Doctor draws two before the Corp's mandatory draw.
            "corp":{"deck":["hedge_fund","ice_wall","offworld_office","palisade"]},
            "servers":[{"id":"remote1","root":[{"id":print,"rezzed":true}]},
                {"id":"remote2","root":["spin_doctor"]},{"id":"rd","ice":["palisade"]}]
        }),
    );
    stop(&mut t, Runner, "start-window");
    close(&mut t);
    let g = t.game.trusted_game();
    let first = g.server("remote2").unwrap().root[0].uid;
    let second = g.server("rd").unwrap().ice[0].uid;
    target(&t, first);
    t.take(|a| a["kind"] == "rez" && a["id"] == "spin_doctor");
    let g = t.game.trusted_game();
    assert!(g.piece(first).unwrap().rezzed);
    let credits = g.corp.credits;
    queue(&mut t, print, first);
    t.take(|a| a["kind"] == "ability" && a["id"] == "no_free_lunch");
    assert_eq!(t.view(Corp)["earlyChoice"]["state"], "interrupted");
    assert_eq!(t.game.trusted_game().corp.credits, credits);
    if t.side() == Runner {
        t.act("continue");
    }
    let selection = target(&t, second);
    t.apply(&selection);
    if t.side() == Runner {
        t.act("continue");
    }
    let g = t.game.trusted_game();
    assert!(g.installed().any(|p| p.uid == first));
    assert!(g.corp.discard.iter().any(|p| p.uid == second));
    assert_eq!(g.corp.credits, credits + 3);
}

#[test]
fn runner_start_returns_and_hosting_commit_only_after_corp_priority() {
    for print in ["asmund_pudlat", "urban_art_vernissage", "gamedragon_pro"] {
        let layout = match print {
            "asmund_pudlat" => json!({"rig":[{"id":print,"hosted":["leech"]}]}),
            "urban_art_vernissage" => {
                json!({"rig":[print],"servers":[{"id":"rd","ice":[{"id":"palisade","hosted":["hush"]}]}]})
            }
            _ => json!({"rig":[print,"cleaver"]}),
        };
        let mut t = last_click(Corp, layout);
        stop(&mut t, Corp, "start-window");
        close(&mut t);
        let g = t.game.trusted_game();
        let source = g.rig.iter().find(|p| p.id.name() == print).unwrap().uid;
        let pick = g
            .rig
            .iter()
            .chain(&g.hosted)
            .find(|p| p.uid != source)
            .unwrap();
        let (uid, id, handle) = (pick.uid, pick.id, g.handle(pick));
        let old = g.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>();
        let mut decline = t.fork();
        decline.act("choice");
        decline.act("continue");
        let g = decline.game.trusted_game();
        assert_eq!(g.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>(), old);
        assert_eq!(g.piece(source).unwrap().host, None);
        queue(&mut t, print, uid);
        t.resume();
        t.act("continue");
        let g = t.game.trusted_game();
        if print == "gamedragon_pro" {
            assert_eq!(g.piece(source).unwrap().host, Some(uid));
        } else {
            assert_eq!(g.runner.hand.len(), old.len() + 1);
            assert!(
                g.runner
                    .hand
                    .iter()
                    .any(|p| p.id == id && g.handle(p) != handle)
            );
            if print == "urban_art_vernissage" {
                assert_eq!(g.piece(source).unwrap().credits, 2);
            } else {
                assert!(g.runner.discard.iter().any(|p| p.uid == source));
            }
        }
    }
}

#[test]
fn a_trash_candidate_can_be_used_and_the_old_target_key_becomes_stale() {
    let mut t = last_click(
        Runner,
        json!({"rig":[{"id":"paladin_poemu","counters":{"credit":3}},"no_free_lunch"]}),
    );
    close(&mut t);
    let g = t.game.trusted_game();
    let source = g.rig[0].uid;
    let lunch = target(&t, g.rig[1].uid);
    let balance = g.runner.credits;
    t.take(|a| a["kind"] == "ability" && a["id"] == "no_free_lunch");
    assert_eq!(t.game.trusted_game().runner.credits, balance + 3);
    assert_eq!(t.view(Runner)["earlyChoice"]["id"], "paladin_poemu");
    t.stale(&lunch);
    let select = target(&t, source);
    t.apply(&select);
    assert!(
        t.game
            .trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.uid == source)
    );
}

#[test]
fn forced_advancement_is_automatic_but_even_one_upkeep_trash_needs_consent() {
    for print in ["la_costa_grid", "cayambe_grid"] {
        let (t, uid) = grid(print, false);
        assert_eq!(t.game.trusted_game().piece(uid).unwrap().advancement, 1);
        assert_eq!(t.view(Corp)["phase"], "action");
    }
    let mut t = last_click(
        Runner,
        json!({"rig":[{"id":"paladin_poemu","counters":{"credit":3}}]}),
    );
    stop(&mut t, Corp, "end-window");
    close(&mut t);
    let uid = t.game.trusted_game().rig[0].uid;
    queue(&mut t, "paladin_poemu", uid);
    assert!(t.game.trusted_game().rig.iter().any(|p| p.uid == uid));
    t.act("continue");
    assert!(
        t.game
            .trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.uid == uid)
    );
}
