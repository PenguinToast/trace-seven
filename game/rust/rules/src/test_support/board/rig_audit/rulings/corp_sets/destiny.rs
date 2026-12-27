use super::*;

// destinyCorp:21
#[test]
fn sweep_reverses_only_the_in_run_trace_and_quarantine_funds_the_response() {
    let mut b = table();
    identity(&mut b, "kate_mac_mccaffrey_digital_tinker");
    scored(&mut b, "net_quarantine", Corp);
    cast(&mut b, "surveillance_sweep", &[]);
    live(&mut b, "rutherford_grid", "rd");
    let source = hand(&mut b, "sea_source");
    start_run(&mut b, "rd");
    b.game.corp.credits = 0;
    b.game.runner.credits = 6;
    for in_run in [true, false] {
        if !in_run {
            b.game.corp.credits = 1;
            action(&mut b, Corp);
        }
        crate::trace::begin_at(
            &mut b.game,
            source,
            crate::cards::trace::Bid {
                base: 1,
                ..crate::cards::trace::Bid::ABILITY
            },
        )
        .unwrap();
        settle(&mut b);
        let bids = if in_run {
            [(Runner, 4), (Corp, 2)]
        } else {
            [(Corp, 0), (Runner, 0)]
        };
        for (side, amount) in bids {
            assert_eq!(b.game.side, side);
            let bid = &view(&b, side)["traceBid"];
            assert_eq!(bid["link"], i32::from(!in_run));
            assert_eq!(bid["base"], if in_run { 3 } else { 1 });
            if in_run {
                assert_eq!(bid["runnerFirst"], true);
                if side == Corp {
                    assert_eq!(bid["runner"], 4);
                    assert_eq!(b.game.corp.credits, 2);
                }
            }
            exact(&mut b, Action::Bid(amount));
        }
        complete(&mut b, &[]);
        assert_eq!(b.game.runner.tags, 1);
    }
}

// destinyCorp:57
#[test]
fn ad_blitz_installs_from_both_piles_spark_only_charges_once_and_both_campaigns_pay() {
    ruling!(
        [1264],
        "Ad Blitz installs from two piles and Spark drains once. Launch Campaign empties after three payouts"
    );
    let mut b = table();
    identity(&mut b, "spark_agency_worldswide_reach");
    let op = hand(&mut b, "ad_blitz");
    let a = discard(&mut b, "launch_campaign");
    let c = hand(&mut b, "launch_campaign");
    b.game.corp.credits = 12;
    let before = b.game.runner.credits;
    play_card(
        &mut b,
        op,
        &[
            Number(2),
            Card(a),
            Card(c),
            Site("new"),
            Branch(true),
            Answer(true),
        ],
    );
    assert!(piece(&b, a).rezzed && piece(&b, c).rezzed);
    assert_eq!(b.game.runner.credits, before - 1);
    let start = b.game.corp.credits;
    for _ in 0..3 {
        for id in [a, c] {
            fire(&mut b, id, Event::TurnStarted, &[])
        }
    }
    assert_eq!(b.game.corp.credits, start + 12);
    assert!(has(&b.game.corp.discard, a));
}

// destinyCorp:82
#[test]
fn lily_searches_to_top_shannon_draws_bottom_and_can_move_an_agenda_to_the_bottom() {
    let mut b = table();
    b.game.runner.tags = 1;
    deck(&mut b, "ice_wall", 6);
    let lily = live(&mut b, "lily_lockwell", "new");
    let op = top(&mut b, "hedge_fund");
    use_card(&mut b, lily, &[Card(op)]);
    assert_eq!(b.game.runner.tags, 0);
    assert_eq!(b.game.corp.deck[0].uid, op);
    let shannon = live(&mut b, "shannon_claire", "new");
    let bottom = b.game.corp.deck.last().unwrap().uid;
    use_card(&mut b, shannon, &[]);
    assert!(has(&b.game.corp.hand, bottom));
    assert_eq!(b.game.corp.deck[0].uid, op);
    let prize = top(&mut b, "hostile_takeover");
    ability_slot(&mut b, shannon, 1, &[Site("rd"), Card(prize), Branch(true)]);
    assert_eq!(b.game.corp.deck.last().unwrap().uid, prize);
}

// destinyCorp:101
#[test]
fn news_team_counts_negative_then_trashing_victoria_scores_two_after_losing_a_click() {
    let mut b = table();
    let q = discard(&mut b, "news_team");
    breach(&mut b, Central::Archives, &[Branch(false), Answer(false)]);
    assert!(has(&b.game.runner.scored, q));
    assert_eq!(b.game.runner.points, -1);
    let victoria = live(&mut b, "victoria_jenkins", "new");
    b.game.begin_turn(Runner).unwrap();
    assert_eq!(b.game.runner.clicks, 3);
    b.game.runner.credits = 12;
    access(&mut b, victoria, &[Access("trash")]);
    assert!(has(&b.game.runner.scored, victoria));
    assert_eq!(b.game.runner.points, 1);
}

// destinyCorp:113
#[test]
fn reality_funds_one_resource_rescue_and_keegan_spends_the_tag_to_trash_the_chosen_program() {
    ruling!(
        [1265],
        "Reality can save resources from All-Seeing I; Keegan spends a real tag on the attacked server"
    );
    let mut b = table();
    let reality = live(&mut b, "reality_threedee", "new");
    let resource = put(&mut b, "kati_jones");
    b.game.runner.tags = 1;
    let before = b.game.corp.credits;
    fire(&mut b, reality, Event::TurnStarted, &[]);
    assert_eq!(b.game.corp.credits, before + 2);
    cast(&mut b, "the_all_seeing_i", &[Branch(true), Answer(true)]);
    assert!(installed(&b, resource));
    cast(&mut b, "the_all_seeing_i", &[]);
    assert!(has(&b.game.runner.discard, resource));
    let keegan = live(&mut b, "keegan_lane", "rd");
    let mimic = put(&mut b, "mimic");
    let spare = put(&mut b, "datasucker");
    action(&mut b, Runner);
    b.run("rd");
    until(&mut b, &[], |b| offered(b, keegan).is_some());
    take(&mut b, keegan);
    complete(&mut b, &[Card(mimic)]);
    assert_eq!(b.game.runner.tags, 0);
    assert!(has(&b.game.runner.discard, mimic));
    assert!(installed(&b, spare));
}

// destinyCorp:134
#[test]
fn news_cycle_repeats_intrinsic_score_text_without_sol_but_a_real_steal_can_play_the_current() {
    let mut b = table();
    identity(&mut b, "new_angeles_sol_your_news");
    let a = scored(&mut b, "hostile_takeover", Corp);
    let c = scored(&mut b, "hostile_takeover", Corp);
    scored(&mut b, "breaking_news", Corp);
    let current = discard(&mut b, "surveillance_sweep");
    cast(&mut b, "24_7_news_cycle", &[Card(a), Card(c)]);
    assert_eq!(b.game.bad_pub, 1);
    assert!(has(&b.game.corp.discard, current));
    hand(&mut b, "hostile_takeover");
    breach(
        &mut b,
        Central::Hq,
        &[Access("steal"), Card(current), Branch(true), Answer(true)],
    );
    assert_eq!(b.game.current(Corp).map(|p| p.uid), Some(current));
}

// destinyCorp:149
#[test]
fn media_blitz_copies_stolen_static_text_and_the_public_choice_expires_with_it() {
    let mut b = table();
    let stolen = scored(&mut b, "mandatory_upgrades", Runner);
    scored(&mut b, "hostile_takeover", Runner);
    let current = cast(&mut b, "media_blitz", &[Card(stolen)]);
    assert_eq!(b.game.corp_clicks(), 4);
    for side in [Corp, Runner] {
        let v = view(&b, side);
        let choice = v["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| q["source"] == b.game.uid(current))
            .unwrap();
        assert_eq!(choice["valueMessage"]["args"]["0"], "Mandatory Upgrades");
    }
    b.game.expire_current(Corp).unwrap();
    assert_eq!(b.game.corp_clicks(), 3);
    assert!(
        view(&b, Runner)["choices"]
            .as_array()
            .is_none_or(|list| list.iter().all(|q| q["source"] != b.game.uid(current)))
    );
}

// destinyCorp:164
#[test]
fn media_blitz_restores_the_copied_jumon_target_independently_of_the_original() {
    let mut b = table();
    let stolen = scored(&mut b, "jumon", Runner);
    let own = scored(&mut b, "jumon", Corp);
    let ronin = install(&mut b, "ronin", "new");
    let bug = install(&mut b, "project_junebug", "new");
    let current = cast(&mut b, "media_blitz", &[Card(stolen)]);
    end(&mut b);
    until(&mut b, &[], |b| offered(b, own).is_some());
    let mut b = b.reopen();
    take(&mut b, own);
    take(&mut b, ronin);
    let mut b = b.reopen();
    assert_eq!(view(&b, Corp)["focus"]["uid"], b.game.uid(current));
    take(&mut b, bug);
    for uid in [ronin, bug] {
        assert_eq!(piece(&b, uid).advancement, 2);
    }
}
