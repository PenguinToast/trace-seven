use super::*;

fn start(job: Job, n: u64) -> Board {
    open(at(n, STARTER, 1, job, None), "after-hours")
}

fn extra(b: &mut Board) {
    b.game.runner_state.turn_effects.next_main_access.push((
        b.game.runner.identity.uid,
        b.game.serial,
        2,
    ));
}

#[test]
fn exchange_counts_actual_central_accesses_including_repeats_but_not_unrelated_looks() {
    let mut b = start(Job::Exchange, 2);
    let uid = hand(&mut b, "hedge_fund");
    b.game.raid_access(uid);
    discard(&mut b, "hedge_fund");
    run::breach_server(&mut b.game, trace7_cards::Central::Archives, false).unwrap();
    b.game.settle().unwrap();
    finish(&mut b);
    assert_eq!(raid(&b)["progress"], 0);
    b.card("docklands_pass");
    finish(&mut b);
    breach(&mut b, "hq");
    assert_eq!(raid(&b)["progress"], 2);
    assert_eq!(raid(&b)["targets"], json!(["hq", "rd"]));
    assert_eq!(raid(&b)["scouted"], json!(["hq"]));
    breach(&mut b, "rd");
    assert_eq!(raid(&b)["progress"], 3);
    assert_eq!(raid(&b)["scouted"], json!(["hq", "rd"]));
    extra(&mut b);
    breach(&mut b, "rd");
    assert_eq!(b.game.winner, Some(Runner));
    assert_eq!(raid(&b)["progress"], 6);
    assert_eq!(raid(&b)["bonus"], false);
}

#[test]
fn an_empty_hq_reveals_a_report_but_supplies_no_exchange_accesses() {
    let mut b = start(Job::Exchange, 2);
    let p = &mut b.game.corp;
    p.deck.append(&mut p.hand);
    extra(&mut b);
    breach(&mut b, "hq");
    assert_eq!(raid(&b)["progress"], 0);
    assert_eq!(raid(&b)["scouted"], json!(["hq"]));
}

fn check_remotes(b: &Board, sizes: &[usize]) {
    let v = frame(b, Runner);
    let remotes = v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["id"].as_str().unwrap().starts_with("remote"))
        .collect::<Vec<_>>();
    assert_eq!(remotes.len(), sizes.len());
    for (i, (s, size)) in remotes.into_iter().zip(sizes).enumerate() {
        let ice = s["ice"].as_array().unwrap();
        assert_eq!(ice.len(), *size);
        assert!(ice.iter().all(|c| c.get("id").is_none()));
        if i > 0 && sizes.len() == 3 {
            assert_eq!(s["root"].as_array().unwrap().len(), 1);
            assert!(s["root"][0].get("id").is_none());
        }
    }
}

#[test]
fn vault_counts_a_taken_server_once_and_finishes_even_if_the_final_server_disappears() {
    let mut b = start(Job::Vault, 2);
    check_remotes(&b, &[2, 1, 1]);
    let hidden = b
        .game
        .servers
        .iter()
        .find(|s| {
            s.id != "remote1"
                && s.root
                    .first()
                    .is_some_and(|p| p.id.card().kind == Kind::Agenda)
        })
        .unwrap();
    let lane = hidden.id.clone();
    let uid = hidden.ice[0].uid;
    b.game.trash_unpreventable(Corp, uid).unwrap();
    b.game.settle().unwrap();
    breach(&mut b, "remote1");
    assert_eq!(raid(&b)["systemTarget"]["status"], "stolen");
    assert_eq!(raid(&b)["targets"], json!(["remote2", "remote3"]));
    breach(&mut b, "remote1");
    breach(&mut b, "hq");
    assert_eq!(raid(&b)["progress"], 1);
    assert_eq!(raid(&b)["scouted"], json!(["hq"]));
    breach(&mut b, &lane);
    assert!(b.game.server(&lane).is_none());
    assert_eq!(b.game.winner, Some(Runner));
    assert_eq!(raid(&b)["bonus"], true);
}

#[test]
fn vault_can_be_completed_without_stealing_hardware_or_scouting_a_central() {
    let mut b = start(Job::Vault, 2);
    breach(&mut b, "remote3");
    breach(&mut b, "remote2");
    assert_eq!(b.game.winner, Some(Runner));
    assert_eq!(raid(&b)["systemTarget"]["status"], "installed");
    assert_eq!(raid(&b)["bonus"], false);
    assert_eq!(raid(&b)["scouted"], json!([]));
}

#[test]
fn switchyard_requires_three_distinct_centrals_in_any_order() {
    let mut b = start(Job::Switchyard, 3);
    breach(&mut b, "archives");
    breach(&mut b, "archives");
    assert_eq!(raid(&b)["progress"], 1);
    assert_eq!(raid(&b)["targets"], json!(["hq", "rd"]));
    breach(&mut b, "rd");
    assert_eq!(raid(&b)["targets"], json!(["hq"]));
    breach(&mut b, "hq");
    assert_eq!(b.game.winner, Some(Runner));
}

#[test]
fn skyhook_requires_a_return_to_rd_after_hq() {
    let mut b = start(Job::Skyhook, 4);
    breach(&mut b, "hq");
    assert_eq!(raid(&b)["progress"], 0);
    breach(&mut b, "rd");
    assert_eq!(raid(&b)["targets"], json!(["hq"]));
    breach(&mut b, "hq");
    assert_eq!(raid(&b)["targets"], json!(["rd"]));
    breach(&mut b, "rd");
    assert_eq!(b.game.winner, Some(Runner));
}

#[test]
fn sluice_opens_archives_after_either_remote_but_only_the_prize_awards_hardware() {
    for lane in ["remote1", "remote2"] {
        let mut b = start(Job::Sluice, 5);
        check_remotes(&b, &[2, 1]);
        breach(&mut b, "archives");
        assert_eq!(raid(&b)["progress"], 0);
        breach(&mut b, lane);
        assert_eq!(raid(&b)["targets"], json!(["archives"]));
        breach(&mut b, "archives");
        assert_eq!(b.game.winner, Some(Runner));
        assert_eq!(raid(&b)["bonus"], lane == "remote1");
    }
}
